//! Discovery of the rigs (skeletons) that exist inside a project.

use std::fs;
use std::path::Path;

use glam::Vec3;

use crate::engine::assets::animation::rig::build_bind_pose;
use crate::engine::assets::animation::{
    ObjectBone, parse_facefx_master_bones, parse_object_bone_container,
};
use crate::engine::math::{Vector3, Vector4, dx9_to_world};

use super::normalize_asset_tag;
use super::types::AvailableRig;

/// Discovers all unique rigs across the project: embedded mesh bones, objects/*.json, and binary bone containers in chunks/.
pub fn discover_all_project_rigs(
    mesh_embedded_bones: &[ObjectBone],
    project_dir: Option<&Path>,
) -> Vec<AvailableRig> {
    let mut rigs = Vec::new();

    // 1. Embedded rig from the mesh itself (if present)
    if !mesh_embedded_bones.is_empty() {
        rigs.push(AvailableRig {
            name: format!("Embedded Mesh Rig ({} bones)", mesh_embedded_bones.len()),
            bone_count: mesh_embedded_bones.len(),
            bones: mesh_embedded_bones.to_vec(),
            source_file: "embedded".into(),
        });
    }

    let base_dir = match project_dir {
        Some(d) => d,
        None => return rigs,
    };

    let objects_dir = base_dir.join("assets").join("objects");
    let chunks_dir = base_dir.join("chunks");

    // 2. Discover rigs from assets/objects/*.json
    if objects_dir.exists()
        && let Ok(entries) = fs::read_dir(&objects_dir)
    {
        for e in entries.flatten() {
            let p = e.path();
            if p.extension().is_some_and(|ext| ext == "json")
                && let Ok(content) = fs::read_to_string(&p)
                && let Ok(v) = serde_json::from_str::<serde_json::Value>(&content)
                && let Some(bones_val) = v.get("bones")
                && let Ok(obj_bones) = serde_json::from_value::<
                    Vec<crate::engine::assets::object::FullObjectBoneJson>,
                >(bones_val.clone())
                && !obj_bones.is_empty()
            {
                let name = v["entity_name"]
                    .as_str()
                    .or_else(|| v["group_tag"].as_str())
                    .unwrap_or_else(|| p.file_stem().unwrap().to_str().unwrap());

                let bones: Vec<ObjectBone> =
                    obj_bones.into_iter().map(|b| b.to_object_bone()).collect();
                rigs.push(AvailableRig {
                    name: format!("{} ({} bones)", name, bones.len()),
                    bone_count: bones.len(),
                    bones,
                    source_file: p.file_name().unwrap().to_string_lossy().to_string(),
                });
            }
        }
    }

    // 3. Discover rigs directly from chunks/*.bin
    // Face-master rigs are collected separately and appended last so the GUI's
    // default rig (index 0) stays a real mesh/body rig for Composite + root motion.
    let mut face_rigs = Vec::new();
    if chunks_dir.exists()
        && let Ok(entries) = fs::read_dir(&chunks_dir)
    {
        for e in entries.flatten() {
            let p = e.path();
            let stem = p
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            if p.is_file()
                && p.extension().is_some_and(|ext| ext == "bin")
                && let Ok(bytes) = fs::read(&p)
            {
                // Overlord 1 FaceFX master-bone lists are not mesh skeletons;
                // expose them as a separate rig so the GUI can bind face clips.
                if let Some(face_bones) = parse_facefx_master_bones(&bytes)
                    && face_bones.len() >= 8
                {
                    let already_has = rigs.iter().chain(face_rigs.iter()).any(|r| {
                        r.bone_count == face_bones.len()
                            && r.bones.first().map(|b| &b.name)
                                == face_bones.first().map(|b| &b.name)
                    });
                    if !already_has {
                        face_rigs.push(AvailableRig {
                            name: format!(
                                "FaceFX Master Rig [{}] ({} bones)",
                                stem,
                                face_bones.len()
                            ),
                            bone_count: face_bones.len(),
                            bones: face_bones,
                            source_file: format!("{}.bin", stem),
                        });
                    }
                }
                let Ok(bones) = parse_object_bone_container(&bytes) else {
                    continue;
                };
                if bones.len() < 3 {
                    continue;
                }
                let sniffed = crate::engine::assets::sniffer::sniff_asset(&bytes, &stem);

                let already_has = rigs.iter().any(|r| {
                    r.bone_count == bones.len()
                        && r.bones.first().map(|b| &b.name) == bones.first().map(|b| &b.name)
                });

                if !already_has {
                    let clean_title = sniffed
                        .display_name
                        .split('(')
                        .next()
                        .unwrap_or(&stem)
                        .trim();
                    rigs.push(AvailableRig {
                        name: format!("{} [{}] ({} bones)", clean_title, stem, bones.len()),
                        bone_count: bones.len(),
                        bones,
                        source_file: format!("{}.bin", stem),
                    });
                }
            }
        }
    }
    rigs.extend(face_rigs);

    rigs
}

