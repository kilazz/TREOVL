use glam::{Mat4, Quat, Vec3};

use super::bone::ObjectBone;
use super::clip::AnimationClip;
use super::kinematics::compute_skinning_matrices;
use super::rig::{BindPoseSource, build_bind_pose, map_rigs_by_name};
use crate::engine::math::{MAX_SKIN_BONES, Vector3, Vector4};

/// Everything the skeleton audit needs to know about a mesh and its rig.
pub struct SkeletonDiagnostics<'a> {
    /// The bone set the mesh's joint indices address.
    pub mesh_bones: &'a [ObjectBone],
    /// The rig that gets animated. May be a different rig than `mesh_bones`.
    pub anim_bones: &'a [ObjectBone],
    /// The clip being evaluated, if any.
    pub clip: Option<&'a AnimationClip>,
    /// Mesh vertex positions in bind space.
    pub mesh_positions: &'a [Vector3],
    /// Mesh joint indices.
    pub joints: &'a [[u16; 4]],
    /// Mesh skin weights.
    pub weights: &'a [Vector4],
    /// Vertex stride of the mesh.
    pub mesh_stride: usize,
    /// Human readable list of the mesh vertex attributes.
    pub mesh_attributes: &'a [String],
    /// Whether the mesh was detected as skinned.
    pub mesh_is_skinned: bool,
}

fn format_vec3(v: Vec3) -> String {
    format!("[{:.3}, {:.3}, {:.3}]", v.x, v.y, v.z)
}

