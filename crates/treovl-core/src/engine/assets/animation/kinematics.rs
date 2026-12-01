use std::collections::HashMap;

use glam::{Mat4, Quat, Vec3};

use super::bone::ObjectBone;
use super::clip::{AnimationClip, BoneTrack, KeyframeRotation, KeyframeTranslation};
use super::rig::{
    BindPose, bone_quaternion, bone_translation, build_bind_pose, build_hierarchy_globals,
    map_rigs_by_name, normalize_bone_name,
};

/// Index of the animation tracks of a clip, resolved by bone name.
///
/// A linear scan over all tracks for every bone (and every frame) used to be the
/// bottleneck here and, worse, an exact string match meant that a single renamed or
/// padded bone silently stayed in its rest pose.
struct TrackIndex<'a> {
    exact: HashMap<&'a str, &'a BoneTrack>,
    normalized: HashMap<String, &'a BoneTrack>,
}

impl<'a> TrackIndex<'a> {
    fn build(clip: &'a AnimationClip) -> Self {
        let mut exact = HashMap::with_capacity(clip.bone_tracks.len());
        let mut normalized = HashMap::with_capacity(clip.bone_tracks.len());

        for track in &clip.bone_tracks {
            exact.entry(track.bone_name.as_str()).or_insert(track);
            normalized
                .entry(normalize_bone_name(&track.bone_name))
                .or_insert(track);
        }

        Self { exact, normalized }
    }

    fn find(&self, bone_name: &str) -> Option<&'a BoneTrack> {
        self.exact.get(bone_name).copied().or_else(|| {
            self.normalized
                .get(&normalize_bone_name(bone_name))
                .copied()
        })
    }
}

/// The result of a skinning evaluation.
#[derive(Debug, Clone, Default)]
pub struct SkinningOutput {
    /// Skinning matrices, indexed by the **mesh** bone index space.
    ///
    /// The mesh's joint indices address this array directly, so the order of these
    /// matrices must always follow the bone order the mesh was authored against.
    pub matrices: Vec<Mat4>,
    /// Animated joint positions, in the **animated rig** bone order.
    pub bone_positions: Vec<Vec3>,
    /// For every mesh bone, the index of the matching animated rig bone
    /// (`usize::MAX` when the bone could not be matched).
    pub bone_mapping: Vec<usize>,
    /// `true` when every mesh bone found a match in the animated rig.
    pub rig_fully_matched: bool,
    /// The bind pose the matrices were built from.
    pub bind_pose: BindPose,
}

