//! Pure skinning evaluation and skeleton line building for the viewport.
//! Kept separate from GPU/resource management in `scene.rs`.
//!
//! The NLA evaluator samples every enabled track at the master time, blends
//! their matrices in track order (Replace = weighted lerp, Add = weighted
//! delta on top), and returns one pose. Both the mesh and the skeleton use
//! that same pose, so they can never disagree.
use crate::state::{InfluenceKey, NlaBlend, NlaTrack};
use glam::{Mat4, Vec3};
use treovl_core::engine::assets::animation::{ObjectBone, kinematics::compute_skinning_matrices};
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
    pub(crate) positions: Vec<Vec3>,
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

/// Approximate bind-pose world positions by accumulating local translations
/// along the parent chain. ImGui-facing code only needs this for overlays.
fn bind_world_positions(bones: &[ObjectBone]) -> Vec<Vec3> {
    bones
        .iter()
        .map(|bone| {
            let mut pos = Vec3::new(bone.matrix[12], bone.matrix[13], bone.matrix[14]);
            let mut parent = bone.parent_index;
            let mut guard = 0;
            while parent >= 0 && (parent as usize) < bones.len() && guard < bones.len() {
                let p = &bones[parent as usize];
                pos += Vec3::new(p.matrix[12], p.matrix[13], p.matrix[14]);
                parent = p.parent_index;
                guard += 1;
            }
            pos
        })
        .collect()
}

/// Sample and blend all active NLA tracks at `time` (master seconds).
pub(crate) fn sample_tracks(
    mesh_bones: &[ObjectBone],
    anim_bones: &[ObjectBone],
    tracks: &[NlaTrack],
    time: f32,
    root_motion: bool,
) -> SampledPose {
    let mut matrices: Vec<Mat4> = Vec::new();
    let mut bind_positions = bind_world_positions(mesh_bones);
    let mut positions = bind_positions.clone();
    let any_solo = tracks.iter().any(|t| t.solo);

    for track in tracks
        .iter()
        .filter(|t| !t.muted && (!any_solo || t.solo))
    {
        let Some(clip) = track.clip.as_ref() else {
            continue;
        };
        let local = time - track.offset;
        if local < 0.0 {
            continue;
        }
        let scale = track.time_scale.max(0.01);
        let sample = local * scale;
        let clip_duration = clip.duration_seconds.max(1e-4);
        if sample > clip_duration {
            continue;
        }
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

        let out = compute_skinning_matrices(mesh_bones, anim_bones, clip, sample, root_motion);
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

        for (dst, src) in matrices.iter_mut().zip(out.matrices.iter()) {
            match track.blend {
                NlaBlend::Replace => *dst = *dst * (1.0 - weight) + *src * weight,
                NlaBlend::Add => *dst += (*src - Mat4::IDENTITY) * weight,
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

    SampledPose { matrices, positions }
}

/// Build the NLA-blended pose, skeleton lines and name labels.
pub(crate) fn evaluate(
    mesh_palette: &[ObjectBone],
    rig_bones: &[ObjectBone],
    tracks: &[NlaTrack],
    time: f32,
    root_motion: bool,
    show_skeleton: bool,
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

    // Highlight bones driven by a face track inside the SAME skeleton.
    let face_bones: Vec<&str> = tracks
        .iter()
        .filter(|t| t.name.to_ascii_lowercase().contains("face"))
        .filter(|t| !t.muted)
        .flat_map(|t| t.clip.iter())
        .flat_map(|c| c.bone_tracks.iter().map(|b| b.bone_name.as_str()))
        .collect();

    let mut lines = Vec::new();
    if show_skeleton && !mesh_bones.is_empty() {
        const D: f32 = 0.025;
        for (i, bone) in mesh_bones.iter().enumerate() {
            let child = pose
                .positions
                .get(i)
                .copied()
                .unwrap_or(Vec3::new(bone.matrix[12], bone.matrix[13], bone.matrix[14]));
            let parent_idx = bone.parent_index;
            if parent_idx >= 0 && (parent_idx as usize) < mesh_bones.len() {
                let parent_bone = &mesh_bones[parent_idx as usize];
                let parent = pose
                    .positions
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
                lines.push(GridVertex {
                    position: a,
                    color,
                });
                lines.push(GridVertex {
                    position: c,
                    color,
                });
            }
        }
    }

    let bone_world = mesh_bones
        .iter()
        .enumerate()
        .map(|(i, b)| {
            let p = pose
                .positions
                .get(i)
                .copied()
                .unwrap_or(Vec3::new(b.matrix[12], b.matrix[13], b.matrix[14]));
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

    #[test]
    fn influence_curve_interpolates_and_clamps() {
        let keys = [
            InfluenceKey { time: 0.0, value: 0.0 },
            InfluenceKey { time: 1.0, value: 1.0 },
            InfluenceKey { time: 2.0, value: 0.25 },
        ];
        assert!((sample_influence(&keys, -1.0) - 0.0).abs() < 1e-6);
        assert!((sample_influence(&keys, 0.5) - 0.5).abs() < 1e-6);
        assert!((sample_influence(&keys, 1.5) - 0.625).abs() < 1e-6);
        assert!((sample_influence(&keys, 9.0) - 0.25).abs() < 1e-6);
    }
}
