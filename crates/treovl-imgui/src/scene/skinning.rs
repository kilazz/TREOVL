//! Pure skinning evaluation and skeleton line building for the viewport.
//! Kept separate from GPU/resource management in `scene.rs`.
//!
//! The NLA evaluator samples every enabled track at the master time, blends
//! their matrices in track order (Replace = weighted lerp, Add = weighted
//! delta on top), and returns one pose. Both the mesh and the skeleton use
//! that same pose, so they can never disagree.
use std::collections::HashSet;

use crate::state::{InfluenceKey, NlaBlend, NlaTrack};
use glam::{Mat4, Vec3};
use treovl_core::engine::assets::animation::{
    AnimationClip, ObjectBone,
    kinematics::{compute_skinning_matrices, sample_rotation},
    rig::{bone_quaternion, normalize_bone_name},
};
use treovl_core::engine::math::GridVertex;

pub(crate) struct SkinFrame {
    pub(crate) matrices: Vec<Mat4>,
    pub(crate) lines: Vec<GridVertex>,
    /// Bone names with animated world positions (for the Names overlay).
    pub(crate) bone_world: Vec<(String, [f32; 3])>,
}

/// A blended pose in the MESH bone palette space.
pub(crate) struct SampledPose {
    /// Empty when no track is active — the mesh then stays in bind pose.
    pub(crate) matrices: Vec<Mat4>,
    /// Mesh-space joint positions for the skeleton overlay.
    pub(crate) positions: Vec<Vec3>,
    /// Animated-rig joint positions (for `Show: Rig`).
    pub(crate) rig_positions: Vec<Vec3>,
}

#[inline]
fn smoothstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Linear interpolation of a track's influence curve in CLIP time.
fn sample_influence(keys: &[InfluenceKey], t: f32) -> f32 {
    if keys.is_empty() {
        return 1.0;
    }
    if t <= keys[0].time {
        return keys[0].value;
    }
    for pair in keys.windows(2) {
        if t <= pair[1].time {
            let span = (pair[1].time - pair[0].time).max(1e-4);
            let k = ((t - pair[0].time) / span).clamp(0.0, 1.0);
            return pair[0].value * (1.0 - k) + pair[1].value * k;
        }
    }
    keys.last().map(|k| k.value).unwrap_or(1.0)
}

