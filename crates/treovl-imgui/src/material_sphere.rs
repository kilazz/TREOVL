//! Procedural preview sphere and material texture lookup for the Material Editor.
//! The sphere is drawn through the same `treovl-render` mesh pipeline as the
//! level, so the preview shows the real diffuse/normal/mask shading.

use std::sync::Arc;

use treovl_core::engine::math::{Vector2, Vector3, Vector4};
use treovl_core::engine::project::normalize_asset_tag;
use treovl_core::engine::project::types::RenderSubmesh;

/// UV sphere in bind pose, ready for the textured mesh pipeline.
pub(crate) fn sphere_mesh() -> RenderSubmesh {
    const SEGMENTS: usize = 32;
    const RINGS: usize = 16;
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut tangents = Vec::new();
    let mut uvs = Vec::new();
    let mut indices = Vec::new();

    for ring in 0..=RINGS {
        let phi = std::f32::consts::PI * ring as f32 / RINGS as f32;
        for segment in 0..=SEGMENTS {
            let theta = std::f32::consts::TAU * segment as f32 / SEGMENTS as f32;
            let p = Vector3 {
                x: phi.sin() * theta.cos(),
                y: phi.cos(),
                z: phi.sin() * theta.sin(),
            };
            let tangent = if p.x.abs() + p.z.abs() < 1e-4 {
                Vector3 {
                    x: 1.0,
                    y: 0.0,
                    z: 0.0,
                }
            } else {
                Vector3 {
                    x: -theta.sin(),
                    y: 0.0,
                    z: theta.cos(),
                }
            };
            positions.push(p);
            normals.push(p);
            tangents.push(Vector4 {
                x: tangent.x,
                y: tangent.y,
                z: tangent.z,
                w: 1.0,
            });
            uvs.push(Vector2 {
                x: segment as f32 / SEGMENTS as f32,
                y: 1.0 - ring as f32 / RINGS as f32,
            });
        }
    }
    for ring in 0..RINGS {
        for segment in 0..SEGMENTS {
            let a = ring * (SEGMENTS + 1) + segment;
            let b = a + SEGMENTS + 1;
            indices.extend_from_slice(&[a as u32, b as u32, a as u32 + 1]);
            indices.extend_from_slice(&[b as u32, b as u32 + 1, a as u32 + 1]);
        }
    }
    let count = positions.len();
    RenderSubmesh {
        name: "material-preview-sphere".into(),
        rest_positions: positions,
        rest_normals: normals,
        rest_tangents: tangents,
        joints: vec![[0; 4]; count],
        weights: vec![
            Vector4 {
                x: 1.0,
                y: 0.0,
                z: 0.0,
                w: 0.0,
            };
            count
        ],
        bones: Vec::new(),
        indices,
        uvs,
        texture: None,
        normal_texture: None,
        mask_texture: None,
        has_skin_data: false,
        is_terrain: false,
        stride: 32,
        attribute_names: vec![
            "Position".into(),
            "Normal".into(),
            "Tangent".into(),
            "Uv".into(),
        ],
        palette_names: Vec::new(),
        aux_block_ids: Vec::new(),
        auxiliary_matrix_count: 0,
        deform_centers: Vec::new(),
        colors: Vec::new(),
        alpha_mode: Default::default(),
    }
}

fn block_name(doc: &serde_json::Value, id: u64) -> String {
    doc.get("blocks")
        .and_then(|v| v.as_array())
        .and_then(|blocks| {
            blocks
                .iter()
                .find(|b| b.get("id").and_then(|v| v.as_u64()) == Some(id))
        })
        .and_then(|b| b.get("name"))
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string()
}

fn texture_arc(project_dir: &std::path::Path, name: &str) -> Option<Arc<(u32, u32, Vec<u8>)>> {
    if name.is_empty() {
        return None;
    }
    let tag = normalize_asset_tag(name);
    let file = std::fs::read_dir(project_dir.join("edit").join("textures"))
        .ok()?
        .flatten()
        .find(|e| {
            e.path().is_file()
                && normalize_asset_tag(&e.path().file_name().unwrap_or_default().to_string_lossy())
                    == tag
        })?;
    let bytes = std::fs::read(file.path()).ok()?;
    let parsed = treovl_core::engine::assets::texture::parse_texture_chunk(&bytes).ok()?;
    let rgba = treovl_core::utils::dds_decoder::decode_to_rgba(
        parsed.width,
        parsed.height,
        parsed.format,
        &parsed.pixel_data,
    );
    Some(Arc::new((parsed.width, parsed.height, rgba)))
}

/// Rebind the sphere's diffuse/normal/mask to the selected material.
pub(crate) fn apply_material_textures(
    mesh: &mut RenderSubmesh,
    doc: &serde_json::Value,
    project_dir: &std::path::Path,
) {
    mesh.texture = texture_arc(project_dir, &block_name(doc, 30));
    mesh.normal_texture = texture_arc(project_dir, &block_name(doc, 42));
    mesh.mask_texture = texture_arc(project_dir, &block_name(doc, 44));
}
