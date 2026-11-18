use std::collections::HashMap;

use glam::{Mat4, Quat, Vec3};

use super::bone::ObjectBone;

/// Maximum deviation (per matrix element) allowed between the rotation stored in a
/// bone's 4x4 matrix and the rotation reconstructed from its quaternion.
const ROTATION_MATCH_TOLERANCE: f32 = 1.0e-3;

/// How the bind-pose local transform of a single bone was reconstructed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BindPoseSource {
    /// The 4x4 matrix stored inside the asset was used as-is.
    FileMatrix,
    /// The stored matrix was unusable or disagreed with the quaternion, so the
    /// quaternion + translation pair was rebuilt into a matrix instead.
    QuaternionTranslation,
}

/// The rest pose (bind pose) of a rig.
#[derive(Debug, Clone, Default)]
pub struct BindPose {
    /// Local bind transform of every bone.
    pub local: Vec<Mat4>,
    /// Global (model space) bind transform of every bone.
    pub global: Vec<Mat4>,
    /// Inverse of [`BindPose::global`]; used to move animated vertices back into bind space.
    pub inverse: Vec<Mat4>,
    /// Local scale carried by every bone (unity when the file matrix carried none).
    pub scale: Vec<Vec3>,
    /// Which representation produced the local transform of every bone.
    pub source: Vec<BindPoseSource>,
    /// Number of bones whose stored matrix agreed with its quaternion.
    pub matrix_agreements: usize,
    /// Number of bones that fell back to the quaternion + translation pair.
    pub matrix_rejections: usize,
    /// Largest deviation of a bone scale from 1.0.
    pub max_scale_deviation: f32,
    /// `true` when the stored matrices are laid out row-major.
    pub row_major: bool,
}

