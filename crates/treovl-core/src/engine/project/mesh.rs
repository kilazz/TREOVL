//! Assembly of the mesh previews: single chunks and the composite view.

use std::fs;
use std::path::Path;
use std::sync::Arc;

use glam::Vec3;

use crate::engine::assets::mesh::tangents::generate_tangents;
use crate::engine::math::Vector3;

use super::textures::resolve_smart_textures_for_mesh;
use super::types::{AlphaMode, RenderSubmesh};

/// How a diffuse texture's alpha should be used, from its contents:
/// soft opacity when many texels are partially transparent, a cutout when
/// the alpha is mostly one bit, opaque otherwise.
pub fn alpha_mode_of(rgba: &[u8]) -> AlphaMode {
    let mut transparent = 0usize;
    let mut partial = 0usize;
    let mut total = 0usize;
    for pixel in rgba.as_chunks::<4>().0 {
        total += 1;
        let alpha = pixel[3];
        if alpha < 16 {
            transparent += 1;
        } else if alpha < 240 {
            partial += 1;
        }
    }
    if total == 0 {
        return AlphaMode::Opaque;
    }
    let partial_share = partial as f32 / total as f32;
    let transparent_share = transparent as f32 / total as f32;
    if partial_share > 0.15 {
        AlphaMode::Blend
    } else if transparent_share > 0.02 {
        AlphaMode::Cutout
    } else {
        AlphaMode::Opaque
    }
}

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
    let alpha_mode = tex_arc
        .as_ref()
        .map(|texture| alpha_mode_of(&texture.2))
        .unwrap_or_default();
    // Packed colours are stored BGRA; the shader multiplies them with the
    // diffuse and uses their alpha for the cutout.
    let mut colors: Vec<crate::engine::math::Vector4> = parsed
        .colors
        .iter()
        .map(|packed| {
            let [b, g, r, a] = packed.to_le_bytes();
            crate::engine::math::Vector4 {
                x: r as f32 / 255.0,
                y: g as f32 / 255.0,
                z: b as f32 / 255.0,
                w: a as f32 / 255.0,
            }
        })
        .collect();
    // Some meshes store a non-alpha byte there (a whole tree with alpha 0.01
    // on every vertex would be invisible in the game): a channel that never
    // reaches a usable opacity is treated as fully opaque.
    let max_alpha = colors.iter().map(|color| color.w).fold(0.0f32, f32::max);
    if !colors.is_empty() && max_alpha < 0.05 {
        for color in &mut colors {
            color.w = 1.0;
        }
    }
    // Greyscale channels are weights (wind stiffness, baked shading), not a
    // colour: multiplying them only darkens the surface. Chromatic colours
    // (orange ferns, tinted props) are kept.
    let chromatic = colors.iter().any(|color| {
        let max = color.x.max(color.y).max(color.z);
        let min = color.x.min(color.y).min(color.z);
        max - min > 0.05
    });
    if !chromatic {
        for color in &mut colors {
            color.x = 1.0;
            color.y = 1.0;
            color.z = 1.0;
        }
    }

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
        colors,
        alpha_mode,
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

#[cfg(test)]
mod alpha_tests {
    use super::{AlphaMode, alpha_mode_of};

    fn rgba(alphas: &[u8]) -> Vec<u8> {
        alphas.iter().flat_map(|a| [255, 255, 255, *a]).collect()
    }

    #[test]
    fn opaque_texture_stays_opaque() {
        assert_eq!(alpha_mode_of(&rgba(&[255; 64])), AlphaMode::Opaque);
    }

    #[test]
    fn one_bit_alpha_is_a_cutout() {
        let mut alphas = [255u8; 64];
        for a in alphas.iter_mut().take(16) {
            *a = 0;
        }
        assert_eq!(alpha_mode_of(&rgba(&alphas)), AlphaMode::Cutout);
    }

    #[test]
    fn soft_alpha_blends() {
        let alphas: Vec<u8> = (0..64).map(|i| (i * 4) as u8).collect();
        assert_eq!(alpha_mode_of(&rgba(&alphas)), AlphaMode::Blend);
    }

    #[test]
    fn empty_texture_is_opaque() {
        assert_eq!(alpha_mode_of(&[]), AlphaMode::Opaque);
    }
}