/// Computes the skinning matrices for a mesh at a point in time.
///
/// `mesh_bones` defines the **index space** of the mesh: the joint indices stored in
/// the vertex buffer address this array directly, so it must be the bone set the mesh
/// was authored against. `anim_bones` is the rig that is actually animated; it may be a
/// different rig (for example a master skeleton picked by the user), in which case the
/// two are matched up by bone name.
pub fn compute_skinning_matrices(
    mesh_bones: &[ObjectBone],
    anim_bones: &[ObjectBone],
    clip: &AnimationClip,
    time_seconds: f32,
    root_motion: bool,
) -> SkinningOutput {
    if mesh_bones.is_empty() || anim_bones.is_empty() {
        return SkinningOutput::default();
    }

    let bind_pose = build_bind_pose(mesh_bones);
    let same_rig = mesh_bones.len() == anim_bones.len()
        && mesh_bones
            .iter()
            .zip(anim_bones.iter())
            .all(|(a, b)| std::ptr::eq(a, b));
    let anim_bind_pose = if same_rig {
        bind_pose.clone()
    } else {
        build_bind_pose(anim_bones)
    };

    let tracks = TrackIndex::build(clip);

    // 1. Animated local transforms, evaluated in the animated rig's space.
    let mut anim_locals = Vec::with_capacity(anim_bones.len());
    for (index, bone) in anim_bones.iter().enumerate() {
        let track = tracks.find(&bone.name);

        // Translations only drive the root bone, which keeps the length of the child
        // limb joints stable. The clips that carry offsets to the rest pose instead
        // move every bone they have a track for.
        let is_root = bone.parent_index < 0
            || bone.name.eq_ignore_ascii_case("root")
            || bone.name.eq_ignore_ascii_case("bip01");

        let rest_q = bone_quaternion(bone);
        let rest_translation = bone_translation(bone);

        let (rotation, translation) = match track {
            Some(track) => {
                let mut q = if track.rotations.is_empty() {
                    rest_q
                } else {
                    let q = sample_rotation(&track.rotations, time_seconds);
                    if rest_q.dot(q) < 0.0 { -q } else { q }
                };
                let offset = if track.translations.is_empty() {
                    Vec3::ZERO
                } else {
                    sample_translation(&track.translations, time_seconds)
                };

                if track.offset_to_rest || clip.offsets_to_rest_pose {
                    // The curve describes the bone relative to its rest pose, so it is
                    // applied on top of the rest transform of the rig.
                    q = rest_q * q;
                    (q, rest_translation + offset)
                } else {
                    let translation = if is_root { offset } else { rest_translation };
                    (q, translation)
                }
            }
            None => (rest_q, rest_translation),
        };

        // UI convention: Root Motion OFF = the clip drives the root, so the character
        // travels through the scene; Root Motion ON = the root is pinned to its rest
        // translation, so the animation plays in place. (This is the inverse of the
        // engine-side "root motion extraction" wording.)
        let (rotation, translation) = if root_motion && is_root {
            (rotation, rest_translation)
        } else {
            (rotation, translation)
        };

        let mut local = Mat4::from_rotation_translation(rotation, translation);

        // Carry over any scale the bind pose recovered from the stored matrix, so the
        // animated pose stays consistent with the inverse bind transform.
        let scale = anim_bind_pose
            .scale
            .get(index)
            .copied()
            .unwrap_or(Vec3::ONE);
        if (scale - Vec3::ONE).abs().max_element() > 1.0e-6 {
            local *= Mat4::from_scale(scale);
        }

        anim_locals.push(local);
    }

    // 2. Animated global transforms in the animated rig's model space.
    let anim_global = build_hierarchy_globals(anim_bones, &anim_locals);
    let bone_positions: Vec<Vec3> = anim_global
        .iter()
        .map(|m| m.transform_point3(Vec3::ZERO))
        .collect();

    // 3. Match the mesh bone space onto the animated rig by bone name.
    let mapping = map_rigs_by_name(anim_bones, mesh_bones);
    let bone_mapping = mapping.target_to_source.clone();
    let rig_fully_matched = mapping.is_complete();

    // 4. Skinning matrix = animated global transform * inverse bind transform.
    let mut matrices = vec![Mat4::IDENTITY; mesh_bones.len()];
    for (mesh_index, anim_index) in bone_mapping.iter().enumerate() {
        if *anim_index == usize::MAX {
            continue;
        }
        let animated = anim_global[*anim_index];
        matrices[mesh_index] = animated * bind_pose.inverse[mesh_index];
    }

    SkinningOutput {
        matrices,
        bone_positions,
        bone_mapping,
        rig_fully_matched,
        bind_pose,
    }
}

/// Convenience wrapper for the common case where the mesh and the animation share the
/// exact same bone set.
pub fn compute_skinning_matrices_for_rig(
    bones: &[ObjectBone],
    clip: &AnimationClip,
    time_seconds: f32,
) -> SkinningOutput {
    compute_skinning_matrices(bones, bones, clip, time_seconds, false)
}

pub fn sample_translation(keys: &[KeyframeTranslation], time: f32) -> Vec3 {
    if keys.is_empty() {
        return Vec3::ZERO;
    }
    if keys.len() == 1 || time <= keys[0].time_seconds {
        return Vec3::new(keys[0].position.x, keys[0].position.y, keys[0].position.z);
    }
    let last = &keys[keys.len() - 1];
    if time >= last.time_seconds {
        return Vec3::from(last.position);
    }

    for i in 0..keys.len() - 1 {
        let k0 = &keys[i];
        let k1 = &keys[i + 1];
        if time >= k0.time_seconds && time <= k1.time_seconds {
            let dt = k1.time_seconds - k0.time_seconds;
            let factor = if dt > 1e-5 {
                (time - k0.time_seconds) / dt
            } else {
                0.0
            };
            let p0 = Vec3::from(k0.position);
            let p1 = Vec3::from(k1.position);
            return p0.lerp(p1, factor);
        }
    }

    Vec3::from(keys[0].position)
}