pub fn find_master_skeleton_for_mesh(
    mesh_stem: &str,
    project_dir: Option<&Path>,
) -> Option<Vec<ObjectBone>> {
    let base_dir = project_dir?;
    let chunks_dir = base_dir.join("chunks");
    let assets_dir = base_dir.join("assets");

    if !chunks_dir.exists() {
        return None;
    }

    let norm_mesh = normalize_asset_tag(mesh_stem);

    let objects_dir = assets_dir.join("objects");
    if objects_dir.exists()
        && let Ok(entries) = fs::read_dir(&objects_dir)
    {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|e| e == "json")
                && let Ok(content) = fs::read_to_string(&path)
                && let Ok(v) = serde_json::from_str::<serde_json::Value>(&content)
            {
                let mut matches = false;
                if let Some(bindings) = v["mesh_bindings"].as_array() {
                    for b in bindings {
                        let m_path = b["mesh_path"].as_str().unwrap_or_default();
                        let m_name = b["mesh_part_name"].as_str().unwrap_or_default();
                        if normalize_asset_tag(m_path).contains(&norm_mesh)
                            || norm_mesh.contains(&normalize_asset_tag(m_path))
                            || normalize_asset_tag(m_name).contains(&norm_mesh)
                        {
                            matches = true;
                            break;
                        }
                    }
                }

                if matches
                    && let Some(bones_val) = v["bones"].as_array()
                    && !bones_val.is_empty()
                    && let Ok(obj_bones) = serde_json::from_value::<
                        Vec<crate::engine::assets::object::FullObjectBoneJson>,
                    >(v["bones"].clone())
                {
                    return Some(obj_bones.into_iter().map(|b| b.to_object_bone()).collect());
                }
            }
        }
    }

    let candidates = [
        "chunk_0071_id0x2F.bin",
        "chunk_0072_id0x30.bin",
        "chunk_0066_id0x2A.bin",
    ];

    for c in &candidates {
        let p = chunks_dir.join(c);
        if p.exists()
            && let Ok(bytes) = fs::read(&p)
            && let Ok(bones) = parse_object_bone_container(&bytes)
            && bones.len() >= 40
        {
            return Some(bones);
        }
    }

    let mut fallback = None;
    if let Ok(entries) = fs::read_dir(&chunks_dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_file()
                && p.extension().is_some_and(|e| e == "bin")
                && let Ok(bytes) = fs::read(&p)
                && let Ok(bones) = parse_object_bone_container(&bytes)
                && !bones.is_empty()
            {
                let len = bones.len();
                if len >= 40 {
                    return Some(bones);
                }
                if fallback.is_none() {
                    fallback = Some(bones);
                }
            }
        }
    }

    fallback
}

pub fn find_master_skeleton(project_dir: Option<&Path>) -> Option<Vec<ObjectBone>> {
    find_master_skeleton_for_mesh("", project_dir)
}

/// The bounding box of the bind pose of a rig.
///
/// A rig whose bones do not reach over the mesh is a different rig than the one the
/// mesh was authored against, so this box is what tells the two apart.
pub fn rig_bind_bounds(bones: &[ObjectBone]) -> Option<(Vec3, Vec3)> {
    if bones.is_empty() {
        return None;
    }

    let pose = build_bind_pose(bones);
    let mut min = Vec3::INFINITY;
    let mut max = Vec3::NEG_INFINITY;
    for m in &pose.global {
        let p = m.transform_point3(Vec3::ZERO);
        min = min.min(p);
        max = max.max(p);
    }
    Some((min, max))
}

