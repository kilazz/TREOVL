//! Rendering of the 3D viewport: camera framing, skinning and the draw call.

use std::sync::Arc;

use glam::{Mat4, Vec3, Vec4};
use parking_lot::Mutex;
use slint::{Image, ModelRc, VecModel};

use crate::AppWindow;
use crate::gui::{ActiveMeshPreview, AppState};
use treovl_core::engine::assets::animation::{
    AnimationClip, ObjectBone, SkinningOutput, compute_skinning_matrices, map_rigs_by_name,
    normalize_bone_name,
};
use treovl_core::engine::math::{
    GridVertex, MAX_SKIN_BONES, Vector3, Vector4, apply_up_axis, dx9_to_world,
};
use treovl_render::{
    RenderOptions, SubmeshDrawData, TextureData, ViewportCamera, WgpuRenderer, look_at_rh,
    map_palette_slot, perspective_rh_zo,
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

/// True for bones that only drive facial expression. `Back_High_Attach` is a FaceFX
/// attach point that also exists in the body skeleton: overriding its rotation twists
/// the whole head/neck chain, so it must keep the body clip's rotation.
fn is_face_feature_bone(name: &str) -> bool {
    const PREFIXES: &[&str] = &[
        "Jaw", "Lips", "Mouth", "Eye", "Wink", "Squint", "Eyebrow", "Nostril", "SideBurn",
        "Sideburn", "Ear_",
    ];
    PREFIXES.iter().any(|p| name.starts_with(p))
}

/// Drops body-chain motion from a FaceFX clip.
///
/// FaceFX rigs animate helper/attach bones that also exist in the body
/// skeleton — notably `Back_High_Attach`, whose rig-space translation can reach
/// ±2.9 units. That offset is meaningful only in the face rig; applying it to
/// the viewer's body skeleton detaches the head (the "flying head" bug). The
/// same applies to `Head25`, neck/head position helpers and other non-facial
/// nodes. Expressions (Jaw, Lips, Eyes, Brows, ...) are untouched.
fn sanitize_facefx_clip(mut clip: AnimationClip) -> AnimationClip {
    // Bones that exist in BOTH the FaceFX rig and the body skeleton. Their
    // FaceFX motion is expressed in face-rig space and must never be applied to
    // the body: it detaches/twists the head. `Back_High_Attach` is the worst
    // offender — translation up to 2.9 and a 180-degree rotation flip.
    const BODY_CHAIN_BONES: &[&str] = &["Back_High_Attach", "Back_High", "Head25", "Neck"];
    for track in &mut clip.bone_tracks {
        let body_chain = BODY_CHAIN_BONES
            .iter()
            .any(|b| normalize_bone_name(&track.bone_name) == normalize_bone_name(b));
        if !is_face_feature_bone(&track.bone_name) {
            for key in &mut track.translations {
                key.position = Vector3 {
                    x: 0.0,
                    y: 0.0,
                    z: 0.0,
                };
            }
        }
        if body_chain {
            for key in &mut track.rotations {
                key.rotation_quat = Vector4 {
                    x: 0.0,
                    y: 0.0,
                    z: 0.0,
                    w: 1.0,
                };
            }
        } else if is_face_feature_bone(&track.bone_name) {
            // FaceFX facial deltas are expressed in the face rig's local space and
            // are applied on top of the body bone's rest orientation/position. The
            // two rigs do not share rest transforms, so raw 45-80 degree lip
            // rotations and 0.14-unit mouth-corner offsets can blow the mouth
            // wide open in the viewer. Damp them to a plausible range; the
            // direction of every expression is preserved.
            //
            // Runtime switch for A/B testing without a rebuild:
            //   TREOVL_FACEFX_DAMP=0    → no damping (raw deltas)
            //   TREOVL_FACEFX_DAMP=0.5  → half the default
            //   TREOVL_FACEFX_DAMP=2    → twice the default
            let factor: f32 = std::env::var("TREOVL_FACEFX_DAMP")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(1.0);
            let max_translation = 0.035 * factor;
            let max_rotation = (12.0 * factor).to_radians();
            if factor <= 0.0 {
                continue;
            }
            for key in &mut track.translations {
                let p = &mut key.position;
                let m = p.x.abs().max(p.y.abs()).max(p.z.abs());
                if m > max_translation {
                    let s = max_translation / m;
                    p.x *= s;
                    p.y *= s;
                    p.z *= s;
                }
            }
            for key in &mut track.rotations {
                key.rotation_quat = clamp_quaternion_angle(key.rotation_quat, max_rotation);
            }
        }
    }
    clip
}

/// Scales a quaternion's rotation angle down to `max_angle` while preserving
/// its axis. Input may use either quaternion sign convention.
fn clamp_quaternion_angle(q: Vector4, max_angle: f32) -> Vector4 {
    let mut w = q.w;
    let mut v = [q.x, q.y, q.z];
    let n = (w * w + v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if n < 1e-8 {
        return Vector4 {
            x: 0.0,
            y: 0.0,
            z: 0.0,
            w: 1.0,
        };
    }
    w /= n;
    for x in &mut v {
        *x /= n;
    }
    if w < 0.0 {
        w = -w;
        for x in &mut v {
            *x = -*x;
        }
    }
    let angle = 2.0 * w.clamp(-1.0, 1.0).acos();
    if angle <= max_angle || angle < 1e-6 {
        return Vector4 {
            x: v[0],
            y: v[1],
            z: v[2],
            w,
        };
    }
    let target = angle.min(max_angle);
    let s = (target * 0.5).sin() / (angle * 0.5).sin();
    Vector4 {
        x: v[0] * s,
        y: v[1] * s,
        z: v[2] * s,
        w: (target * 0.5).cos(),
    }
}

/// Laplacian smoothing of skin weights over mesh adjacency.
///
/// Averages each vertex's `(joint, weight)` entries with those of its
/// edge-neighbors, keeps the strongest four joints and renormalizes to 1.
/// Used as an experimental toggle to see how the shipped crude weights would
/// behave if they had been smoothed at authoring time.
pub(crate) fn smooth_weights_laplacian(
    indices: &[u32],
    joints: &[[u16; 4]],
    weights: &[Vector4],
    strength: f32,
) -> (Vec<[u16; 4]>, Vec<Vector4>) {
    let n = joints.len().min(weights.len());
    let mut adjacency: Vec<Vec<usize>> = vec![Vec::new(); n];
    for tri in indices.as_chunks::<3>().0 {
        let (a, b, c) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
        for &(x, y) in &[(a, b), (b, c), (c, a)] {
            if x >= n || y >= n {
                continue;
            }
            if !adjacency[x].contains(&y) {
                adjacency[x].push(y);
            }
            if !adjacency[y].contains(&x) {
                adjacency[y].push(x);
            }
        }
    }
    let s = strength.clamp(0.0, 1.0);
    let mut out_j = joints[..n].to_vec();
    let mut out_w = weights[..n].to_vec();
    for v in 0..n {
        let neighbors = &adjacency[v];
        if neighbors.is_empty() {
            continue;
        }
        // Gather joint -> weight: own contribution + neighbor average.
        let mut acc: std::collections::HashMap<u16, f32> = std::collections::HashMap::new();
        let own = [weights[v].x, weights[v].y, weights[v].z, weights[v].w];
        for k in 0..4 {
            if own[k] > 1e-6 {
                *acc.entry(joints[v][k]).or_default() += own[k] * (1.0 - s);
            }
        }
        let share = s / neighbors.len() as f32;
        for &nb in neighbors {
            let w = weights[nb];
            for k in 0..4 {
                let val = [w.x, w.y, w.z, w.w][k];
                let contribution = val * share;
                if contribution > 1e-6 {
                    *acc.entry(joints[nb][k]).or_default() += contribution;
                }
            }
        }
        let mut top: Vec<(u16, f32)> = acc.into_iter().collect();
        top.sort_by(|a, b| b.1.total_cmp(&a.1));
        top.truncate(4);
        let sum: f32 = top.iter().map(|(_, w)| *w).sum();
        let mut nw = [0.0f32; 4];
        for k in 0..4 {
            if let Some(&(j, w)) = top.get(k) {
                out_j[v][k] = j;
                nw[k] = if sum > 1e-6 { w / sum } else { 0.0 };
            } else {
                out_j[v][k] = joints[v][k];
                nw[k] = 0.0;
            }
        }
        out_w[v] = Vector4 {
            x: nw[0],
            y: nw[1],
            z: nw[2],
            w: nw[3],
        };
    }
    (out_j, out_w)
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
    // Face curves are offsets from the rest pose while body curves are absolute. The
    // per-track flag lets the merged clip keep both conventions in one evaluation.
    // Both clips often animate the same bone (Jaw, Eyes, Back_High_Attach). Only facial
    // expression bones take the FaceFX rotation; bones shared with the body hierarchy
    // keep the body rotation. Absolute body translations (root motion) always stay.
    // Face-only bones are added verbatim.
    for face_track in &face.bone_tracks {
        let face_name = normalize_bone_name(&face_track.bone_name);
        if let Some(body_track) = merged
            .bone_tracks
            .iter_mut()
            .find(|t| normalize_bone_name(&t.bone_name) == face_name)
        {
            // Only expression bones may take the FaceFX rotation. Shared body-chain
            // bones (notably Back_High_Attach) must keep the body rotation or the head
            // snaps to the FaceFX rig's orientation.
            if !face_track.rotations.is_empty() && is_face_feature_bone(&face_track.bone_name) {
                body_track.rotations = face_track.rotations.clone();
            }
            if body_track.translations.is_empty() && !face_track.translations.is_empty() {
                body_track.translations = face_track.translations.clone();
                body_track.offset_to_rest = face.offsets_to_rest_pose || face_track.offset_to_rest;
            }
        } else {
            let mut track = face_track.clone();
            track.offset_to_rest = face.offsets_to_rest_pose || track.offset_to_rest;
            merged.bone_tracks.push(track);
        }
    }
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
        skin_debug,
        skin_debug_bone,
        smooth_weights,
        show_deform_clusters,
        surface_wire,
        wire_opacity,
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
            st.viewport.skin_debug,
            st.viewport.skin_debug_bone,
            st.viewport.smooth_weights,
            st.viewport.show_deform_clusters,
            st.viewport.surface_wire,
            st.viewport.wire_opacity,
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
        let face = preview
            .available_facefx_clips
            .get(i)
            .cloned()
            .map(sanitize_facefx_clip);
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
        let selected_cov = selected_rig_bones.as_deref().map(coverage).unwrap_or(0);
        best.and_then(|(bones, best_cov)| (best_cov * 5 > selected_cov * 4).then_some(bones))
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

    // Optional debug overlay: centers of the vertex-lighting deformation
    // clusters parsed from mesh sub-element 15 (three-axis crosses).
    if show_deform_clusters {
        for sm in &preview.submeshes {
            for center in &sm.deform_centers {
                let p = map_mesh_coords(glam::Vec3::from(*center), cam.up_axis);
                let s = 0.02f32;
                let c = [1.0, 0.65, 0.1, 1.0];
                debug_lines.push(GridVertex {
                    position: [p[0] - s, p[1], p[2]],
                    color: c,
                });
                debug_lines.push(GridVertex {
                    position: [p[0] + s, p[1], p[2]],
                    color: c,
                });
                debug_lines.push(GridVertex {
                    position: [p[0], p[1] - s, p[2]],
                    color: c,
                });
                debug_lines.push(GridVertex {
                    position: [p[0], p[1] + s, p[2]],
                    color: c,
                });
                debug_lines.push(GridVertex {
                    position: [p[0], p[1], p[2] - s],
                    color: c,
                });
                debug_lines.push(GridVertex {
                    position: [p[0], p[1], p[2] + s],
                    color: c,
                });
            }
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

    // Center on the REST bounds (cam.target), never on the skinned ones. Recomputing
    // this from animated vertices every frame drags the camera along with the root,
    // which makes root motion invisible and the character appear to float in place.
    let center = {
        let rest_target = Vec3::from(cam.target);
        if rest_target.is_finite() {
            rest_target
        } else if min.x.is_finite() {
            (min + max) * 0.5
        } else {
            Vec3::ZERO
        }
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

    // Optional experimental Laplacian smoothing of the shipped skin weights.
    type SmoothedSkin = (Vec<[u16; 4]>, Vec<Vector4>);
    let smoothed: Vec<Option<SmoothedSkin>> = if smooth_weights {
        preview
            .submeshes
            .iter()
            .map(|sm| {
                if sm.has_skin_data {
                    Some(smooth_weights_laplacian(
                        &sm.indices,
                        &sm.joints,
                        &sm.weights,
                        0.6,
                    ))
                } else {
                    None
                }
            })
            .collect()
    } else {
        (0..preview.submeshes.len()).map(|_| None).collect()
    };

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
                joints: smoothed
                    .get(index)
                    .and_then(|s| s.as_ref())
                    .map(|s| s.0.as_slice())
                    .unwrap_or(&sm.joints),
                weights: smoothed
                    .get(index)
                    .and_then(|s| s.as_ref())
                    .map(|s| s.1.as_slice())
                    .unwrap_or(&sm.weights),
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

    // The GPU renderer derives its camera and ground plane from these bounds. Feed it
    // the REST bounds: animated bounds make the camera chase the root bone, so root
    // motion is invisible and the model appears to float while the world slides by.
    let mut rest_min = Vec3::splat(f32::INFINITY);
    let mut rest_max = Vec3::splat(f32::NEG_INFINITY);
    for sm in &preview.submeshes {
        for &p in &sm.rest_positions {
            let tp = map_mesh_coords(p.into(), cam.up_axis);
            rest_min = rest_min.min(Vec3::from(tp));
            rest_max = rest_max.max(Vec3::from(tp));
        }
    }

    let options = RenderOptions {
        is_skinning_enabled: is_skinning,
        show_grid,
        show_wire,
        show_xray,
        skin_debug,
        skin_debug_bone,
        surface_wire,
        wire_opacity,
        size: render_size,
        bounds_min: if rest_min.x.is_finite() {
            rest_min
        } else {
            min
        }
        .into(),
        bounds_max: if rest_min.x.is_finite() {
            rest_max
        } else {
            max
        }
        .into(),
    };

    if let Some(renderer) = gpu_renderer {
        match renderer.render(&draw_data, &debug_lines, &skin_matrices, options, cam) {
            Ok(buf) => {
                // Per-bone influence across all submeshes, normalized to 0..1.
                // Lets the inspector show every bone at once and click through
                // to a per-bone weight heatmap.
                let mut influence = vec![0.0f32; palette_bones.len().max(1)];
                for (si, sm) in preview.submeshes.iter().enumerate() {
                    let remap = joint_remaps.get(si).and_then(|r| r.as_deref());
                    for (vi, w) in sm.weights.iter().enumerate() {
                        let j = sm.joints.get(vi).copied().unwrap_or([0; 4]);
                        let entries = [(j[0], w.x), (j[1], w.y), (j[2], w.z), (j[3], w.w)];
                        for (local, weight) in entries {
                            let slot = map_palette_slot(local, remap) as usize;
                            if let Some(v) = influence.get_mut(slot) {
                                *v += weight;
                            }
                        }
                    }
                }
                let peak = influence.iter().copied().fold(0.0f32, f32::max);
                if peak > 0.0 {
                    for v in &mut influence {
                        *v /= peak;
                    }
                }
                // Keep the rig's own bone order (its tree) — do not sort by
                // influence. The slot is the index in that order.
                let bone_names: Vec<slint::SharedString> = palette_bones
                    .iter()
                    .map(|b| b.name.clone().into())
                    .collect();
                let bone_weights: Vec<f32> = influence;
                let bone_slots: Vec<i32> = (0..palette_bones.len() as i32).collect();

                let ui_h = ui_handle.clone();
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(ui) = ui_h.upgrade() {
                        ui.set_mesh_preview(Image::from_rgba8(buf));
                        ui.set_bone_labels(ModelRc::from(std::rc::Rc::new(VecModel::from(
                            bone_labels,
                        ))));
                        ui.set_skin_bone_names(ModelRc::from(std::rc::Rc::new(VecModel::from(
                            bone_names,
                        ))));
                        ui.set_skin_bone_weights(ModelRc::from(std::rc::Rc::new(VecModel::from(
                            bone_weights,
                        ))));
                        ui.set_skin_bone_slots(ModelRc::from(std::rc::Rc::new(VecModel::from(
                            bone_slots,
                        ))));
                    }
                });
            }
            Err(e) => eprintln!("[!] Viewport render error: {:#}", e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use treovl_core::engine::assets::animation::{
        BoneTrack, KeyframeRotation, KeyframeTranslation,
    };
    use treovl_core::engine::math::{BoneRotation, Vector3, Vector4};

    fn clip(name: &str, offsets: bool) -> AnimationClip {
        AnimationClip {
            name: name.into(),
            target_rig: "".into(),
            frame_rate: 30.0,
            duration_seconds: 1.0,
            bone_tracks: Vec::new(),
            offsets_to_rest_pose: offsets,
        }
    }

    fn rot(z: f32) -> KeyframeRotation {
        KeyframeRotation {
            time_seconds: 0.0,
            rotation_euler: BoneRotation::default(),
            rotation_quat: Vector4 {
                x: 0.0,
                y: 0.0,
                z,
                w: 1.0,
            },
        }
    }

    fn trans(x: f32) -> KeyframeTranslation {
        KeyframeTranslation {
            time_seconds: 0.0,
            position: Vector3 { x, y: 0.0, z: 0.0 },
        }
    }

    #[test]
    fn laplacian_smoothing_normalizes_and_spreads_weight() {
        // Two triangles sharing an edge: v0 bound 100% to joint 1,
        // v1/v2 bound 100% to joint 2. After smoothing v0 must share some
        // weight with joint 2 and all sums must stay 1.
        let joints = [[1u16, 0, 0, 0], [2, 0, 0, 0], [2, 0, 0, 0]];
        let weights = [
            Vector4 {
                x: 1.0,
                y: 0.0,
                z: 0.0,
                w: 0.0,
            },
            Vector4 {
                x: 1.0,
                y: 0.0,
                z: 0.0,
                w: 0.0,
            },
            Vector4 {
                x: 1.0,
                y: 0.0,
                z: 0.0,
                w: 0.0,
            },
        ];
        let (j, w) = smooth_weights_laplacian(&[0, 1, 2], &joints, &weights, 0.5);
        assert!(j[0].contains(&1) && j[0].contains(&2), "joints {:?}", j[0]);
        assert!(
            w[0].x > 0.1 && w[0].y > 0.1,
            "own+neighbor weights {:?}",
            w[0]
        );
        for row in &w {
            let sum = row.x + row.y + row.z + row.w;
            assert!((sum - 1.0).abs() < 1e-5, "sum {sum}");
        }
        // strength 0 is a no-op
        let (j0, w0) = smooth_weights_laplacian(&[0, 1, 2], &joints, &weights, 0.0);
        assert_eq!(j0, joints.to_vec());
        assert_eq!(w0[0].x, 1.0);
    }

    #[test]
    fn clamp_quaternion_angle_preserves_axis_and_sign() {
        // 180-degree flip about Z.
        let q = Vector4 {
            x: 0.0,
            y: 0.0,
            z: 1.0,
            w: 0.0,
        };
        let c = clamp_quaternion_angle(q, (30f32).to_radians());
        let angle = 2.0 * c.w.acos();
        assert!(
            (angle - (30f32).to_radians()).abs() < 1e-5,
            "angle {angle:?}"
        );
        let axis_len = (c.x * c.x + c.y * c.y + c.z * c.z).sqrt();
        assert!(
            axis_len > 1e-6 && c.z / axis_len > 0.99,
            "axis must stay Z: {c:?}"
        );
        // Identity stays identity; same quaternion with negative sign also works.
        let i = clamp_quaternion_angle(
            Vector4 {
                x: 0.0,
                y: 0.0,
                z: 0.0,
                w: -1.0,
            },
            0.5,
        );
        assert!((i.w - 1.0).abs() < 1e-6);
    }

    #[test]
    fn sanitize_damps_facial_amplitude() {
        let mut face = clip("face", true);
        face.bone_tracks.push(BoneTrack {
            bone_name: "Lips_Lower_Inner_R".into(),
            rotations: vec![KeyframeRotation {
                time_seconds: 0.0,
                rotation_euler: BoneRotation::default(),
                rotation_quat: Vector4 {
                    x: 0.2,
                    y: 0.0,
                    z: 0.6,
                    w: -0.77,
                },
            }],
            translations: vec![KeyframeTranslation {
                time_seconds: 0.0,
                position: Vector3 {
                    x: 0.0,
                    y: 0.14,
                    z: 0.0,
                },
            }],
            offset_to_rest: true,
        });
        let clean = sanitize_facefx_clip(face);
        let t = &clean.bone_tracks[0];
        assert!(t.translations[0].position.y <= 0.0351, "lip offset damped");
        let ang = 2.0 * t.rotations[0].rotation_quat.w.acos();
        assert!(
            ang <= (12f32).to_radians() + 1e-4,
            "lip rotation damped: {ang:?}"
        );
    }

    #[test]
    fn sanitize_drops_body_chain_translations_but_keeps_expressions() {
        let mut face = clip("face", true);
        face.bone_tracks.push(BoneTrack {
            bone_name: "Back_High_Attach".into(),
            rotations: vec![rot(0.5)],
            translations: vec![KeyframeTranslation {
                time_seconds: 0.0,
                position: Vector3 {
                    x: 0.0,
                    y: 2.8952,
                    z: 0.0,
                },
            }],
            offset_to_rest: true,
        });
        face.bone_tracks.push(BoneTrack {
            bone_name: "Jaw".into(),
            rotations: Vec::new(),
            translations: vec![trans(0.19)],
            offset_to_rest: true,
        });
        let clean = sanitize_facefx_clip(face);
        let attach = clean
            .bone_tracks
            .iter()
            .find(|t| t.bone_name == "Back_High_Attach")
            .unwrap();
        assert_eq!(
            attach.translations[0].position.y, 0.0,
            "body-chain translation must be removed (flying head)"
        );
        assert_eq!(
            attach.rotations[0].rotation_quat.z, 0.0,
            "body-chain rotation must be removed (twisting head)"
        );
        assert_eq!(attach.rotations[0].rotation_quat.w, 1.0);
        let jaw = clean
            .bone_tracks
            .iter()
            .find(|t| t.bone_name == "Jaw")
            .unwrap();
        assert!(
            (jaw.translations[0].position.x - 0.035).abs() < 1e-6,
            "facial translation damped but retained: {:?}",
            jaw.translations[0].position
        );
    }

    #[test]
    fn merge_keeps_absolute_body_and_offset_face_curves() {
        let mut body = clip("body", false);
        body.bone_tracks.push(BoneTrack {
            bone_name: "Jaw".into(),
            rotations: vec![rot(0.1)],
            translations: vec![trans(5.0)],
            offset_to_rest: false,
        });
        body.bone_tracks.push(BoneTrack {
            bone_name: "Back_High_Attach".into(),
            rotations: vec![rot(0.2)],
            translations: Vec::new(),
            offset_to_rest: false,
        });
        let mut face = clip("face", true);
        face.bone_tracks.push(BoneTrack {
            bone_name: "Jaw".into(),
            rotations: vec![rot(0.9)],
            translations: vec![trans(0.25)],
            offset_to_rest: true,
        });
        face.bone_tracks.push(BoneTrack {
            bone_name: "Lips_Upper".into(),
            rotations: vec![rot(0.7)],
            translations: vec![trans(0.5)],
            offset_to_rest: true,
        });
        face.bone_tracks.push(BoneTrack {
            bone_name: "Back_High_Attach".into(),
            rotations: vec![rot(0.8)],
            translations: Vec::new(),
            offset_to_rest: true,
        });

        let merged = merge_clips(&body, Some(&face));
        assert!(!merged.offsets_to_rest_pose);
        assert_eq!(merged.bone_tracks.len(), 3);

        // A shared body-chain bone must keep the body rotation: the FaceFX value is
        // expressed in the face rig's space and would twist the head.
        let attach = merged
            .bone_tracks
            .iter()
            .find(|t| t.bone_name == "Back_High_Attach")
            .unwrap();
        assert!((attach.rotations[0].rotation_quat.z - 0.2).abs() < 1.0e-6);

        let jaw = merged
            .bone_tracks
            .iter()
            .find(|t| t.bone_name == "Jaw")
            .unwrap();
        // Face rotation wins for the shared bone, but the body keeps its absolute
        // translation (so root/body motion is not replaced by a face offset).
        assert!((jaw.rotations[0].rotation_quat.z - 0.9).abs() < 1.0e-6);
        assert!((jaw.translations[0].position.x - 5.0).abs() < 1.0e-6);
        assert!(!jaw.offset_to_rest);

        let lips = merged
            .bone_tracks
            .iter()
            .find(|t| t.bone_name == "Lips_Upper")
            .unwrap();
        assert!(lips.offset_to_rest);
        assert!((lips.translations[0].position.x - 0.5).abs() < 1.0e-6);
    }

    #[test]
    fn head25_keeps_body_rotation() {
        // Head25 is the head-chain bone in the body skeleton; FaceFX animates it
        // in the face rig's space. Applying that rotation to the body head twists
        // the whole head/neck chain, so merge_clips must keep the body rotation.
        assert!(!is_face_feature_bone("Head25"));
        let mut body = clip("body", false);
        body.bone_tracks.push(BoneTrack {
            bone_name: "Head25".into(),
            rotations: vec![rot(0.2)],
            translations: Vec::new(),
            offset_to_rest: false,
        });
        let mut face = clip("face", true);
        face.bone_tracks.push(BoneTrack {
            bone_name: "Head25".into(),
            rotations: vec![rot(0.9)],
            translations: Vec::new(),
            offset_to_rest: true,
        });
        let merged = merge_clips(&body, Some(&face));
        let head = merged
            .bone_tracks
            .iter()
            .find(|t| t.bone_name == "Head25")
            .unwrap();
        assert!((head.rotations[0].rotation_quat.z - 0.2).abs() < 1.0e-6);
    }
}