/// Sample and blend all active NLA tracks at `time` (master seconds).
pub(crate) fn sample_tracks(
    mesh_bones: &[ObjectBone],
    anim_bones: &[ObjectBone],
    tracks: &[NlaTrack],
    time: f32,
    root_motion: bool,
) -> SampledPose {
    // The first clip supplies the full pose: even bones without their own
    // track inherit parent motion through the hierarchy. Keeping only
    // directly-tracked bones at identity froze the head while the body moved.
    let mut matrices: Vec<Mat4> = Vec::new();
    // The core rig builder supplies exact bind globals in the same Y-up space
    // as the rendered mesh. Local bone translations must NOT be accumulated
    // manually — that put the skeleton far away from the model.
    let empty_clip = AnimationClip {
        name: "bind".into(),
        target_rig: String::new(),
        frame_rate: 30.0,
        duration_seconds: 0.0,
        bone_tracks: Vec::new(),
        offsets_to_rest_pose: false,
    };
    let bind_out = compute_skinning_matrices(mesh_bones, anim_bones, &empty_clip, 0.0, root_motion);
    let mut bind_positions: Vec<Vec3> = bind_out
        .bind_pose
        .global
        .iter()
        .map(|m| m.transform_point3(Vec3::ZERO))
        .collect();
    let mut positions = bind_positions.clone();
    let rig_bind: Vec<Vec3> = {
        let rig_out =
            compute_skinning_matrices(anim_bones, anim_bones, &empty_clip, 0.0, root_motion);
        rig_out
            .bind_pose
            .global
            .iter()
            .map(|m| m.transform_point3(Vec3::ZERO))
            .collect()
    };
    let mut rig_positions = rig_bind.clone();
    let any_solo = tracks.iter().any(|t| t.solo);

    for track in tracks.iter().filter(|t| !t.muted && (!any_solo || t.solo)) {
        let Some(clip) = track.clip.as_ref() else {
            continue;
        };
        let local = time - track.offset;
        if local < 0.0 {
            continue;
        }
        let scale = track.time_scale.max(0.01);
        let raw_sample = local * scale;
        let clip_duration = clip.duration_seconds.max(1e-4);
        let sample = if track.loop_enabled && clip_duration > 0.0 {
            raw_sample % clip_duration
        } else {
            if raw_sample > clip_duration {
                continue;
            }
            raw_sample
        };
        let strip_length = clip_duration / scale;

        // Influence = keyframed curve (or constant weight) × fade envelope.
        let base_influence = if track.influence_keys.is_empty() {
            track.weight
        } else {
            sample_influence(&track.influence_keys, sample)
        };
        let mut weight = base_influence.clamp(0.0, 1.0);
        if track.fade_in > 0.0 && local < track.fade_in {
            weight *= smoothstep(local / track.fade_in);
        }
        if track.fade_out > 0.0 && local > strip_length - track.fade_out {
            weight *= smoothstep((strip_length - local) / track.fade_out);
        }
        if weight < 1e-4 {
            continue;
        }

        // FaceFX is a separate layer, like in CE's Character Tool: evaluate
        // it in the mesh's own rig and overlay only the bones its clip owns.
        // Blending it through the shared body palette made face rotations
        // inherit the wrong bind space and tore the head away.
        let is_face = track.name.to_ascii_lowercase().contains("face");
        if is_face {
            // Temporary one-shot diagnostic: compare clip tracks with the
            // actual mesh bones and print the quaternion conventions.
            static FACEFX_DUMP: std::sync::Once = std::sync::Once::new();
            FACEFX_DUMP.call_once(|| {
                use std::io::Write;
                let Ok(mut file) = std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open("facefx_debug.txt")
                else {
                    return;
                };
                let mesh_names: HashSet<String> = mesh_bones
                    .iter()
                    .map(|b| normalize_bone_name(&b.name))
                    .collect();
                let unmatched: Vec<&str> = clip
                    .bone_tracks
                    .iter()
                    .filter(|t| !mesh_names.contains(&normalize_bone_name(&t.bone_name)))
                    .map(|t| t.bone_name.as_str())
                    .collect();
                let _ = writeln!(
                    file,
                    "[FaceFX DBG] clip='{}' tracks={} mesh_bones={} unmatched={:?}",
                    clip.name,
                    clip.bone_tracks.len(),
                    mesh_bones.len(),
                    unmatched
                );
                let mut shown = 0;
                for tr in &clip.bone_tracks {
                    let key = normalize_bone_name(&tr.bone_name);
                    let Some(bi) = mesh_bones
                        .iter()
                        .position(|b| normalize_bone_name(&b.name) == key)
                    else {
                        continue;
                    };
                    let sampled = sample_rotation(&tr.rotations, sample);
                    let rest = bone_quaternion(&mesh_bones[bi]);
                    let delta = rest.inverse() * sampled;
                    let trans_len = tr
                        .translations
                        .first()
                        .map(|k| {
                            (k.position.x * k.position.x
                                + k.position.y * k.position.y
                                + k.position.z * k.position.z)
                                .sqrt()
                        })
                        .unwrap_or(0.0);
                    let _ = writeln!(
                        file,
                        "[FaceFX DBG] bone='{}' rest={:?} sampled={:?} delta={:?} trans_len={:.4}",
                        tr.bone_name, rest, sampled, delta, trans_len
                    );
                    shown += 1;
                    if shown >= 3 {
                        break;
                    }
                }
            });

            let face = compute_skinning_matrices(mesh_bones, mesh_bones, clip, sample, root_motion);
            let animated: HashSet<String> = clip
                .bone_tracks
                .iter()
                .map(|t| normalize_bone_name(&t.bone_name))
                .collect();
            // Even when FaceFX is the only track, start from bind pose. Using
            // `face.matrices` here would apply the clip's translation offsets
            // to root/attach bones and stretch the whole mesh.
            if matrices.is_empty() {
                matrices = vec![Mat4::IDENTITY; mesh_bones.len()];
                bind_positions = face
                    .bind_pose
                    .global
                    .iter()
                    .map(|m| m.transform_point3(Vec3::ZERO))
                    .collect();
                positions = bind_positions.clone();
            }
            {
                // Compose only the face's local rotation delta. Multiplying
                // two full skin matrices (face * body) double-transforms the
                // bind-to-pose mapping and stretches the mesh.
                let bind_global = &face.bind_pose.global;
                for (index, matrix) in matrices.iter_mut().enumerate() {
                    let Some(bone) = mesh_bones.get(index) else {
                        continue;
                    };
                    let key = normalize_bone_name(&bone.name);
                    // FaceFX clips contain helper tracks (Back_High_Attach,
                    // Head25, Root, Neck). Rotating an attach/root bone swings
                    // the whole face part away from the body. Only actual
                    // facial features belong in this layer.
                    let is_helper = key.contains("attach")
                        || key.contains("root")
                        || key.contains("neck")
                        || key.contains("back_high")
                        || key.contains("shoulder")
                        || key == "head"
                        || key == "head25";
                    if is_helper || !animated.contains(&key) {
                        continue;
                    }
                    let Some(track) = clip
                        .bone_tracks
                        .iter()
                        .find(|t| normalize_bone_name(&t.bone_name) == key)
                    else {
                        continue;
                    };
                    if track.rotations.is_empty() {
                        continue;
                    }
                    let sampled = sample_rotation(&track.rotations, sample);
                    let rest = bone_quaternion(bone);
                    let delta = rest.inverse() * sampled;
                    let bind = bind_global.get(index).copied().unwrap_or(Mat4::IDENTITY);
                    let local_delta = bind * Mat4::from_quat(delta) * bind.inverse();
                    let layered = *matrix * local_delta;
                    *matrix = *matrix * (1.0 - weight) + layered * weight;
                    positions[index] = matrix.transform_point3(bind_positions[index]);
                }
            }
            continue;
        }

        let out = compute_skinning_matrices(mesh_bones, anim_bones, clip, sample, root_motion);
        if matrices.is_empty() {
            matrices = out.matrices.clone();
            bind_positions = out
                .bind_pose
                .global
                .iter()
                .map(|m| m.transform_point3(Vec3::ZERO))
                .collect();
            positions = bind_positions.clone();
            rig_positions = out.bone_positions.clone();
            continue;
        }
        let animated: HashSet<String> = clip
            .bone_tracks
            .iter()
            .map(|t| normalize_bone_name(&t.bone_name))
            .collect();
        if matrices.len() != out.matrices.len() {
            matrices = vec![Mat4::IDENTITY; out.matrices.len()];
            // Use the exact bind globals produced by the core rig builder.
            bind_positions = out
                .bind_pose
                .global
                .iter()
                .map(|m| m.transform_point3(Vec3::ZERO))
                .collect();
            positions = bind_positions.clone();
        }

        for (index, (dst, src)) in matrices.iter_mut().zip(out.matrices.iter()).enumerate() {
            // A FaceFX clip only owns a handful of face bones. Blending the
            // WHOLE pose toward it would drag every body bone halfway back to
            // bind pose and break the skeleton/mesh.
            let affects = mesh_bones
                .get(index)
                .is_some_and(|b| animated.contains(&normalize_bone_name(&b.name)));
            if !affects {
                continue;
            }
            match track.blend {
                NlaBlend::Replace => *dst = *dst * (1.0 - weight) + *src * weight,
                NlaBlend::Add => *dst += (*src - Mat4::IDENTITY) * weight,
            }
        }
        for (index, (dst, src)) in rig_positions
            .iter_mut()
            .zip(out.bone_positions.iter())
            .enumerate()
        {
            let affects = anim_bones
                .get(index)
                .is_some_and(|b| animated.contains(&normalize_bone_name(&b.name)));
            if !affects {
                continue;
            }
            match track.blend {
                NlaBlend::Replace => *dst = *dst * (1.0 - weight) + *src * weight,
                NlaBlend::Add => *dst += (*src - rig_bind[index]) * weight,
            }
        }
    }

    // Joint positions come from the SAME blended matrices that deform the
    // mesh. Deriving them from the animated-rig position list used to leave
    // unmapped bones at their local translations, which looked like a second,
    // stretched skeleton.
    if !matrices.is_empty() {
        for (i, matrix) in matrices.iter().enumerate() {
            positions[i] = matrix.transform_point3(bind_positions[i]);
        }
    }

    // No active clip still needs a full-length bind pose. An empty list made
    // the batched skin palette shorter than the bone count and crashed when
    // assembling parts and copying matrices by bone name.
    if matrices.is_empty() {
        matrices = vec![Mat4::IDENTITY; mesh_bones.len()];
        positions = bind_positions;
    }

    SampledPose {
        matrices,
        positions,
        rig_positions,
    }
}

