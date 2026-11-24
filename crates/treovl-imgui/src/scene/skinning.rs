//! Pure skinning evaluation and skeleton line building for the viewport.
//! Kept separate from GPU/resource management in `scene.rs`.
use treovl_core::engine::assets::animation::{
    AnimationClip, ObjectBone, kinematics::compute_skinning_matrices,
};
use treovl_core::engine::math::GridVertex;

pub(crate) struct SkinFrame {
    pub(crate) matrices: Vec<glam::Mat4>,
    pub(crate) lines: Vec<GridVertex>,
    /// Bone names with animated world positions (for the Names overlay).
    pub(crate) bone_world: Vec<(String, [f32; 3])>,
}

/// Evaluate one animation frame and build the optional bone overlay.
///
/// Skin matrices are always indexed in the **mesh palette** space, while the
/// animated rig may be a different master skeleton. Bone positions are already
/// Y-up (skeleton chunks are not converted like Z-up mesh vertices).
#[allow(clippy::too_many_arguments)]
pub(crate) fn evaluate(
    mesh_palette: &[ObjectBone],
    rig_bones: &[ObjectBone],
    clip: Option<&AnimationClip>,
    // (clip, blend weight, sample time) of the second channel.
    extra_clip: Option<(&AnimationClip, f32, f32)>,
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
    // Always evaluate the hierarchy, even with no clip: `bone_positions` are
    // accumulated world positions, while `bone.matrix[12..15]` are LOCAL and
    // would draw the whole skeleton as a pile at the origin.
    let empty_clip = AnimationClip {
        name: "bind".into(),
        target_rig: String::new(),
        frame_rate: 30.0,
        duration_seconds: 0.0,
        bone_tracks: Vec::new(),
        offsets_to_rest_pose: false,
    };
    let mut output = if !mesh_bones.is_empty() && !anim_bones.is_empty() {
        compute_skinning_matrices(
            mesh_bones,
            anim_bones,
            clip.unwrap_or(&empty_clip),
            time,
            root_motion,
        )
    } else {
        treovl_core::engine::assets::animation::SkinningOutput::default()
    };

    // Together: blend the second clip's skin matrices into the first one.
    if let Some((extra, weight, extra_time)) = extra_clip
        && !mesh_bones.is_empty()
        && !anim_bones.is_empty()
    {
        let w = weight.clamp(0.0, 1.0);
        let other =
            compute_skinning_matrices(mesh_bones, anim_bones, extra, extra_time, root_motion);
        for (dst, src) in output.matrices.iter_mut().zip(other.matrices.iter()) {
            let a = dst.to_cols_array();
            let b = src.to_cols_array();
            let blended: [f32; 16] = std::array::from_fn(|i| a[i] * (1.0 - w) + b[i] * w);
            *dst = glam::Mat4::from_cols_array(&blended);
        }
        for (dst, src) in output
            .bone_positions
            .iter_mut()
            .zip(other.bone_positions.iter())
        {
            *dst = *dst * (1.0 - w) + *src * w;
        }
    }

    // One skeleton only. Bones animated by the face channel are highlighted in
    // the same line set instead of drawing a second, offset skeleton on top.
    let face_bones: Vec<&str> = extra_clip
        .map(|(clip, _, _)| clip.bone_tracks.iter().map(|t| t.bone_name.as_str()).collect())
        .unwrap_or_default();

    let mut lines = Vec::new();
    // Draw the MESH palette, not the (larger) animation rig: bone_positions
    // are returned in mesh space, and drawing extra rig bones produced ghost
    // limbs that looked like a second skeleton.
    if show_skeleton && !mesh_bones.is_empty() {
        const D: f32 = 0.025;
        for (i, bone) in mesh_bones.iter().enumerate() {
            if i >= mesh_bones.len() {
                break;
            }
            let child = output
                .bone_positions
                .get(i)
                .map(|v| [v.x, v.y, v.z])
                .unwrap_or([bone.matrix[12], bone.matrix[13], bone.matrix[14]]);
            let parent_idx = bone.parent_index;
            if parent_idx >= 0 && (parent_idx as usize) < mesh_bones.len() {
                let parent = output
                    .bone_positions
                    .get(parent_idx as usize)
                    .map(|v| [v.x, v.y, v.z])
                    .unwrap_or([
                        mesh_bones[parent_idx as usize].matrix[12],
                        mesh_bones[parent_idx as usize].matrix[13],
                        mesh_bones[parent_idx as usize].matrix[14],
                    ]);
                let face_bone = face_bones.contains(&bone.name.as_str());
                lines.push(GridVertex {
                    position: parent,
                    color: if face_bone {
                        [1.0, 0.85, 0.3, 0.95]
                    } else {
                        [1.0, 0.0, 1.0, 0.9]
                    },
                });
                lines.push(GridVertex {
                    position: child,
                    color: if face_bone {
                        [0.3, 1.0, 0.8, 0.95]
                    } else {
                        [0.0, 1.0, 1.0, 0.9]
                    },
                });
            }
            for axis in 0..3 {
                let mut a = child;
                let mut c = child;
                a[axis] -= D;
                c[axis] += D;
                lines.push(GridVertex {
                    position: a,
                    color: [1.0, 0.8, 0.2, 1.0],
                });
                lines.push(GridVertex {
                    position: c,
                    color: [1.0, 0.8, 0.2, 1.0],
                });
            }
        }
    }

    let bone_world = mesh_bones
        .iter()
        .enumerate()
        .map(|(i, b)| {
            let p = output
                .bone_positions
                .get(i)
                .map(|v| [v.x, v.y, v.z])
                .unwrap_or([b.matrix[12], b.matrix[13], b.matrix[14]]);
            (b.name.clone(), p)
        })
        .collect();

    SkinFrame {
        // Without an animation clip the mesh stays in its authored bind pose.
        matrices: if clip.is_some() {
            output.matrices
        } else {
            Vec::new()
        },
        lines,
        bone_world,
    }
}