pub fn sample_rotation(keys: &[KeyframeRotation], time: f32) -> Quat {
    if keys.is_empty() {
        return Quat::IDENTITY;
    }
    if keys.len() == 1 || time <= keys[0].time_seconds {
        let q = &keys[0].rotation_quat;
        return Quat::from_xyzw(q.x, q.y, q.z, q.w).normalize();
    }
    let last = &keys[keys.len() - 1];
    if time >= last.time_seconds {
        let q = &last.rotation_quat;
        return Quat::from_xyzw(q.x, q.y, q.z, q.w).normalize();
    }

    for i in 0..keys.len() - 1 {
        let k0 = &keys[i];
        let k1 = &keys[i + 1];
        if time >= k0.time_seconds && time <= k1.time_seconds {
            let dt = k1.time_seconds - k0.time_seconds;
            let factor = if dt > 1e-5 {
                (time - k0.time_seconds) / dt
            } else {
                0.0
            };
            let q0 = Quat::from_xyzw(
                k0.rotation_quat.x,
                k0.rotation_quat.y,
                k0.rotation_quat.z,
                k0.rotation_quat.w,
            )
            .normalize();
            let mut q1 = Quat::from_xyzw(
                k1.rotation_quat.x,
                k1.rotation_quat.y,
                k1.rotation_quat.z,
                k1.rotation_quat.w,
            )
            .normalize();

            if q0.dot(q1) < 0.0 {
                q1 = -q1;
            }

            return q0.slerp(q1, factor).normalize();
        }
    }

    let q = &keys[0].rotation_quat;
    Quat::from_xyzw(q.x, q.y, q.z, q.w).normalize()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::math::{Vector3, Vector4};

    fn bone(name: &str, parent: i32, translation: [f32; 3]) -> ObjectBone {
        ObjectBone {
            name: name.to_string(),
            matrix: [
                1.0,
                0.0,
                0.0,
                0.0, //
                0.0,
                1.0,
                0.0,
                0.0, //
                0.0,
                0.0,
                1.0,
                0.0, //
                translation[0],
                translation[1],
                translation[2],
                1.0,
            ],
            rotation: Vector4 {
                x: 0.0,
                y: 0.0,
                z: 0.0,
                w: 1.0,
            },
            translation: Vector3 {
                x: translation[0],
                y: translation[1],
                z: translation[2],
            },
            bone_id: 0,
            parent_index: parent,
            next_sibling_index: -1,
            first_child_index: -1,
            aux_id: 0,
        }
    }

    fn empty_clip() -> AnimationClip {
        AnimationClip {
            name: "test".into(),
            target_rig: String::new(),
            frame_rate: 30.0,
            duration_seconds: 1.0,
            bone_tracks: Vec::new(),
            offsets_to_rest_pose: false,
        }
    }

    #[test]
    fn rest_pose_produces_identity_matrices() {
        let bones = vec![
            bone("root", -1, [0.0, 0.0, 0.0]),
            bone("child", 0, [0.0, 1.0, 0.0]),
        ];

        let out = compute_skinning_matrices_for_rig(&bones, &empty_clip(), 0.0);

        assert_eq!(out.matrices.len(), 2);
        for m in &out.matrices {
            // Identity up to float precision.
            assert!((m.w_axis.truncate().length()) < 1.0e-5);
        }
        assert!(out.rig_fully_matched);
    }

    #[test]
    fn animated_root_moves_the_children() {
        let mut bones = vec![
            bone("root", -1, [0.0, 0.0, 0.0]),
            bone("child", 0, [0.0, 1.0, 0.0]),
        ];
        bones[0].bone_id = 0;
        bones[1].bone_id = 1;

        let mut clip = empty_clip();
        clip.bone_tracks.push(BoneTrack {
            bone_name: "root".into(),
            translations: vec![KeyframeTranslation {
                time_seconds: 0.0,
                position: Vector3 {
                    x: 5.0,
                    y: 0.0,
                    z: 0.0,
                },
            }],
            rotations: Vec::new(),
            offset_to_rest: false,
        });

        let out = compute_skinning_matrices_for_rig(&bones, &clip, 0.0);

        // The root moved by 5 units along X, so the child has to follow.
        let child_offset = out.matrices[1].col(3).truncate();
        assert!(
            (child_offset.x - 5.0).abs() < 1.0e-4,
            "got {child_offset:?}"
        );
    }

    #[test]
    fn renamed_bones_still_receive_their_track() {
        let bones = vec![bone("root", -1, [0.0, 0.0, 0.0])];

        let mut clip = empty_clip();
        clip.bone_tracks.push(BoneTrack {
            bone_name: "ROOT".into(),
            translations: vec![KeyframeTranslation {
                time_seconds: 0.0,
                position: Vector3 {
                    x: 3.0,
                    y: 0.0,
                    z: 0.0,
                },
            }],
            rotations: Vec::new(),
            offset_to_rest: false,
        });

        let out = compute_skinning_matrices_for_rig(&bones, &clip, 0.0);

        assert!((out.matrices[0].col(3).truncate().x - 3.0).abs() < 1.0e-4);
    }

    #[test]
    fn an_offset_moves_a_child_bone() {
        let mut bones = vec![
            bone("root", -1, [0.0, 0.0, 0.0]),
            bone("child", 0, [0.0, 1.0, 0.0]),
        ];
        bones[0].bone_id = 0;
        bones[1].bone_id = 1;

        let mut clip = empty_clip();
        clip.offsets_to_rest_pose = true;
        clip.bone_tracks.push(BoneTrack {
            bone_name: "child".into(),
            translations: vec![KeyframeTranslation {
                time_seconds: 0.0,
                position: Vector3 {
                    x: 0.5,
                    y: 0.0,
                    z: 0.0,
                },
            }],
            rotations: Vec::new(),
            offset_to_rest: false,
        });

        let out = compute_skinning_matrices_for_rig(&bones, &clip, 0.0);

        // The skinning matrix is the offset to the bind pose: the child sits one unit
        // above the root and moves half a unit to the right.
        let child = out.matrices[1].col(3).truncate();
        assert!((child.x - 0.5).abs() < 1.0e-4, "got {child:?}");
        assert!(child.y.abs() < 1.0e-4, "got {child:?}");
    }

    #[test]
    fn an_offset_rotation_is_applied_on_top_of_the_rest_pose() {
        let mut bones = vec![bone("root", -1, [0.0, 0.0, 0.0])];
        // The bone of the rig is turned by a quarter turn around the z axis.
        bones[0].rotation = Vector4 {
            x: 0.0,
            y: 0.0,
            z: 0.382_683_4,
            w: 0.923_879_5,
        };

        let mut clip = empty_clip();
        clip.offsets_to_rest_pose = true;
        clip.bone_tracks.push(BoneTrack {
            bone_name: "root".into(),
            translations: Vec::new(),
            rotations: vec![KeyframeRotation {
                time_seconds: 0.0,
                rotation_euler: crate::engine::math::BoneRotation::default(),
                // A quarter turn around the z axis.
                rotation_quat: Vector4 {
                    x: 0.0,
                    y: 0.0,
                    z: std::f32::consts::FRAC_1_SQRT_2,
                    w: std::f32::consts::FRAC_1_SQRT_2,
                },
            }],
            offset_to_rest: false,
        });

        let out = compute_skinning_matrices_for_rig(&bones, &clip, 0.0);

        // The skinning matrix is the offset to the bind pose, so it holds the quarter
        // turn of the curve and not the turn of the rig and the curve together.
        let rotation = glam::Quat::from_mat4(&out.matrices[0]);
        let angle = rotation.to_scaled_axis().length();
        assert!(
            (angle - std::f32::consts::FRAC_PI_2).abs() < 1.0e-3,
            "got {rotation:?}"
        );
    }

    #[test]
    fn a_different_rig_is_matched_by_name() {
        let mesh_bones = vec![bone("root", -1, [0.0, 0.0, 0.0])];
        // Same rig, but the bone list lives in a different allocation and carries a
        // different display name.
        let anim_bones = vec![bone("ROOT", -1, [0.0, 0.0, 0.0])];

        let mut clip = empty_clip();
        clip.bone_tracks.push(BoneTrack {
            bone_name: "ROOT".into(),
            translations: vec![KeyframeTranslation {
                time_seconds: 0.0,
                position: Vector3 {
                    x: 2.0,
                    y: 0.0,
                    z: 0.0,
                },
            }],
            rotations: Vec::new(),
            offset_to_rest: false,
        });

        let out = compute_skinning_matrices(&mesh_bones, &anim_bones, &clip, 0.0, false);

        assert!(out.rig_fully_matched);
        assert_eq!(out.bone_mapping[0], 0);
        assert!((out.matrices[0].col(3).truncate().x - 2.0).abs() < 1.0e-4);
    }

    #[test]
    fn root_motion_toggle_cancels_the_root_translation() {
        let bones = vec![bone("Root", -1, [1.0, 2.0, 3.0])];
        let mut clip = empty_clip();
        clip.bone_tracks.push(BoneTrack {
            bone_name: "Root".into(),
            translations: vec![KeyframeTranslation {
                time_seconds: 0.0,
                position: Vector3 {
                    x: 10.0,
                    y: 20.0,
                    z: 30.0,
                },
            }],
            rotations: Vec::new(),
            offset_to_rest: false,
        });

        let with = compute_skinning_matrices(&bones, &bones, &clip, 0.0, true);
        let without = compute_skinning_matrices(&bones, &bones, &clip, 0.0, false);

        // The skinning matrix is animated_global * inverse_bind, so its translation is
        // the displacement from the rest pose. OFF: the root travels by the curve's
        // offset (10,20,30) minus the rest (1,2,3). ON: it is pinned to rest, so the
        // displacement is zero and the animation plays in place.
        let on = with.matrices[0].col(3).truncate();
        let off = without.matrices[0].col(3).truncate();
        assert!(on.length() < 1.0e-4, "root motion ON gave {on:?}");
        assert!((off.x - 9.0).abs() < 1.0e-4, "root motion OFF gave {off:?}");
        assert!((off.y - 18.0).abs() < 1.0e-4);
        assert!((off.z - 27.0).abs() < 1.0e-4);
    }
}