/// Build the NLA-blended pose, skeleton lines and name labels.
fn push_skeleton(
    lines: &mut Vec<GridVertex>,
    bones: &[ObjectBone],
    positions: &[Vec3],
    face_bones: &[&str],
) {
    const D: f32 = 0.025;
    for (i, bone) in bones.iter().enumerate() {
        let child = positions.get(i).copied().unwrap_or(Vec3::new(
            bone.matrix[12],
            bone.matrix[13],
            bone.matrix[14],
        ));
        let parent_idx = bone.parent_index;
        if parent_idx >= 0 && (parent_idx as usize) < bones.len() {
            let parent_bone = &bones[parent_idx as usize];
            let parent = positions
                .get(parent_idx as usize)
                .copied()
                .unwrap_or(Vec3::new(
                    parent_bone.matrix[12],
                    parent_bone.matrix[13],
                    parent_bone.matrix[14],
                ));
            let face_bone = face_bones.contains(&bone.name.as_str());
            lines.push(GridVertex {
                position: [parent.x, parent.y, parent.z],
                color: if face_bone {
                    [1.0, 0.85, 0.3, 0.95]
                } else {
                    [1.0, 0.0, 1.0, 0.9]
                },
            });
            lines.push(GridVertex {
                position: [child.x, child.y, child.z],
                color: if face_bone {
                    [0.3, 1.0, 0.8, 0.95]
                } else {
                    [0.0, 1.0, 1.0, 0.9]
                },
            });
        }
        for axis in 0..3 {
            let mut a = [child.x, child.y, child.z];
            let mut c = a;
            a[axis] -= D;
            c[axis] += D;
            let color = [1.0, 0.8, 0.2, 1.0];
            lines.push(GridVertex { position: a, color });
            lines.push(GridVertex { position: c, color });
        }
    }
}

