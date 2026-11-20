//! Rendering of the 3D viewport: camera framing, skinning and the draw call.

use std::sync::Arc;

use glam::{Mat4, Vec3, Vec4};
use parking_lot::Mutex;
use slint::{Image, ModelRc, VecModel};

use crate::AppWindow;
use crate::gui::{ActiveMeshPreview, AppState};
use treovl_core::engine::assets::animation::{
    AnimationClip, ObjectBone, SkinningOutput, compute_skinning_matrices, map_rigs_by_name,
};
use treovl_core::engine::math::{
    GridVertex, MAX_SKIN_BONES, Vector3, Vector4, apply_up_axis, dx9_to_world,
};
use treovl_render::{
    RenderOptions, SubmeshDrawData, TextureData, ViewportCamera, WgpuRenderer, look_at_rh,
    perspective_rh_zo,
};
/// Maps a mesh position into world space.
///
/// The mesh chunks are authored Z-up, so they have to be converted to the Y-up world.
/// The skinning happens after this conversion, because the skin matrices live in the
/// world space of the skeleton chunks.
#[inline]
fn map_mesh_coords(p: Vec3, up_axis: u32) -> [f32; 3] {
    let v = apply_up_axis(dx9_to_world(p), up_axis);
    [v.x, v.y, v.z]
}

/// Maps a position that is already in world space into the viewport's up axis.
#[inline]
fn map_world_coords(p: Vec3, up_axis: u32) -> [f32; 3] {
    let v = apply_up_axis(p, up_axis);
    [v.x, v.y, v.z]
}

/// Maps a skeleton position into world space.
///
/// The skeleton chunks are already stored in the Y-up world space, so they must NOT be
/// run through the Direct3D 9 axis conversion that the mesh needs - doing so lays the
/// character on its side and detaches the skeleton from the model.
#[inline]
fn map_skeleton_coords(p: Vec3, up_axis: u32) -> [f32; 3] {
    let v = apply_up_axis(p, up_axis);
    [v.x, v.y, v.z]
}

pub fn center_camera_for_preview(
    state: &Arc<Mutex<AppState>>,
    preview: &ActiveMeshPreview,
) -> ViewportCamera {
    let mut st = state.lock();
    let up_axis = st.viewport.camera.up_axis;

    let mut min = Vec3::splat(f32::INFINITY);
    let mut max = Vec3::splat(f32::NEG_INFINITY);

    for sm in &preview.submeshes {
        for &p in &sm.rest_positions {
            let tp = map_mesh_coords(p.into(), up_axis);
            min = min.min(Vec3::from(tp));
            max = max.max(Vec3::from(tp));
        }
    }

    let sx = (max.x - min.x).abs();
    let sy = (max.y - min.y).abs();
    let sz = (max.z - min.z).abs();
    let max_dim = sx.max(sy).max(sz).max(1.0);
    let auto_dist = (max_dim * 1.75).clamp(1.5, 300.0);

    st.viewport.camera.distance = auto_dist;
    st.viewport.camera.target = Vector3::from((min + max) * 0.5);
    st.viewport.camera
}

/// Merges a body clip and a FaceFX clip into one clip so both play at once.
fn merge_clips(body: &AnimationClip, face: Option<&AnimationClip>) -> AnimationClip {
    let Some(face) = face else {
        return body.clone();
    };
    let mut merged = body.clone();
    merged.name = format!("{} + {}", body.name, face.name);
    merged.duration_seconds = body.duration_seconds.max(face.duration_seconds);
    merged.frame_rate = body.frame_rate.max(face.frame_rate);
    merged.bone_tracks.extend(face.bone_tracks.iter().cloned());
    merged
}