/// Normalizes a bone name so that rigs exported by different tools still match
/// (case, spaces, underscores and dashes are ignored).
pub fn normalize_bone_name(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

/// Returns the quaternion of a bone.
pub fn bone_quaternion(bone: &ObjectBone) -> Quat {
    Quat::from(bone.rotation).normalize()
}

/// Returns the translation of a bone as a `glam` vector.
pub fn bone_translation(bone: &ObjectBone) -> Vec3 {
    bone.translation.into()
}

/// Rebuilds the local transform of a bone from its quaternion and translation.
pub fn bone_quat_matrix(bone: &ObjectBone) -> Mat4 {
    Mat4::from_rotation_translation(bone_quaternion(bone), bone_translation(bone))
}

/// Returns `true` when a raw 4x4 matrix looks like a usable affine transform.
fn matrix_is_sane(m: &[f32; 16]) -> bool {
    m.iter().all(|v| v.is_finite()) && (m[15] - 1.0).abs() < 1.0e-3
}

/// Extracts the rotation part of a matrix as column vectors normalized to unit length.
#[allow(clippy::needless_range_loop)]
fn rotation3(m: &Mat4) -> [[f32; 3]; 3] {
    let mut out = [[0.0f32; 3]; 3];
    for c in 0..3 {
        let col = m.col(c).truncate();
        let len = col.length();
        let unit = if len > 1.0e-8 { col / len } else { col };
        for r in 0..3 {
            out[r][c] = unit[r];
        }
    }
    out
}

/// Largest absolute difference between the rotation parts of two matrices.
fn max3x3_diff(a: &[[f32; 3]; 3], b: &[[f32; 3]; 3]) -> f32 {
    let mut max = 0.0f32;
    for r in 0..3 {
        for c in 0..3 {
            let d = (a[r][c] - b[r][c]).abs();
            if d > max {
                max = d;
            }
        }
    }
    max
}

/// Returns the per-axis scale encoded in the rotation part of a matrix.
pub fn matrix_scale(m: &Mat4) -> Vec3 {
    Vec3::new(
        m.col(0).truncate().length(),
        m.col(1).truncate().length(),
        m.col(2).truncate().length(),
    )
}

/// Composes global (model space) transforms out of local transforms and parent links.
///
/// Bones are resolved iteratively so that malformed hierarchies (cycles, out of range
/// parents) can never recurse forever. A bone whose parent is unreachable is treated
/// as a root, which mirrors how the engine degrades on broken data.
pub fn build_hierarchy_globals(bones: &[ObjectBone], locals: &[Mat4]) -> Vec<Mat4> {
    let n = bones.len();
    let mut globals = vec![Mat4::IDENTITY; n];
    let mut resolved = vec![false; n];
    let mut resolving = vec![false; n];

    for root in 0..n {
        if resolved[root] {
            continue;
        }

        // Walk up the parent chain until we hit an already resolved bone or a cycle.
        let mut path: Vec<usize> = Vec::new();
        let mut cursor = root;
        loop {
            if resolved[cursor] || resolving[cursor] {
                break;
            }
            resolving[cursor] = true;
            path.push(cursor);

            let parent = bones[cursor].parent_index;
            if parent >= 0 && (parent as usize) < n && parent as usize != cursor {
                cursor = parent as usize;
            } else {
                break;
            }
        }

        // Resolve the collected chain from the topmost ancestor downwards.
        for i in (0..path.len()).rev() {
            let index = path[i];
            let parent_global = if i + 1 < path.len() {
                Some(globals[path[i + 1]])
            } else {
                let parent = bones[index].parent_index;
                if parent >= 0 && (parent as usize) < n && resolved[parent as usize] {
                    Some(globals[parent as usize])
                } else {
                    None
                }
            };
            globals[index] = match parent_global {
                Some(pg) => pg * locals[index],
                None => locals[index],
            };
            resolved[index] = true;
        }

        for &index in &path {
            resolving[index] = false;
        }
    }

    globals
}

/// Builds the bind pose (rest pose) of a rig.
///
/// The engine stores every bone with a 4x4 local matrix *and* a quaternion/translation
/// pair. The current implementation only used the quaternion pair and silently dropped
/// the stored matrix, which loses scale and any discrepancy between the two
/// representations. This function prefers the stored matrix whenever it agrees with the
/// quaternion, and falls back to the quaternion otherwise.
pub fn build_bind_pose(bones: &[ObjectBone]) -> BindPose {
    let n = bones.len();
    let mut locals = vec![Mat4::IDENTITY; n];
    let mut scales = vec![Vec3::ONE; n];
    let mut sources = vec![BindPoseSource::QuaternionTranslation; n];

    // Decide once whether the assets store their matrices row-major or column-major.
    let mut column_major_error = 0.0f32;
    let mut row_major_error = 0.0f32;
    let mut votes = 0usize;
    for bone in bones {
        if !matrix_is_sane(&bone.matrix) {
            continue;
        }
        let reference = rotation3(&bone_quat_matrix(bone));
        column_major_error +=
            max3x3_diff(&rotation3(&Mat4::from_cols_array(&bone.matrix)), &reference);
        row_major_error +=
            max3x3_diff(&rotation3(&Mat4::from_rows_array(&bone.matrix)), &reference);
        votes += 1;
    }
    let row_major = votes > 0 && row_major_error < column_major_error;

    let mut matrix_agreements = 0usize;
    let mut matrix_rejections = 0usize;
    let mut max_scale_deviation = 0.0f32;

    for (i, bone) in bones.iter().enumerate() {
        let reference = rotation3(&bone_quat_matrix(bone));

        if matrix_is_sane(&bone.matrix) {
            let candidate = if row_major {
                Mat4::from_rows_array(&bone.matrix)
            } else {
                Mat4::from_cols_array(&bone.matrix)
            };

            let translation_error = (candidate.col(3).truncate() - bone_translation(bone)).length();
            let translation_tolerance = 1.0e-3 * (1.0 + bone_translation(bone).abs().max_element());
            let rotation_error = max3x3_diff(&rotation3(&candidate), &reference);

            if rotation_error <= ROTATION_MATCH_TOLERANCE
                && translation_error <= translation_tolerance
            {
                let scale = matrix_scale(&candidate);
                max_scale_deviation =
                    max_scale_deviation.max((scale - Vec3::ONE).abs().max_element());
                locals[i] = candidate;
                scales[i] = scale;
                sources[i] = BindPoseSource::FileMatrix;
                matrix_agreements += 1;
                continue;
            }

            matrix_rejections += 1;
        } else {
            matrix_rejections += 1;
        }

        locals[i] = bone_quat_matrix(bone);
    }

    let global = build_hierarchy_globals(bones, &locals);
    let inverse = global.iter().map(|m| m.inverse()).collect();

    BindPose {
        local: locals,
        global,
        inverse,
        scale: scales,
        source: sources,
        matrix_agreements,
        matrix_rejections,
        max_scale_deviation,
        row_major,
    }
}

/// A mapping between the bones of two rigs, resolved by bone name.
#[derive(Debug, Clone, Default)]
pub struct RigMapping {
    /// For every bone of the target rig, the index of the matching source bone.
    /// `usize::MAX` means "no match".
    pub target_to_source: Vec<usize>,
    /// Number of target bones that found a match.
    pub matched: usize,
}

impl RigMapping {
    /// Returns `true` when every target bone found a match.
    pub fn is_complete(&self) -> bool {
        self.matched == self.target_to_source.len()
    }
}

/// Matches the bones of `target` against the bones of `source` by name.
///
/// Exact matches win; otherwise a normalized (case/space insensitive) match is used.
pub fn map_rigs_by_name(source: &[ObjectBone], target: &[ObjectBone]) -> RigMapping {
    let mut exact: HashMap<&str, usize> = HashMap::with_capacity(source.len());
    let mut normalized: HashMap<String, usize> = HashMap::with_capacity(source.len());

    for (i, bone) in source.iter().enumerate() {
        exact.entry(bone.name.as_str()).or_insert(i);
        normalized
            .entry(normalize_bone_name(&bone.name))
            .or_insert(i);
    }

    let mut target_to_source = vec![usize::MAX; target.len()];
    let mut matched = 0usize;

    for (i, bone) in target.iter().enumerate() {
        let found = exact
            .get(bone.name.as_str())
            .copied()
            .or_else(|| normalized.get(&normalize_bone_name(&bone.name)).copied());

        if let Some(src) = found {
            target_to_source[i] = src;
            matched += 1;
        }
    }

    RigMapping {
        target_to_source,
        matched,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::math::Vector3;
    use crate::engine::math::Vector4;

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

    #[test]
    fn hierarchy_composes_parent_transforms() {
        let bones = vec![
            bone("root", -1, [0.0, 0.0, 0.0]),
            bone("child", 0, [1.0, 0.0, 0.0]),
        ];
        let locals: Vec<Mat4> = bones.iter().map(bone_quat_matrix).collect();
        let globals = build_hierarchy_globals(&bones, &locals);

        assert_eq!(globals[0].col(3).truncate(), Vec3::ZERO);
        assert_eq!(globals[1].col(3).truncate(), Vec3::new(1.0, 0.0, 0.0));
    }

    #[test]
    fn hierarchy_survives_parent_cycles() {
        let mut a = bone("a", 1, [0.0, 0.0, 0.0]);
        let mut b = bone("b", 0, [1.0, 0.0, 0.0]);
        a.bone_id = 0;
        b.bone_id = 1;
        let bones = vec![a, b];
        let locals: Vec<Mat4> = bones.iter().map(bone_quat_matrix).collect();
        let globals = build_hierarchy_globals(&bones, &locals);

        assert!(globals.iter().all(|m| m.is_finite()));
    }

    #[test]
    fn bind_pose_prefers_the_file_matrix() {
        let bones = vec![bone("root", -1, [0.0, 0.0, 0.0])];
        let pose = build_bind_pose(&bones);

        assert_eq!(pose.matrix_agreements, 1);
        assert_eq!(pose.matrix_rejections, 0);
        assert_eq!(pose.source[0], BindPoseSource::FileMatrix);
        assert!(pose.max_scale_deviation < 1.0e-6);
    }

    #[test]
    fn bind_pose_keeps_the_scale_of_the_file_matrix() {
        let mut bones = vec![bone("root", -1, [0.0, 0.0, 0.0])];
        // Uniform scale of 2 on all three axes.
        bones[0].matrix[0] = 2.0;
        bones[0].matrix[5] = 2.0;
        bones[0].matrix[10] = 2.0;

        let pose = build_bind_pose(&bones);

        assert_eq!(pose.matrix_agreements, 1);
        assert_eq!(pose.source[0], BindPoseSource::FileMatrix);
        assert!((pose.max_scale_deviation - 1.0).abs() < 1.0e-5);
        assert!((pose.scale[0].x - 2.0).abs() < 1.0e-5);
    }

    #[test]
    fn bind_pose_falls_back_when_the_matrix_disagrees() {
        let mut bones = vec![bone("root", -1, [0.0, 0.0, 0.0])];
        // Rotate the stored matrix by 90 degrees around Z; the quaternion stays at
        // identity, so the two representations disagree.
        bones[0].matrix = [
            0.0, 1.0, 0.0, 0.0, //
            -1.0, 0.0, 0.0, 0.0, //
            0.0, 0.0, 1.0, 0.0, //
            0.0, 0.0, 0.0, 1.0,
        ];

        let pose = build_bind_pose(&bones);

        assert_eq!(pose.matrix_agreements, 0);
        assert_eq!(pose.matrix_rejections, 1);
        assert_eq!(pose.source[0], BindPoseSource::QuaternionTranslation);
    }

    #[test]
    fn bind_pose_falls_back_when_the_matrix_translation_disagrees() {
        let mut bones = vec![bone("root", -1, [1.0, 2.0, 3.0])];
        // Keep the rotation but move the stored matrix somewhere else.
        bones[0].matrix[12] = 9.0;
        bones[0].matrix[13] = 9.0;
        bones[0].matrix[14] = 9.0;

        let pose = build_bind_pose(&bones);

        assert_eq!(pose.matrix_agreements, 0);
        assert_eq!(pose.source[0], BindPoseSource::QuaternionTranslation);
    }

    #[test]
    fn rig_mapping_matches_case_insensitively() {
        let source = vec![
            bone("Bip01", -1, [0.0, 0.0, 0.0]),
            bone("spine", 0, [0.0, 1.0, 0.0]),
        ];
        let target = vec![
            bone("BIP01", -1, [0.0, 0.0, 0.0]),
            bone("Spine", 0, [0.0, 1.0, 0.0]),
        ];

        let mapping = map_rigs_by_name(&source, &target);

        assert!(mapping.is_complete());
        assert_eq!(mapping.target_to_source[0], 0);
        assert_eq!(mapping.target_to_source[1], 1);
    }

    #[test]
    fn rig_mapping_reports_unmatched_bones() {
        let source = vec![bone("root", -1, [0.0, 0.0, 0.0])];
        let target = vec![
            bone("root", -1, [0.0, 0.0, 0.0]),
            bone("extra", 0, [0.0, 1.0, 0.0]),
        ];

        let mapping = map_rigs_by_name(&source, &target);

        assert!(!mapping.is_complete());
        assert_eq!(mapping.target_to_source[1], usize::MAX);
    }
}