pub(crate) fn evaluate(
    mesh_palette: &[ObjectBone],
    rig_bones: &[ObjectBone],
    tracks: &[NlaTrack],
    time: f32,
    root_motion: bool,
    show_skeleton: bool,
    skeleton_target: usize,
) -> SkinFrame {
    let mesh_bones = if mesh_palette.is_empty() {
        rig_bones
    } else {
        mesh_palette
    };
    let anim_bones = if rig_bones.is_empty() {
        mesh_bones
    } else {
        rig_bones
    };
    let pose = sample_tracks(mesh_bones, anim_bones, tracks, time, root_motion);

    // Highlight bones driven by a face track inside the same skeleton.
    let face_bones: Vec<&str> = tracks
        .iter()
        .filter(|t| t.name.to_ascii_lowercase().contains("face"))
        .filter(|t| !t.muted)
        .flat_map(|t| t.clip.iter())
        .flat_map(|c| c.bone_tracks.iter().map(|b| b.bone_name.as_str()))
        .collect();

    let mut lines = Vec::new();
    if show_skeleton {
        let show_mesh = skeleton_target != 1;
        let show_rig = skeleton_target != 0;
        if show_mesh {
            push_skeleton(&mut lines, mesh_bones, &pose.positions, &face_bones);
        }
        if show_rig && !anim_bones.is_empty() {
            push_skeleton(&mut lines, anim_bones, &pose.rig_positions, &face_bones);
        }
    }

    // Names follow the mesh palette unless only the rig is shown.
    let (label_bones, label_positions) = if skeleton_target == 1 {
        (anim_bones, pose.rig_positions.as_slice())
    } else {
        (mesh_bones, pose.positions.as_slice())
    };
    let bone_world = label_bones
        .iter()
        .enumerate()
        .map(|(i, b)| {
            let p = label_positions.get(i).copied().unwrap_or(Vec3::new(
                b.matrix[12],
                b.matrix[13],
                b.matrix[14],
            ));
            (b.name.clone(), [p.x, p.y, p.z])
        })
        .collect();

    SkinFrame {
        matrices: pose.matrices,
        lines,
        bone_world,
    }
}
#[cfg(test)]
mod tests {
    use super::sample_influence;
    use crate::state::InfluenceKey;
    use treovl_core::engine::assets::geometry::{
        DanglingReference, GeometryLoader, Pack, bind, pose_skeleton, skin_vertices,
    };

