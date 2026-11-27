//! Assembly of the mesh previews: single chunks and the composite view.

use std::fs;
use std::path::Path;
use std::sync::Arc;

use glam::Vec3;

use crate::engine::assets::mesh::tangents::generate_tangents;
use crate::engine::math::Vector3;

use super::textures::resolve_smart_textures_for_mesh;
use super::types::RenderSubmesh;

/// The bounding box of a mesh in bind space.
pub fn mesh_bounds(positions: &[Vector3]) -> Option<(Vec3, Vec3)> {
    let first = positions.first()?;
    let mut min = Vec3::new(first.x, first.y, first.z);
    let mut max = min;
    for p in &positions[1..] {
        let v = Vec3::new(p.x, p.y, p.z);
        min = min.min(v);
        max = max.max(v);
    }
    Some((min, max))
}

/// Loads a submesh with its geometry, computed MikkTSpace tangents, and resolved Diffuse & Normal textures.
pub fn load_mesh_with_smart_texture(
    bytes: &[u8],
    mesh_stem: &str,
    project_dir: Option<&Path>,
) -> Option<RenderSubmesh> {
    let parsed = crate::engine::assets::mesh::extract_mesh_geometry(bytes).ok()?;
    let (resolved_diffuse, resolved_normal, resolved_mask) =
        resolve_smart_textures_for_mesh(project_dir, mesh_stem, Some(bytes));

    let tex_arc = resolved_diffuse.map(|t| Arc::new((t.width, t.height, t.rgba)));
    let norm_arc = resolved_normal.map(|t| Arc::new((t.width, t.height, t.rgba)));
    let mask_arc = resolved_mask.map(|t| Arc::new((t.width, t.height, t.rgba)));

    // Prefer the tangent quaternion authored into the mesh (last 16 bytes of
    // each 53/54-byte vertex). It matches the original normal maps; the
    // generated fallback is only for meshes without that field.
    let has_authored_tangents = parsed.tangents.len() == parsed.positions.len()
        && parsed.tangents.iter().all(|t| t.w.abs() > 0.5);
    let tangents = if has_authored_tangents {
        parsed.tangents.clone()
    } else {
        generate_tangents(
            &parsed.positions,
            &parsed.normals,
            &parsed.uvs,
            &parsed.indices,
        )
    };

    let attribute_names: Vec<String> = parsed
        .attributes
        .iter()
        .map(|a| format!("{:?}", a.semantic))
        .collect();

    // A mesh without usable joint indices and weights has to stay in its bind pose.
    let has_skin_data =
        parsed.is_skinned && !parsed.joints.is_empty() && !parsed.weights.is_empty();

    Some(RenderSubmesh {
        name: mesh_stem.to_string(),
        rest_positions: parsed.positions,
        rest_normals: parsed.normals,
        rest_tangents: tangents,
        joints: parsed.joints,
        weights: parsed.weights,
        bones: parsed.bones,
        indices: parsed.indices,
        uvs: parsed.uvs,
        texture: tex_arc,
        normal_texture: norm_arc,
        mask_texture: mask_arc,
        has_skin_data,
        is_terrain: false,
        stride: parsed.stride,
        attribute_names,
        palette_names: parsed.palette_names,
        aux_block_ids: parsed.aux_blocks.iter().map(|b| b.id).collect(),
        auxiliary_matrix_count: parsed.auxiliary_matrices.len(),
        deform_centers: parsed
            .auxiliary_matrices
            .iter()
            .map(|m| Vector3 {
                x: m[12],
                y: m[13],
                z: m[14],
            })
            .collect(),
    })
}

pub fn build_composite_mesh_assembly(
    _stem: &str,
    project_dir: Option<&Path>,
) -> (Vec<RenderSubmesh>, bool) {
    let base_dir = match project_dir {
        Some(d) => d,
        None => return (Vec::new(), false),
    };

    let assets_dir = base_dir.join("edit");
    let meshes_dir = assets_dir.join("meshes");

    let mut submeshes = Vec::new();

    if meshes_dir.exists()
        && let Ok(entries) = fs::read_dir(&meshes_dir)
    {
        let mut mesh_paths: Vec<_> = entries
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|ext| ext == "glb"))
            .map(|e| e.path())
            .collect();
        mesh_paths.sort();

        for m_path in mesh_paths {
            let m_stem = m_path.file_stem().unwrap_or_default().to_string_lossy();
            if m_stem.ends_with("_MASTER_RIG") {
                continue;
            }

            // The exported mesh is named "<name>_chunk_<id>_<hex>", and the chunk in
            // the workspace keeps that whole suffix. Reading the chunk instead of the
            // export keeps the skinning palette of the mesh.
            let chunk_name = m_stem
                .split_once("_chunk_")
                .map(|(_, tail)| format!("chunk_{tail}"))
                .or_else(|| {
                    m_stem
                        .split('_')
                        .find(|s| s.starts_with("chunk"))
                        .map(|s| s.to_string())
                });
            let chunk_file = chunk_name.and_then(|c| {
                crate::engine::container::baseline::data_path_of(base_dir, &format!("{c}.bin"))
            });

            let bytes_opt = if let Some(ref cf) = chunk_file
                && cf.exists()
            {
                fs::read(cf).ok()
            } else {
                fs::read(&m_path).ok()
            };

            if let Some(bytes) = bytes_opt
                && let Some(sm) = load_mesh_with_smart_texture(&bytes, &m_stem, project_dir)
            {
                submeshes.push(sm);
            }
        }
    }

    let has_composite = submeshes.len() > 1;
    (submeshes, has_composite)
}