/// How well a rig matches a mesh.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RigFit {
    /// The mesh lies completely inside the rig's bone bounds.
    Contains,
    /// The mesh and the rig overlap, but the mesh sticks out of the rig.
    Overlaps,
    /// The mesh and the rig do not overlap at all.
    Disjoint,
}

/// Scores how well a rig fits a mesh.
///
/// The mesh vertices are weighted onto the bones, so for a matching pair they sit
/// inside the rig's bone bounds. A rig that does not even overlap the mesh is
/// certainly not the one the mesh was authored against.
pub fn rig_fit(rig_bones: &[ObjectBone], mesh_bounds: (Vec3, Vec3)) -> RigFit {
    let Some((r_min, r_max)) = rig_bind_bounds(rig_bones) else {
        return RigFit::Disjoint;
    };

    // The mesh bounds are in mesh space (Z-up), the bones are in world space (Y-up).
    let (m_min, m_max) = mesh_bounds;
    let a = dx9_to_world(m_min);
    let b = dx9_to_world(m_max);
    let m_min = a.min(b);
    let m_max = a.max(b);

    let overlap_min = m_min.max(r_min);
    let overlap_max = m_max.min(r_max);
    let overlaps = (overlap_max.x - overlap_min.x) > 0.0
        && (overlap_max.y - overlap_min.y) > 0.0
        && (overlap_max.z - overlap_min.z) > 0.0;
    if !overlaps {
        return RigFit::Disjoint;
    }

    // A small tolerance absorbs float noise in the bind pose.
    const TOL: f32 = 0.06;
    let inside = m_min.x >= r_min.x - TOL
        && m_max.x <= r_max.x + TOL
        && m_min.y >= r_min.y - TOL
        && m_max.y <= r_max.y + TOL
        && m_min.z >= r_min.z - TOL
        && m_max.z <= r_max.z + TOL;

    if inside {
        RigFit::Contains
    } else {
        RigFit::Overlaps
    }
}

/// Human readable summary of a rig fit, for the log.
pub fn describe_rig_fit(fit: RigFit) -> &'static str {
    match fit {
        RigFit::Contains => "mesh is inside the rig bounds",
        RigFit::Overlaps => "mesh overlaps the rig but sticks out of it",
        RigFit::Disjoint => "mesh does not overlap the rig at all",
    }
}