    #[test]
    fn loads_a_shipped_character_through_the_geometry_loader() {
        let resources = treovl_base::data::test_game_root().join("Resources");
        let pack_path = resources.join("Character Beetle.prp");
        if !pack_path.exists() {
            return;
        }
        let instance = wgpu::Instance::default();
        let Ok(adapter) =
            pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: None,
                force_fallback_adapter: false,
                apply_limit_buckets: false,
            }))
        else {
            return;
        };
        if !adapter
            .features()
            .contains(wgpu::Features::TEXTURE_FORMAT_16BIT_NORM)
        {
            return;
        }
        let bindless = wgpu::Features::TEXTURE_BINDING_ARRAY
            | wgpu::Features::SAMPLED_TEXTURE_AND_STORAGE_BUFFER_ARRAY_NON_UNIFORM_INDEXING
            | wgpu::Features::PARTIALLY_BOUND_BINDING_ARRAY;
        if !adapter.features().contains(bindless) {
            return;
        }
        let Ok((device, queue)) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
                required_features: wgpu::Features::TEXTURE_FORMAT_16BIT_NORM | bindless,
                required_limits: wgpu::Limits {
                    max_storage_textures_per_shader_stage: 8,
                    max_binding_array_elements_per_shader_stage:
                        adapter.limits().max_binding_array_elements_per_shader_stage,
                    ..wgpu::Limits::default()
                },
                ..Default::default()
            }))
        else {
            return;
        };
        let mut scene = crate::scene::SceneRenderer::new(
            &device,
            queue.clone(),
            wgpu::TextureFormat::Rgba8UnormSrgb,
            128,
            128,
        );
        let (vertices, model) = scene
            .load_geometry_pack(&pack_path)
            .expect("geometry character");
        assert!(vertices > 0, "{model} loaded no vertices");
        assert!(!scene.parts.is_empty(), "{model} loaded no parts");
        let (rest, remaps) = scene.geometry_palette().expect("geometry palette");
        assert!(!rest.is_empty());
        assert_eq!(remaps.len(), scene.parts.len());
        assert!(rest.iter().all(|matrix| matrix.is_finite()));
        let duration = scene.timeline().2.max(0.1);
        scene.set_time(duration * 0.5);
        let (posed, _) = scene.geometry_palette().expect("posed palette");
        assert!(
            rest != posed,
            "{model} did not animate its geometry palette"
        );

        // Render the loaded character twice through the app's GPU path and
        // check that the geometry pose actually changes the pixels.
        let read = |scene: &crate::scene::SceneRenderer| {
            let (width, height) = (scene.width, scene.height);
            let stride = (width * 4).div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
                * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Geometry Character Readback"),
                size: (stride * height) as u64,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Geometry Character Readback Encoder"),
            });
            encoder.copy_texture_to_buffer(
                scene.texture.as_image_copy(),
                wgpu::TexelCopyBufferInfo {
                    buffer: &buffer,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(stride),
                        rows_per_image: Some(height),
                    },
                },
                wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
            );
            let submission = queue.submit(std::iter::once(encoder.finish()));
            let slice = buffer.slice(..);
            let (tx, rx) = std::sync::mpsc::channel();
            slice.map_async(wgpu::MapMode::Read, move |result| {
                let _ = tx.send(result);
            });
            device
                .poll(wgpu::PollType::Wait {
                    submission_index: Some(submission),
                    timeout: None,
                })
                .expect("poll");
            rx.recv().expect("map channel").expect("map");
            let data = slice.get_mapped_range().expect("mapped range").to_vec();
            buffer.unmap();
            data
        };
        scene.playing = false;
        scene.set_time(0.0);
        scene.render(&device, &queue, 0.0);
        let rest_pixels = read(&scene);
        scene.set_time(scene.timeline().2 * 0.5);
        scene.render(&device, &queue, 0.0);
        let posed_pixels = read(&scene);
        assert_eq!(rest_pixels.len(), posed_pixels.len());
        assert!(
            rest_pixels != posed_pixels,
            "{model} did not change a GPU frame through the geometry palette"
        );
    }

    #[test]
    fn geometry_pose_and_skinning_run_on_a_shipped_character() {
        let resources = treovl_base::data::test_game_root().join("Resources");
        let mut packs = Vec::new();
        for name in ["Character Beetle.prp", "Human Standard [Shared].prp"] {
            let path = resources.join(name);
            if path.exists()
                && let Ok(pack) = Pack::open_prp(&path)
            {
                packs.push(pack);
            }
        }
        if packs.is_empty() {
            return;
        }
        let loader = GeometryLoader::from_installation(packs, DanglingReference::MatchByName);
        let mut posed = 0;
        let mut deformed = 0;
        for loc in loader.models().iter().take(12) {
            let chunk = loader.record(loc).expect("record").chunk.clone();
            let Ok(model) = loader.load_model(&chunk) else {
                continue;
            };
            let Some(skeleton) = model.skeleton.as_ref() else {
                continue;
            };
            let Some(animation_chunk) = model
                .animations
                .iter()
                .find(|chunk| loader.locate(chunk).is_some())
            else {
                continue;
            };
            let Ok(animation) = loader.load_animation(animation_chunk) else {
                continue;
            };
            let indices = bind(&animation, skeleton);
            if indices.iter().all(|index| *index < 0) {
                continue;
            }
            for time_us in [0, animation.duration_us / 2] {
                let worlds = pose_skeleton(skeleton, &animation, &indices, time_us);
                assert!(
                    worlds
                        .iter()
                        .all(|matrix| matrix.m.iter().flatten().all(|v| v.is_finite())),
                    "{chunk} posed a non-finite matrix"
                );
                for slot in &model.meshes {
                    let Some(mesh) = slot.mesh.as_ref() else {
                        continue;
                    };
                    let rest: Vec<_> = mesh.vertices.iter().map(|v| v.position).collect();
                    let skinned = skin_vertices(mesh, skeleton, &worlds);
                    assert_eq!(skinned.len(), rest.len());
                    assert!(
                        skinned
                            .iter()
                            .all(|v| v.x.is_finite() && v.y.is_finite() && v.z.is_finite()),
                        "{chunk} skinned a non-finite vertex"
                    );
                    posed += 1;
                    if rest.iter().zip(&skinned).any(|(a, b)| {
                        (a.x - b.x).abs() > 1e-4
                            || (a.y - b.y).abs() > 1e-4
                            || (a.z - b.z).abs() > 1e-4
                    }) {
                        deformed += 1;
                    }
                }
            }
        }
        assert!(posed > 0, "no shipped character mesh was posed");
        assert!(deformed > 0, "no shipped vertex moved under the pose");
    }

    #[test]
    fn influence_curve_interpolates_and_clamps() {
        let keys = [
            InfluenceKey {
                time: 0.0,
                value: 0.0,
            },
            InfluenceKey {
                time: 1.0,
                value: 1.0,
            },
            InfluenceKey {
                time: 2.0,
                value: 0.25,
            },
        ];
        assert!((sample_influence(&keys, -1.0) - 0.0).abs() < 1e-6);
        assert!((sample_influence(&keys, 0.5) - 0.5).abs() < 1e-6);
        assert!((sample_influence(&keys, 1.5) - 0.625).abs() < 1e-6);
        assert!((sample_influence(&keys, 9.0) - 0.25).abs() < 1e-6);
    }
}