pub fn run_deep_skeleton_diagnostics(diag: &SkeletonDiagnostics<'_>) -> Vec<String> {
    let mut log_lines = Vec::new();
    let bones = diag.mesh_bones;
    let num_bones = bones.len();

    log_lines.push(
        "================================================================================".into(),
    );
    log_lines.push("TREOVL MAXIMUM SKELETON & SKINNING DIAGNOSTICS AUDIT".into());
    log_lines.push(
        "================================================================================".into(),
    );

    // --- Mesh -----------------------------------------------------------------
    let mut mesh_center = Vec3::ZERO;
    if !diag.mesh_positions.is_empty() {
        for p in diag.mesh_positions {
            mesh_center += Vec3::from(p);
        }
        mesh_center /= diag.mesh_positions.len() as f32;
    }

    let mut max_joint = 0u16;
    for j in diag.joints {
        max_joint = max_joint.max(j[0]).max(j[1]).max(j[2]).max(j[3]);
    }

    let weights_present = !diag.weights.is_empty();
    let joints_present = !diag.joints.is_empty();
    let skin_data_usable = weights_present && joints_present;

    log_lines.push(format!(
        ">> Mesh Vertices: {} | Mesh Centroid: {}",
        diag.mesh_positions.len(),
        format_vec3(mesh_center)
    ));
    log_lines.push(format!(
        ">> Vertex Stride: {} | Detected Skinned: {} | Attributes: [{}]",
        diag.mesh_stride,
        diag.mesh_is_skinned,
        diag.mesh_attributes.join(", ")
    ));
    log_lines.push(format!(
        ">> Joint Data: {} | Weight Data: {} | Max Joint Index: {}",
        if joints_present { "present" } else { "MISSING" },
        if weights_present {
            "present"
        } else {
            "MISSING"
        },
        max_joint
    ));

    if !skin_data_usable {
        log_lines.push(
            ">> [!] WARNING: mesh has no usable skin data. The renderer MUST keep the mesh\n\
             >>     in its bind pose instead of binding it to a single bone."
                .into(),
        );
    }
    if max_joint as usize >= MAX_SKIN_BONES {
        log_lines.push(format!(
            ">> [!] WARNING: max joint index {} exceeds the palette size ({}). \
             The affected vertices are clamped and will follow the wrong bone.",
            max_joint, MAX_SKIN_BONES
        ));
    }

    // --- Rigs -----------------------------------------------------------------
    let mapping = map_rigs_by_name(diag.anim_bones, bones);
    log_lines.push(format!(
        ">> Mesh Bone Space: {} bones | Animated Rig: {} bones | Matched by Name: {}",
        num_bones,
        diag.anim_bones.len(),
        mapping.matched
    ));
    if !mapping.is_complete() && !bones.is_empty() {
        log_lines.push(
            ">> [!] WARNING: the animated rig does not cover every mesh bone. \
             Unmatched bones stay in their bind pose."
                .into(),
        );
    }

    if let Some(c) = diag.clip {
        log_lines.push(format!(
            ">> Active Clip: '{}' | Duration: {:.3}s @ {:.1} FPS | Tracks: {}/{}",
            c.name,
            c.duration_seconds,
            c.frame_rate,
            c.bone_tracks.len(),
            num_bones
        ));
    } else {
        log_lines.push(">> Active Pose: [REST POSE / BIND POSE]".into());
    }

    // --- Bind pose ------------------------------------------------------------
    let bind_pose = build_bind_pose(bones);
    log_lines.push(format!(
        ">> Bind Pose Source: {} bone(s) from the stored matrix, {} bone(s) rebuilt from \
         quaternion + translation | Matrix Layout: {} | Max Scale Deviation: {:.4}",
        bind_pose.matrix_agreements,
        bind_pose.matrix_rejections,
        if bind_pose.row_major {
            "row-major"
        } else {
            "column-major"
        },
        bind_pose.max_scale_deviation
    ));
    if bind_pose.matrix_rejections > 0 && bind_pose.matrix_agreements == 0 {
        log_lines.push(
            ">> [!] WARNING: no stored bone matrix agrees with its quaternion. The bind \
             pose is rebuilt from the quaternion, which discards any scale the engine used."
                .into(),
        );
    }

    let skeleton_root_pos = bind_pose
        .global
        .first()
        .map(|m| m.transform_point3(Vec3::ZERO))
        .unwrap_or(Vec3::ZERO);
    let spatial_offset = skeleton_root_pos - mesh_center;
    log_lines.push(format!(
        ">> Skeleton Root Pos: {} | Offset (Skeleton - Mesh): {}",
        format_vec3(skeleton_root_pos),
        format_vec3(spatial_offset)
    ));

    log_lines.push("\n--- [1] COMPLETE BONE HIERARCHY & REST POSE TRANSFORM AUDIT ---".into());
    log_lines.push(format!(
        "{:<4} | {:<18} | {:<7} | {:<7} | {:<22} | {:<24} | {:<16} | {:<10} | {:<9}",
        "Idx",
        "Bone Name",
        "Parent",
        "Bone ID",
        "Rest Translation",
        "Rest Quaternion (XYZW)",
        "Matrix Trans (File)",
        "Source",
        "Scale"
    ));
    log_lines.push("-".repeat(140));

    for (i, b) in bones.iter().enumerate() {
        let parent_str = if b.parent_index < 0 {
            "ROOT".to_string()
        } else {
            format!("{:02}", b.parent_index)
        };

        let quat_str = format!(
            "[{:.3}, {:.3}, {:.3}, {:.3}]",
            b.rotation.x, b.rotation.y, b.rotation.z, b.rotation.w
        );
        let raw_mat_trans = format!(
            "[{:.2}, {:.2}, {:.2}]",
            b.matrix[12], b.matrix[13], b.matrix[14]
        );
        let source = match bind_pose
            .source
            .get(i)
            .copied()
            .unwrap_or(BindPoseSource::QuaternionTranslation)
        {
            BindPoseSource::FileMatrix => "file-matrix",
            BindPoseSource::QuaternionTranslation => "quat+trans",
        };
        let scale = bind_pose.scale.get(i).copied().unwrap_or(Vec3::ONE);

        log_lines.push(format!(
            "{:02}   | {:<18} | {:<7} | {:<7} | {:<22} | {:<24} | {:<16} | {:<10} | [{:.3}, {:.3}, {:.3}]",
            i,
            b.name,
            parent_str,
            b.bone_id,
            format!("[{:.3}, {:.3}, {:.3}]", b.translation.x, b.translation.y, b.translation.z),
            quat_str,
            raw_mat_trans,
            source,
            scale.x,
            scale.y,
            scale.z
        ));
    }

    // --- Animation tracks -----------------------------------------------------
    if let Some(c) = diag.clip {
        log_lines
            .push("\n--- [2] ANIMATION TRACKS DELTA AT T=0 (Rest Pose vs Keyframe 0) ---".into());
        log_lines.push(format!(
            "{:<4} | {:<18} | {:<10} | {:<22} | {:<11} | {:<24} | {:<14}",
            "Idx",
            "Bone Name",
            "Keys (T/R)",
            "Anim Trans (Key 0)",
            "Trans Delta",
            "Anim Quat (Key 0)",
            "Angle Delta"
        ));
        log_lines.push("-".repeat(116));

        for (i, b) in bones.iter().enumerate() {
            let track_opt = c.bone_tracks.iter().find(|t| t.bone_name == b.name);
            if let Some(track) = track_opt {
                let key_counts = format!("{}/{}", track.translations.len(), track.rotations.len());

                let (anim_trans_str, trans_delta_str) = if let Some(t0) = track.translations.first()
                {
                    let d = Vec3::new(
                        t0.position.x - b.translation.x,
                        t0.position.y - b.translation.y,
                        t0.position.z - b.translation.z,
                    )
                    .length();
                    (
                        format!(
                            "[{:.3}, {:.3}, {:.3}]",
                            t0.position.x, t0.position.y, t0.position.z
                        ),
                        format!("{:.4}m", d),
                    )
                } else {
                    ("N/A (Uses Rest)".into(), "0.0000m".into())
                };

                let (anim_quat_str, angle_delta_str) = if let Some(r0) = track.rotations.first() {
                    let q_rest =
                        Quat::from_xyzw(b.rotation.x, b.rotation.y, b.rotation.z, b.rotation.w)
                            .normalize();
                    let q_anim = Quat::from_xyzw(
                        r0.rotation_quat.x,
                        r0.rotation_quat.y,
                        r0.rotation_quat.z,
                        r0.rotation_quat.w,
                    )
                    .normalize();
                    let dot = q_rest.dot(q_anim).abs().clamp(-1.0, 1.0);
                    let angle_deg = 2.0 * dot.acos().to_degrees();

                    (
                        format!(
                            "[{:.3}, {:.3}, {:.3}, {:.3}]",
                            r0.rotation_quat.x,
                            r0.rotation_quat.y,
                            r0.rotation_quat.z,
                            r0.rotation_quat.w
                        ),
                        format!("{:.1} deg", angle_deg),
                    )
                } else {
                    ("N/A (Uses Rest)".into(), "0.0 deg".into())
                };

                log_lines.push(format!(
                    "{:02}   | {:<18} | {:<10} | {:<22} | {:<11} | {:<24} | {:<14}",
                    i,
                    b.name,
                    key_counts,
                    anim_trans_str,
                    trans_delta_str,
                    anim_quat_str,
                    angle_delta_str
                ));
            } else {
                log_lines.push(format!(
                    "{:02}   | {:<18} | {:<10} | {:<22} | {:<11} | {:<24} | {:<14}",
                    i, b.name, "[NO TRACK]", "---", "0.0000m", "---", "0.0 deg"
                ));
            }
        }
    }

    // --- Displacement ---------------------------------------------------------
    if let Some(c) = diag.clip {
        let skinning = compute_skinning_matrices(bones, diag.anim_bones, c, 0.0, false);
        let diag_matrices = &skinning.matrices;

        let mut displaced_verts = Vec::new();

        for (v_i, &p_rest) in diag.mesh_positions.iter().enumerate() {
            let j = diag.joints.get(v_i).copied().unwrap_or([0; 4]);
            let w = diag.weights.get(v_i).copied().unwrap_or(Vector4::default());
            let w_sum = w.x + w.y + w.z + w.w;

            if w_sum > 0.001 {
                let m0 = diag_matrices
                    .get((j[0] as usize).min(MAX_SKIN_BONES - 1))
                    .copied()
                    .unwrap_or(Mat4::IDENTITY);
                let m1 = diag_matrices
                    .get((j[1] as usize).min(MAX_SKIN_BONES - 1))
                    .copied()
                    .unwrap_or(Mat4::IDENTITY);
                let m2 = diag_matrices
                    .get((j[2] as usize).min(MAX_SKIN_BONES - 1))
                    .copied()
                    .unwrap_or(Mat4::IDENTITY);
                let m3 = diag_matrices
                    .get((j[3] as usize).min(MAX_SKIN_BONES - 1))
                    .copied()
                    .unwrap_or(Mat4::IDENTITY);

                let blended = m0 * w.x + m1 * w.y + m2 * w.z + m3 * w.w;
                let p_anim = blended.transform_point3(p_rest.into());
                let dist = (p_anim - Vec3::from(p_rest)).length();

                displaced_verts.push((v_i, p_rest, p_anim, dist, j, w));
            }
        }

        displaced_verts.sort_by(|a, b| b.3.partial_cmp(&a.3).unwrap_or(std::cmp::Ordering::Equal));

        log_lines.push("\n--- [3] TOP 10 DISPLACED VERTICES (Rest Pose -> Frame 0) ---".into());
        log_lines.push(format!(
            "{:<5} | {:<7} | {:<22} | {:<22} | {:<9} | {:<16} | {:<18}",
            "Rank",
            "Vert #",
            "Rest Pos [X, Y, Z]",
            "Anim Pos [X, Y, Z]",
            "Disp (m)",
            "Joints [0..3]",
            "Primary Bone"
        ));
        log_lines.push("-".repeat(110));

        for (rank, (v_i, p_rest, p_anim, dist, j, w)) in displaced_verts.iter().take(10).enumerate()
        {
            let p_rest_str = format!("[{:.2}, {:.2}, {:.2}]", p_rest.x, p_rest.y, p_rest.z);
            let p_anim_str = format!("[{:.2}, {:.2}, {:.2}]", p_anim.x, p_anim.y, p_anim.z);
            let joints_str = format!("[{}, {}, {}, {}]", j[0], j[1], j[2], j[3]);
            let bone_name = bones
                .get(j[0] as usize)
                .map(|b| b.name.as_str())
                .unwrap_or("Unknown");

            log_lines.push(format!(
                "#{:<4} | {:<7} | {:<22} | {:<22} | {:<9.3} | {:<16} | #{} '{}' (w={:.2})",
                rank + 1,
                v_i,
                p_rest_str,
                p_anim_str,
                dist,
                joints_str,
                j[0],
                bone_name,
                w.x
            ));
        }
    }

    log_lines.push(
        "================================================================================\n".into(),
    );
    log_lines
}