/// How far the mesh vertices sit away from the bones they are weighted to.
///
/// A mesh that was authored against a rig has its vertices right next to those bones,
/// so the average distance is small. When the wrong rig is picked the vertices are
/// nowhere near the bones they address and the distance explodes.
pub fn rig_deviation(
    rig_bones: &[ObjectBone],
    mesh_positions: &[Vector3],
    joints: &[[u16; 4]],
    weights: &[Vector4],
) -> Option<f32> {
    if rig_bones.is_empty() || mesh_positions.is_empty() {
        return None;
    }

    let pose = build_bind_pose(rig_bones);
    let bone_pos: Vec<Vec3> = pose
        .global
        .iter()
        .map(|m| m.transform_point3(Vec3::ZERO))
        .collect();

    let mut total = 0.0f32;
    let mut count = 0usize;

    for (i, p) in mesh_positions.iter().enumerate() {
        let Some(j) = joints.get(i) else { continue };
        let Some(w) = weights.get(i) else { continue };
        let ws = [w.x, w.y, w.z, w.w];
        let wsum = ws.iter().sum::<f32>();
        if wsum <= 0.001 {
            continue;
        }

        let mut acc = Vec3::ZERO;
        let mut usable = true;
        for k in 0..4 {
            if ws[k] <= 0.0 {
                continue;
            }
            let bi = j[k] as usize;
            if bi >= bone_pos.len() {
                usable = false;
                break;
            }
            acc += bone_pos[bi] * ws[k];
        }
        if !usable {
            continue;
        }

        // The mesh is authored Z-up, the bones live in the Y-up world space.
        let vertex = dx9_to_world(Vec3::new(p.x, p.y, p.z));
        total += (vertex - acc).length();
        count += 1;
    }

    if count == 0 {
        return None;
    }
    Some(total / count as f32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::math::{Vector3 as MVec3, Vector4};

    fn bone_at(name: &str, pos: glam::Vec3) -> ObjectBone {
        ObjectBone {
            name: name.to_string(),
            matrix: [
                1.0, 0.0, 0.0, 0.0, //
                0.0, 1.0, 0.0, 0.0, //
                0.0, 0.0, 1.0, 0.0, //
                pos.x, pos.y, pos.z, 1.0,
            ],
            rotation: Vector4 {
                x: 0.0,
                y: 0.0,
                z: 0.0,
                w: 1.0,
            },
            translation: MVec3 {
                x: pos.x,
                y: pos.y,
                z: pos.z,
            },
            bone_id: 0,
            parent_index: -1,
            next_sibling_index: -1,
            first_child_index: -1,
            aux_id: 0,
        }
    }

    /// A rig with some volume, so the bounding box is not degenerate.
    fn test_rig() -> Vec<ObjectBone> {
        vec![
            bone_at("a", glam::Vec3::new(-1.0, 0.0, -0.5)),
            bone_at("b", glam::Vec3::new(1.0, 0.0, 0.5)),
            bone_at("c", glam::Vec3::new(0.0, 1.0, 0.0)),
        ]
    }

    #[test]
    fn rig_fit_accepts_a_mesh_that_sits_on_the_bones() {
        let bones = test_rig();
        let mesh_bounds = (glam::Vec3::splat(-0.2), glam::Vec3::splat(0.2));
        assert_ne!(rig_fit(&bones, mesh_bounds), RigFit::Disjoint);
    }

    #[test]
    fn rig_fit_rejects_a_mesh_from_another_space() {
        let bones = test_rig();
        // Ten metres away in every direction - definitely a different asset.
        let mesh_bounds = (glam::Vec3::splat(10.0), glam::Vec3::splat(11.0));
        assert_eq!(rig_fit(&bones, mesh_bounds), RigFit::Disjoint);
    }

    #[test]
    fn rig_fit_compares_the_mesh_in_world_space() {
        // A mesh that is Z-up (authored) and a rig that is Y-up. The mesh bounds are
        // given in mesh space and have to be converted before the comparison.
        let bones = test_rig();

        // Mesh space: a slab along Z. After the conversion it lies along Y, right
        // next to the bones.
        let mesh_bounds = (
            glam::Vec3::new(-0.1, -0.1, -1.0),
            glam::Vec3::new(0.1, 0.1, 0.0),
        );
        assert_ne!(rig_fit(&bones, mesh_bounds), RigFit::Disjoint);
    }

    #[test]
    fn discovers_facefx_master_rig_from_chunks() {
        let dir = std::env::temp_dir().join(format!("treovl_face_rig_test_{}", std::process::id()));
        let chunks = dir.join("chunks");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&chunks).expect("chunks dir");

        let mut blob = Vec::new();
        for i in 0..10 {
            let mut rec = [0u8; 144];
            let name = format!("Lips_Test_{}", i);
            rec[..name.len()].copy_from_slice(name.as_bytes());
            blob.extend_from_slice(&rec);
        }
        fs::write(chunks.join("chunk_face.bin"), blob).expect("write face blob");

        // A body rig is present: the GUI picks index 0, so it must stay the body rig.
        let body = vec![bone_at("Body_Root", glam::Vec3::ZERO)];
        let rigs = discover_all_project_rigs(&body, Some(&dir));
        let face = rigs
            .iter()
            .find(|r| r.name.contains("FaceFX Master Rig"))
            .expect("face rig discovered");
        assert_eq!(face.bone_count, 10);
        assert_eq!(face.bones[0].name, "Lips_Test_0");
        // The GUI selects rig index 0 by default; it must be a body/mesh rig.
        assert!(!rigs[0].name.contains("FaceFX Master Rig"));
        assert_eq!(rigs.last().map(|r| &r.name), Some(&face.name));
        let _ = fs::remove_dir_all(&dir);
    }
}