pub fn evaluate_and_render_animated_frame(
    ui_handle: &slint::Weak<AppWindow>,
    state: &Arc<Mutex<AppState>>,
    gpu_renderer: &mut Option<WgpuRenderer>,
    preview: &mut ActiveMeshPreview,
    cam: &ViewportCamera,
) {
    if gpu_renderer.is_none() {
        let ui_h = ui_handle.clone();
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(ui) = ui_h.upgrade() {
                ui.set_has_mesh(false);
                ui.set_mesh_info("3D Viewport unavailable".into());
            }
        });
        return;
    }

    let mut bone_labels = Vec::new();

    let (
        is_skinning,
        is_root_motion,
        show_mesh,
        show_skeleton,
        show_names,
        show_wire,
        show_grid,
        show_xray,
        is_interacting,
    ) = {
        let st = state.lock();
        (
            st.viewport.is_skinning_enabled,
            st.viewport.is_root_motion_enabled,
            st.viewport.show_mesh,
            st.viewport.show_skeleton,
            st.viewport.show_bone_names,
            st.viewport.show_wireframe,
            st.viewport.show_grid,
            st.viewport.show_xray,
            st.viewport.is_interacting || preview.is_playing,
        )
    };

    // --- Rig selection --------------------------------------------------------
    // The joint indices stored in the vertex buffer address the bone order the mesh
    // was authored with. That is the rig embedded in the mesh itself, and it must
    // never be swapped out for a different skeleton.
    //
    // A rig picked by the user is the *animation* rig. It is matched against the mesh
    // bones by name, so picking another skeleton animates the mesh correctly instead
    // of pointing the mesh's joint indices at unrelated bones.
    let selected_rig_bones: Option<Vec<ObjectBone>> = preview
        .current_rig_index
        .and_then(|i| preview.available_rigs.get(i))
        .map(|r| r.bones.clone());

    let active_clip: Option<AnimationClip> = if let Some(i) = preview.current_facefx_clip_index {
        let face = preview.available_facefx_clips.get(i).cloned();
        if preview.play_facefx_with_body
            && let Some(bi) = preview.current_clip_index
            && let Some(body) = preview.available_clips.get(bi).cloned()
        {
            Some(merge_clips(&body, face.as_ref()))
        } else {
            face
        }
    } else {
        preview
            .current_clip_index
            .and_then(|i| preview.available_clips.get(i).cloned())
    };

    let empty_clip = AnimationClip {
        name: "RestPose".into(),
        target_rig: "".into(),
        frame_rate: 30.0,
        duration_seconds: 0.0,
        bone_tracks: Vec::new(),
        offsets_to_rest_pose: false,
    };

    // The first submesh defines the bone index space of the skinning palette.
    let palette_bones: Vec<ObjectBone> = if preview.is_composite {
        // A composite assembly contains several meshes with different bone sets.
        // The shared palette must be the rig that covers *all* of them — normally the
        // character's master skeleton. A mesh-embedded rig (often just the cloth) only
        // matches one submesh and leaves the rest bound to unrelated bones, which
        // distorts or explodes the geometry. Fall back to it only if no rig covers the
        // submeshes substantially better than the user's selection.
        let coverage = |bones: &[ObjectBone]| -> usize {
            preview
                .submeshes
                .iter()
                .map(|sm| map_rigs_by_name(bones, &sm.bones).matched)
                .sum()
        };
        let best = preview
            .available_rigs
            .iter()
            .max_by_key(|r| coverage(&r.bones))
            .map(|r| (r.bones.clone(), coverage(&r.bones)));
        let selected_cov = selected_rig_bones
            .as_deref()
            .map(coverage)
            .unwrap_or(0);
        best.and_then(|(bones, best_cov)| {
            (best_cov * 5 > selected_cov * 4).then_some(bones)
        })
        .or_else(|| selected_rig_bones.clone())
        .or_else(|| preview.submeshes.first().map(|sm| sm.bones.clone()))
        .unwrap_or_default()
    } else {
        preview
            .submeshes
            .first()
            .map(|sm| {
                if !sm.bones.is_empty() {
                    sm.bones.clone()
                } else {
                    selected_rig_bones.clone().unwrap_or_default()
                }
            })
            .unwrap_or_default()
    };

    // The rig that actually gets animated.
    let anim_bones: Vec<ObjectBone> = palette_bones.clone();

    let skinning: SkinningOutput = if palette_bones.is_empty() || anim_bones.is_empty() {
        SkinningOutput::default()
    } else {
        let clip = active_clip.as_ref().unwrap_or(&empty_clip);
        let time = if active_clip.is_some() {
            preview.current_time_seconds
        } else {
            0.0
        };
        compute_skinning_matrices(&palette_bones, &anim_bones, clip, time, is_root_motion)
    };

    let skin_matrices = skinning.matrices;
    let bone_positions = skinning.bone_positions;

    // Per-submesh remap from the local joint index space into the palette.
    // A submesh that embeds its own bones may order them differently from the
    // palette, so its joint indices have to be translated by bone name.
    let joint_remaps: Vec<Option<Vec<u16>>> = preview
        .submeshes
        .iter()
        .map(|sm| {
            if sm.bones.is_empty() {
                None
            } else {
                let mapping = map_rigs_by_name(&palette_bones, &sm.bones);
                Some(
                    mapping
                        .target_to_source
                        .iter()
                        .map(|&src| {
                            if src == usize::MAX {
                                u16::MAX
                            } else {
                                src as u16
                            }
                        })
                        .collect(),
                )
            }
        })
        .collect();

    let mut debug_lines = Vec::new();
    if show_skeleton && !anim_bones.is_empty() {
        let dummy_size = 0.025f32;
        let num_bones = anim_bones.len();

        for i in 0..num_bones {
            if i >= bone_positions.len() {
                continue;
            }

            let p_idx = anim_bones[i].parent_index;
            let child_raw = bone_positions[i];
            let child_pos = map_skeleton_coords(child_raw, cam.up_axis);

            if p_idx >= 0 && (p_idx as usize) < bone_positions.len() {
                let parent_raw = bone_positions[p_idx as usize];
                let parent_pos = map_skeleton_coords(parent_raw, cam.up_axis);

                debug_lines.push(GridVertex {
                    position: parent_pos,
                    color: [1.0, 0.0, 1.0, 0.9],
                });
                debug_lines.push(GridVertex {
                    position: child_pos,
                    color: [0.0, 1.0, 1.0, 0.9],
                });
            }

            let joint_color = [1.0, 0.8, 0.2, 1.0];

            debug_lines.push(GridVertex {
                position: [child_pos[0] - dummy_size, child_pos[1], child_pos[2]],
                color: joint_color,
            });
            debug_lines.push(GridVertex {
                position: [child_pos[0] + dummy_size, child_pos[1], child_pos[2]],
                color: joint_color,
            });

            debug_lines.push(GridVertex {
                position: [child_pos[0], child_pos[1] - dummy_size, child_pos[2]],
                color: joint_color,
            });
            debug_lines.push(GridVertex {
                position: [child_pos[0], child_pos[1] + dummy_size, child_pos[2]],
                color: joint_color,
            });

            debug_lines.push(GridVertex {
                position: [child_pos[0], child_pos[1], child_pos[2] - dummy_size],
                color: joint_color,
            });
            debug_lines.push(GridVertex {
                position: [child_pos[0], child_pos[1], child_pos[2] + dummy_size],
                color: joint_color,
            });
        }
    }

    let mut min = Vec3::splat(f32::INFINITY);
    let mut max = Vec3::splat(f32::NEG_INFINITY);

    for (submesh_index, sm) in preview.submeshes.iter().enumerate() {
        let remap = joint_remaps.get(submesh_index).and_then(|r| r.as_ref());

        for (i, &p) in sm.rest_positions.iter().enumerate() {
            // The mesh chunks are Z-up, the world is Y-up. Convert before the skinning,
            // because the skin matrices live in the world space of the skeleton chunks.
            let mut local_p = dx9_to_world(Vec3::from(p));

            if is_skinning && !skin_matrices.is_empty() && sm.has_skin_data {
                let j = sm.joints.get(i).copied().unwrap_or([0; 4]);
                let w = sm.weights.get(i).copied().unwrap_or(Vector4 {
                    x: 0.0,
                    y: 0.0,
                    z: 0.0,
                    w: 0.0,
                });
                let w_sum = w.x + w.y + w.z + w.w;
                if w_sum > 0.001 {
                    let slot = |local: u16| -> usize {
                        let mapped = match remap {
                            Some(r) => r.get(local as usize).copied().unwrap_or(u16::MAX),
                            None => local,
                        };
                        if mapped == u16::MAX {
                            return (local as usize).min(MAX_SKIN_BONES - 1);
                        }
                        (mapped as usize).min(MAX_SKIN_BONES - 1)
                    };
                    let m0 = skin_matrices
                        .get(slot(j[0]))
                        .copied()
                        .unwrap_or(Mat4::IDENTITY);
                    let m1 = skin_matrices
                        .get(slot(j[1]))
                        .copied()
                        .unwrap_or(Mat4::IDENTITY);
                    let m2 = skin_matrices
                        .get(slot(j[2]))
                        .copied()
                        .unwrap_or(Mat4::IDENTITY);
                    let m3 = skin_matrices
                        .get(slot(j[3]))
                        .copied()
                        .unwrap_or(Mat4::IDENTITY);

                    let blended = m0 * w.x + m1 * w.y + m2 * w.z + m3 * w.w;
                    local_p = blended.transform_point3(local_p);
                }
            }

            let tp = map_world_coords(local_p, cam.up_axis);
            min = min.min(Vec3::from(tp));
            max = max.max(Vec3::from(tp));
        }
    }

    let center = if min.x.is_finite() {
        (min + max) * 0.5
    } else {
        Vec3::ZERO
    };

    let aspect = 1.0f32;
    let fov_rad = cam.fov_degrees.to_radians().clamp(0.4, 2.0);
    let proj = perspective_rh_zo(fov_rad, aspect, 0.1, 2000.0);

    let eye = center
        + Vec3::new(
            cam.yaw.sin() * cam.pitch.cos() * cam.distance,
            cam.pitch.sin() * cam.distance,
            cam.yaw.cos() * cam.pitch.cos() * cam.distance,
        );
    let view = look_at_rh(eye, center, Vec3::Y);
    let view_proj = proj * view;

    if show_names && !bone_positions.is_empty() {
        for (b_idx, bone) in anim_bones.iter().enumerate() {
            if b_idx < bone_positions.len() {
                let tp = map_skeleton_coords(bone_positions[b_idx], cam.up_axis);
                let world_pos = Vec4::new(tp[0], tp[1], tp[2], 1.0);
                let clip_pos = view_proj * world_pos;

                if clip_pos.w > 0.05 {
                    let ndc = clip_pos.truncate() / clip_pos.w;
                    if ndc.x >= -1.05
                        && ndc.x <= 1.05
                        && ndc.y >= -1.05
                        && ndc.y <= 1.05
                        && ndc.z >= 0.0
                        && ndc.z <= 1.0
                    {
                        let sx = (ndc.x * 0.5 + 0.5) * 1024.0;
                        let sy = (1.0 - (ndc.y * 0.5 + 0.5)) * 1024.0;
                        bone_labels.push(crate::BoneLabel {
                            name: bone.name.clone().into(),
                            x: sx,
                            y: sy,
                        });
                    }
                }
            }
        }
    }

    let draw_data: Vec<SubmeshDrawData> = if show_mesh {
        preview
            .submeshes
            .iter()
            .enumerate()
            .map(|(index, sm)| SubmeshDrawData {
                positions: &sm.rest_positions,
                indices: &sm.indices,
                normals: &sm.rest_normals,
                tangents: &sm.rest_tangents,
                uvs: &sm.uvs,
                joints: &sm.joints,
                weights: &sm.weights,
                has_skin_data: sm.has_skin_data,
                joint_remap: joint_remaps.get(index).and_then(|r| r.as_deref()),
                texture: sm.texture.as_ref().map(|t| TextureData {
                    width: t.0,
                    height: t.1,
                    rgba: &t.2,
                }),
                normal_texture: sm.normal_texture.as_ref().map(|t| TextureData {
                    width: t.0,
                    height: t.1,
                    rgba: &t.2,
                }),
            })
            .collect()
    } else {
        Vec::new()
    };

    let render_size = if is_interacting {
        (512, 512)
    } else {
        (1024, 1024)
    };

    let options = RenderOptions {
        is_skinning_enabled: is_skinning,
        show_grid,
        show_wire,
        show_xray,
        size: render_size,
        bounds_min: min.into(),
        bounds_max: max.into(),
    };

    if let Some(renderer) = gpu_renderer {
        match renderer.render(&draw_data, &debug_lines, &skin_matrices, options, cam) {
            Ok(buf) => {
                let ui_h = ui_handle.clone();
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(ui) = ui_h.upgrade() {
                        ui.set_mesh_preview(Image::from_rgba8(buf));
                        ui.set_bone_labels(ModelRc::from(std::rc::Rc::new(VecModel::from(
                            bone_labels,
                        ))));
                    }
                });
            }
            Err(e) => eprintln!("[!] Viewport render error: {:#}", e),
        }
    }
}
