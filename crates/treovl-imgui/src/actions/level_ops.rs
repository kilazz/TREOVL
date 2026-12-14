//! Level loading and OMP dependency commands.
use super::*;
use serde::Deserialize;
use std::sync::LazyLock;

#[derive(Deserialize)]
struct MarkerVisual {
    size: f32,
}

#[derive(Deserialize)]
struct MarkerVisuals {
    default: MarkerVisual,
    categories: std::collections::HashMap<String, MarkerVisual>,
    /// Template kind -> gizmo shape (`box`, `octa`, `tetra`).
    #[serde(default)]
    shapes: std::collections::HashMap<String, String>,
    /// Optional per-kind size override.
    #[serde(default)]
    shape_sizes: std::collections::HashMap<String, f32>,
}

static MARKER_VISUALS: LazyLock<&'static MarkerVisuals> = LazyLock::new(|| {
    let embedded = include_str!("../../assets/marker_visuals.json");
    let text = treovl_base::data::load_data("marker_visuals.json", embedded);
    let parsed = serde_json::from_str(&text).or_else(|_| serde_json::from_str(embedded));
    Box::leak(Box::new(
        parsed.expect("embedded marker_visuals.json must be valid"),
    ))
});

#[derive(Deserialize)]
struct LocatorModels {
    version: u32,
    #[serde(default)]
    editor_categories: Vec<String>,
    #[serde(default)]
    category_meshes: std::collections::HashMap<String, String>,
    /// Short toolbar labels, keyed by the same category names.
    #[serde(default)]
    short_labels: std::collections::HashMap<String, String>,
}

static LOCATOR_MODELS: LazyLock<&'static LocatorModels> = LazyLock::new(|| {
    let embedded = include_str!("../../assets/locator_models.json");
    let text = treovl_base::data::load_data("locator_models.json", embedded);
    let parsed = serde_json::from_str::<LocatorModels>(&text)
        .ok()
        .filter(|models| models.version == 1)
        .or_else(|| serde_json::from_str(embedded).ok());
    let models = parsed.expect("embedded locator_models.json must be valid");
    Box::leak(Box::new(models))
});

/// Resolve a TREOVL-chosen display mesh for a marker category. This is an
/// editor interpretation: the shipped marker has no mesh reference at all.
fn locator_model(
    inst: &treovl_core::engine::assets::world::map::MapInstance,
    library: &treovl_core::engine::project::AssetLibrary,
) -> Option<(std::path::PathBuf, String)> {
    let name = LOCATOR_MODELS
        .category_meshes
        .get(&inst.category)
        .or_else(|| {
            LOCATOR_MODELS
                .category_meshes
                .iter()
                .find(|(category, _)| category.eq_ignore_ascii_case(&inst.category))
                .map(|(_, name)| name)
        })?;
    let asset = library.resolve(name, None)?;
    let stem = library
        .asset_for_path(&asset.chunk_path)
        .filter(|a| !a.key.is_empty())
        .map(|a| a.key.clone())
        .unwrap_or_else(|| {
            asset
                .chunk_path
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| name.clone())
        });
    Some((asset.chunk_path.clone(), stem))
}

/// Categories offered as visibility checkboxes in the viewport toolbar.
/// Visibility is controlled only by those checkboxes, never by the data file.
pub(crate) fn marker_categories() -> &'static [String] {
    static CATEGORIES: LazyLock<Vec<String>> = LazyLock::new(|| {
        let mut out = LOCATOR_MODELS.editor_categories.clone();
        for category in LOCATOR_MODELS.category_meshes.keys() {
            if !out.iter().any(|c| c.eq_ignore_ascii_case(category)) {
                out.push(category.clone());
            }
        }
        out
    });
    &CATEGORIES
}

/// Compact label for the MARK toolbar row, with a safe fallback.
pub(crate) fn marker_short_label(category: &str) -> String {
    LOCATOR_MODELS
        .short_labels
        .get(category)
        .cloned()
        .unwrap_or_else(|| category.chars().take(5).collect())
}

/// Build a small cube locator for an OMP marker that carries no mesh reference.
/// Every original marker stays visible, sized by its category from JSON data.
fn marker_placeholder(
    inst: &treovl_core::engine::assets::world::map::MapInstance,
    label: Option<&str>,
    kind: Option<&str>,
) -> crate::scene::LevelPart {
    use treovl_core::engine::math::{Vector2, Vector3, Vector4};
    let display = label.unwrap_or(&inst.category);
    use treovl_core::engine::project::types::RenderSubmesh;

    let mut size = MARKER_VISUALS
        .categories
        .get(&inst.category)
        .unwrap_or(&MARKER_VISUALS.default)
        .size
        .max(0.05);
    let shape = kind
        .and_then(|kind| MARKER_VISUALS.shapes.get(kind))
        .map(String::as_str)
        .unwrap_or("box");
    if let Some(kind) = kind
        && let Some(override_size) = MARKER_VISUALS.shape_sizes.get(kind)
    {
        size = override_size.max(0.05);
    }
    let (corners, faces): (Vec<[f32; 3]>, Vec<Vec<usize>>) = match shape {
        "octa" => (
            vec![
                [1.0, 0.0, 0.0],
                [-1.0, 0.0, 0.0],
                [0.0, 1.0, 0.0],
                [0.0, -1.0, 0.0],
                [0.0, 0.0, 1.0],
                [0.0, 0.0, -1.0],
            ],
            vec![
                vec![0, 2, 4],
                vec![2, 1, 4],
                vec![1, 3, 4],
                vec![3, 0, 4],
                vec![2, 0, 5],
                vec![1, 2, 5],
                vec![3, 1, 5],
                vec![0, 3, 5],
            ],
        ),
        "tetra" => (
            vec![
                [1.0, 0.0, -0.5],
                [-1.0, 0.0, -0.5],
                [0.0, 1.732, -0.5],
                [0.0, 0.577, 1.5],
            ],
            vec![vec![0, 2, 1], vec![0, 1, 3], vec![1, 2, 3], vec![2, 0, 3]],
        ),
        _ => (
            vec![
                [-1.0, -1.0, -1.0],
                [1.0, -1.0, -1.0],
                [1.0, 1.0, -1.0],
                [-1.0, 1.0, -1.0],
                [-1.0, -1.0, 1.0],
                [1.0, -1.0, 1.0],
                [1.0, 1.0, 1.0],
                [-1.0, 1.0, 1.0],
            ],
            vec![
                vec![1, 2, 6, 5],
                vec![4, 7, 3, 0],
                vec![2, 3, 7, 6],
                vec![0, 1, 5, 4],
                vec![5, 6, 7, 4],
                vec![0, 3, 2, 1],
            ],
        ),
    };
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut mesh_uvs = Vec::new();
    let mut indices = Vec::new();
    for face in &faces {
        let base = positions.len() as u32;
        let a = corners[face[0]];
        let b = corners[face[1]];
        let c = corners[face[2]];
        let ux = b[0] - a[0];
        let uy = b[1] - a[1];
        let uz = b[2] - a[2];
        let vx = c[0] - a[0];
        let vy = c[1] - a[1];
        let vz = c[2] - a[2];
        let raw = [uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx];
        let len = (raw[0] * raw[0] + raw[1] * raw[1] + raw[2] * raw[2])
            .sqrt()
            .max(1e-6);
        let normal = [raw[0] / len, raw[1] / len, raw[2] / len];
        for (slot, corner) in face.iter().enumerate() {
            let p = corners[*corner];
            positions.push(Vector3 {
                x: p[0] * size,
                y: p[1] * size,
                z: p[2] * size,
            });
            normals.push(Vector3 {
                x: normal[0],
                y: normal[1],
                z: normal[2],
            });
            mesh_uvs.push(Vector2 {
                x: if slot == 1 || slot == 2 { 1.0 } else { 0.0 },
                y: if slot >= 2 { 1.0 } else { 0.0 },
            });
        }
        for fan in 1..face.len() - 1 {
            indices.extend_from_slice(&[base, base + fan as u32, base + fan as u32 + 1]);
        }
    }
    let vertex_count = positions.len();
    let mut mesh = RenderSubmesh {
        name: format!("locator:{} [{display}]", inst.name),
        rest_positions: positions,
        rest_normals: normals,
        rest_tangents: vec![
            Vector4 {
                x: 1.0,
                y: 0.0,
                z: 0.0,
                w: 1.0,
            };
            vertex_count
        ],
        joints: vec![[0; 4]; vertex_count],
        weights: vec![
            Vector4 {
                x: 1.0,
                y: 0.0,
                z: 0.0,
                w: 0.0,
            };
            vertex_count
        ],
        bones: Vec::new(),
        indices,
        uvs: mesh_uvs,
        texture: None,
        normal_texture: None,
        mask_texture: None,
        has_skin_data: false,
        is_terrain: false,
        stride: 32,
        attribute_names: vec!["Position".into(), "Normal".into(), "Uv".into()],
        palette_names: Vec::new(),
        aux_block_ids: Vec::new(),
        auxiliary_matrix_count: 0,
        deform_centers: Vec::new(),
        colors: Vec::new(),
        alpha_mode: Default::default(),
    };
    bake_level_transform(&mut mesh, &instance_glam(inst, 1.0));
    let bounds = submesh_bounds(&mesh);
    let mut part = crate::scene::LevelPart::new(
        format!("locator:{} [{display}]", inst.name),
        mesh,
        bounds,
        0,
    );
    part.detail = format!("{} | no mesh", inst.category);
    part.position = inst.position;
    part.group = inst.group_name.clone().unwrap_or_default();
    part
}

/// Turn a VFX template into small coloured quads, one per parsed emitter.
/// This is a lightweight stand-in for the game's particle system: emitter
/// count, size and colour come from the real VFX data, not from a guess.
fn vfx_parts(
    inst: &treovl_core::engine::assets::world::map::MapInstance,
    path: &std::path::Path,
    label: &str,
    library: &treovl_core::engine::project::AssetLibrary,
) -> Vec<crate::scene::LevelPart> {
    use std::sync::Arc;
    use treovl_core::engine::assets::vfx::export_vfx_to_json;
    use treovl_core::engine::math::{Vector2, Vector3, Vector4};
    use treovl_core::engine::project::types::RenderSubmesh;

    let Some(bytes) = library.read_path(path) else {
        return Vec::new();
    };
    let Ok(text) = export_vfx_to_json(&bytes) else {
        return Vec::new();
    };
    let Ok(json) = serde_json::from_str::<serde_json::Value>(&text) else {
        return Vec::new();
    };
    let Some(emitters) = json["emitters"].as_array() else {
        return Vec::new();
    };
    let mut parts = Vec::new();
    for (index, emitter) in emitters.iter().take(4).enumerate() {
        let size = emitter["size"].as_f64().unwrap_or(0.5).max(0.05) as f32;
        let speed = emitter["speed"].as_f64().unwrap_or(1.5).max(0.0) as f32;
        let lifetime = emitter["lifetime"].as_f64().unwrap_or(1.2).max(0.1) as f32;
        let rgba = emitter["color_rgba"].as_str().unwrap_or("1,1,1,1");
        let mut channels = [255u8; 4];
        for (slot, raw) in rgba
            .split([',', ' '])
            .filter(|s| !s.is_empty())
            .take(4)
            .enumerate()
        {
            if let Ok(value) = raw.parse::<f32>() {
                channels[slot] = (value.clamp(0.0, 1.0) * 255.0) as u8;
            }
        }
        let offset = (index as f32) * size * 0.6;
        let center = [
            inst.position[0] + offset,
            inst.position[1],
            inst.position[2] + offset * 0.3,
        ];
        let corners = [[-size, -size], [size, -size], [size, size], [-size, size]];
        let positions = corners
            .iter()
            .map(|[x, y]| Vector3 {
                x: center[0] + x,
                y: center[1] + y,
                z: center[2],
            })
            .collect();
        let mesh = RenderSubmesh {
            name: format!("vfx:{label}/emitter{index}"),
            rest_positions: positions,
            rest_normals: vec![
                Vector3 {
                    x: 0.0,
                    y: 0.0,
                    z: 1.0,
                };
                4
            ],
            rest_tangents: vec![
                Vector4 {
                    x: 1.0,
                    y: 0.0,
                    z: 0.0,
                    w: 1.0,
                };
                4
            ],
            joints: vec![[0; 4]; 4],
            weights: vec![
                Vector4 {
                    x: 1.0,
                    y: 0.0,
                    z: 0.0,
                    w: 0.0,
                };
                4
            ],
            bones: Vec::new(),
            indices: vec![0, 1, 2, 0, 2, 3],
            uvs: vec![
                Vector2 { x: 0.0, y: 0.0 },
                Vector2 { x: 1.0, y: 0.0 },
                Vector2 { x: 1.0, y: 1.0 },
                Vector2 { x: 0.0, y: 1.0 },
            ],
            texture: Some(Arc::new((1, 1, channels.to_vec()))),
            normal_texture: None,
            mask_texture: None,
            has_skin_data: false,
            is_terrain: false,
            stride: 32,
            attribute_names: vec!["Position".into(), "Normal".into(), "Uv".into()],
            palette_names: Vec::new(),
            aux_block_ids: Vec::new(),
            auxiliary_matrix_count: 0,
            deform_centers: Vec::new(),
            colors: Vec::new(),
            alpha_mode: Default::default(),
        };
        let bounds = submesh_bounds(&mesh);
        let mut part =
            crate::scene::LevelPart::new(format!("vfx:{label}/emitter{index}"), mesh, bounds, 0);
        part.detail = format!("VFX {label} emitter {index}");
        part.position = center;
        part.group = inst.group_name.clone().unwrap_or_default();
        part.vfx = Some(crate::scene::VfxEmitterData {
            center,
            color: [
                channels[0] as f32 / 255.0,
                channels[1] as f32 / 255.0,
                channels[2] as f32 / 255.0,
                channels[3] as f32 / 255.0,
            ],
            size,
            speed,
            lifetime,
        });
        parts.push(part);
    }
    parts
}

type AtlasTexture = (String, std::sync::Arc<(u32, u32, Vec<u8>)>);

/// Find the base ground diffuse referenced by the map's terrain palette.
/// The soil multi-texture is a decal atlas with transparent pixels and must
/// not be used as the terrain surface.
fn terrain_palette_texture(
    library: &treovl_core::engine::project::AssetLibrary,
    game_root: Option<&std::path::Path>,
    palette_name: Option<&str>,
    role: &str,
) -> Option<AtlasTexture> {
    use treovl_core::engine::project::normalize_asset_tag;
    let name = palette_name?;
    let wanted = normalize_asset_tag(name);
    let mut projects: Vec<std::path::PathBuf> = library
        .assets
        .iter()
        .filter(|a| a.key.contains("TS"))
        .filter_map(|a| {
            a.chunk_path
                .ancestors()
                .find(|d| d.join("edit").is_dir() && d.join("data").is_dir())
                .map(|d| d.to_path_buf())
        })
        .collect();
    // A whole-game library root stays authoritative even when the active
    // library was later replaced by a single unpacked folder for inspection.
    if let Some(root) = game_root
        && let Ok(entries) = std::fs::read_dir(root.join("Extract"))
    {
        for entry in entries.flatten() {
            let dir = entry.path();
            if dir.join("edit").is_dir() && dir.join("data").is_dir() {
                projects.push(dir);
            }
        }
    }
    projects.sort();
    projects.dedup();
    for project in projects {
        let Ok(entries) = std::fs::read_dir(project.join("edit").join("terrain_palettes")) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(text) = std::fs::read_to_string(entry.path()) else {
                continue;
            };
            let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
                continue;
            };
            let palette = value
                .get("palette_name")
                .and_then(|v| v.as_str())
                .unwrap_or_default();
            if !normalize_asset_tag(palette).contains(&wanted) {
                continue;
            }
            let Some(textures) = value.get("textures").and_then(|v| v.as_array()) else {
                continue;
            };
            let Some(base) = textures.iter().find(|t| {
                t.get("role")
                    .and_then(|v| v.as_str())
                    .is_some_and(|r| r.eq_ignore_ascii_case(role))
            }) else {
                continue;
            };
            let texture_name = base
                .get("filename")
                .and_then(|v| v.as_str())
                .unwrap_or_default();
            if texture_name.is_empty() {
                continue;
            }
            let tex_tag = normalize_asset_tag(texture_name);
            let candidates = std::fs::read_dir(project.join("edit").join("textures"))
                .ok()
                .into_iter()
                .flatten()
                .flatten()
                .filter(|e| e.path().is_file())
                .collect::<Vec<_>>();
            // Prefer the exact texture name: "B2" also matches "B2_SPEC_TEMP".
            let file = candidates
                .iter()
                .find(|e| {
                    normalize_asset_tag(&e.path().file_name().unwrap_or_default().to_string_lossy())
                        == tex_tag
                })
                .or_else(|| {
                    candidates.iter().find(|e| {
                        normalize_asset_tag(
                            &e.path().file_name().unwrap_or_default().to_string_lossy(),
                        )
                        .contains(&tex_tag)
                    })
                });
            let Some(file) = file else {
                continue;
            };
            let Ok(bytes) = std::fs::read(file.path()) else {
                continue;
            };
            let Ok(parsed) = treovl_core::engine::assets::texture::parse_texture_chunk(&bytes)
            else {
                continue;
            };
            let rgba = treovl_core::utils::dds_decoder::decode_to_rgba(
                parsed.width,
                parsed.height,
                parsed.format,
                &parsed.pixel_data,
            );
            return Some((
                file.path()
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned(),
                std::sync::Arc::new((parsed.width, parsed.height, rgba)),
            ));
        }
    }
    None
}

fn terrain_ground_texture(
    library: &treovl_core::engine::project::AssetLibrary,
    game_root: Option<&std::path::Path>,
    palette_name: Option<&str>,
) -> Option<AtlasTexture> {
    terrain_palette_texture(library, game_root, palette_name, "Base Diffuse")
}

/// Compose the four B1..B4 cliff diffuse textures into a 2x2 atlas for the
/// GPU bake. Textures are resampled to a common size when the set stores
/// different resolutions.
fn terrain_side_atlas(
    library: &treovl_core::engine::project::AssetLibrary,
    game_root: Option<&std::path::Path>,
    palette_name: Option<&str>,
) -> Option<(u32, u32, Vec<u8>)> {
    let roles = [
        "Cliff B1 Diffuse",
        "Cliff B2 Diffuse",
        "Cliff B3 Diffuse",
        "Cliff B4 Diffuse",
    ];
    // A missing side is authored as a black texture in several palettes; keep
    // the other three working instead of dropping the whole side atlas.
    let sides: Vec<_> = roles
        .iter()
        .map(|role| {
            terrain_palette_texture(library, game_root, palette_name, role).unwrap_or_else(|| {
                (
                    role.to_string(),
                    std::sync::Arc::new((1u32, 1u32, vec![0u8, 0, 0, 255])),
                )
            })
        })
        .collect();
    let tile = sides
        .iter()
        .map(|(_, tex)| tex.0.min(tex.1).max(1))
        .max()
        .unwrap_or(1)
        .min(512);
    let mut out = vec![0u8; (tile * 2) as usize * (tile * 2) as usize * 4];
    for (slot, (_, tex)) in sides.iter().enumerate() {
        let (w, h, rgba) = (&tex.0, &tex.1, &tex.2);
        let ox = (slot % 2) as u32 * tile;
        let oy = (slot / 2) as u32 * tile;
        for y in 0..tile {
            for x in 0..tile {
                let sx = (x * w / tile) as usize;
                let sy = (y * h / tile) as usize;
                let src = (sy * *w as usize + sx) * 4;
                let dst = (((oy + y) * tile * 2) + ox + x) as usize * 4;
                for c in 0..4 {
                    out[dst + c] = *rgba.get(src + c).unwrap_or(&0);
                }
            }
        }
    }
    Some((tile * 2, tile * 2, out))
}

/// Pack terrain vertex colours into the GPU bake input: main tile (0..15),
/// soil blend (0..15), legacy cliff tile (0..15), side index (24..25),
/// cover variant (28..30) and the authored ground bit (31).
fn pack_terrain_tiles(
    geom: &treovl_core::engine::assets::world::terrain::TerrainGeometry,
    soil_mask: &[u8],
) -> Vec<u32> {
    geom.colors
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let main = (c[0] * 15.0).round() as u32 & 15;
            // OMP cell byte 1 bit 1 is authored ground. A clear bit is a cliff
            // face and must sample a B1..B4 side texture, not an empty atlas
            // cell. Field 0x25 only tunes the ground/soil transition.
            let ground = geom
                .cell_flags
                .get(i)
                .is_some_and(|flags| flags & 0x02 != 0);
            let mask = soil_mask
                .get(i)
                .copied()
                .unwrap_or_else(|| ((c[1] * 15.0).round() as u32 & 15) as u8)
                as u32
                & 15;
            let blend = if ground { mask } else { 15 };
            let cliff = (c[2] * 15.0).round() as u32 & 15;
            let weights = geom.side_weights.get(i).copied().unwrap_or(3) as u32;
            // side_index is the winning slot, not its weight.
            let mut best = weights & 3;
            let mut side_index = 0u32;
            for slot in 1..4 {
                let w = (weights >> (slot * 2)) & 3;
                if w > best {
                    best = w;
                    side_index = slot as u32;
                }
            }
            let cover = ((c[1] * 15.0).round() as u32 & 15) & 7;
            main | (blend << 8)
                | (cliff << 16)
                | (side_index << 24)
                | (cover << 28)
                | (u32::from(ground) << 31)
        })
        .collect()
}
fn terrain_part(
    omp_bytes: &[u8],
    library: &treovl_core::engine::project::AssetLibrary,
    game_root: Option<&std::path::Path>,
    palette_name: Option<&str>,
    environment: Option<&crate::scene::LevelEnvironment>,
) -> Option<(
    crate::scene::LevelPart,
    crate::state::TerrainSource,
    Vec<crate::scene::LevelPart>,
)> {
    use treovl_core::engine::assets::parse_chunk_elements;
    use treovl_core::engine::assets::world::map::find_omp_master_table_offset;
    use treovl_core::engine::assets::world::terrain::parse_terrain_geometry;
    use treovl_core::engine::math::{Vector2, Vector3, Vector4};
    use treovl_core::engine::project::types::RenderSubmesh;

    let offset = find_omp_master_table_offset(omp_bytes);
    let (_, elements) = parse_chunk_elements(&omp_bytes[offset..]).ok()?;
    let (_, terrain) = elements.iter().find(|(id, _)| *id == 20)?;
    let geom = parse_terrain_geometry(terrain).ok()?;
    let mut normals = vec![[0.0f32; 3]; geom.positions.len()];
    for tri in geom.indices.as_chunks::<3>().0 {
        let (Some(&a), Some(&b), Some(&c)) = (
            geom.positions.get(tri[0] as usize),
            geom.positions.get(tri[1] as usize),
            geom.positions.get(tri[2] as usize),
        ) else {
            continue;
        };
        let ux = b[0] - a[0];
        let uy = b[1] - a[1];
        let uz = b[2] - a[2];
        let vx = c[0] - a[0];
        let vy = c[1] - a[1];
        let vz = c[2] - a[2];
        let n = [uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx];
        for idx in tri {
            if let Some(out) = normals.get_mut(*idx as usize) {
                out[0] += n[0];
                out[1] += n[1];
                out[2] += n[2];
            }
        }
    }
    let count = geom.positions.len();
    let ground = terrain_ground_texture(library, game_root, palette_name);
    if let Some((file, tex)) = ground.as_ref() {
        level_log(&format!("TERRAIN_GROUND_FILE {file} {}x{}", tex.0, tex.1));
    } else {
        level_log(&format!("TERRAIN_GROUND_MISS palette={palette_name:?}"));
    }
    // OMP terrain field 0x25 stores a 4-bit value per grid vertex. It is a
    // strong candidate for the lightmap that `ps_PrimarySoil` samples from
    // Texels1; unpack it to RGBA so the GPU can bind it as a normal texture.
    let (lightmap, soil_mask) = parse_chunk_elements(terrain)
        .ok()
        .and_then(|(_, inner)| {
            let (_, data) = inner.iter().find(|(id, _)| *id == 0x25)?;
            let w = geom.width as u32;
            let h = geom.height as u32;
            let needed = (w as usize) * (h as usize) / 2;
            if data.len() < needed {
                return None;
            }
            // Native 4-bit values, one per grid vertex: the bake uses these as
            // the main/cliff blend weight.
            let soil_mask: Vec<u8> = (0..(w as usize) * (h as usize))
                .map(|i| {
                    let byte = data[i / 2];
                    if i % 2 == 0 { byte >> 4 } else { byte & 0x0F }
                })
                .collect();
            // Native data is 4 bits per grid vertex; upsample 4x with bilinear
            // interpolation so close-up terrain is not limited to one texel per
            // 2 world units.
            let nibble = |x: usize, y: usize| -> u8 {
                let xx = x.min(w as usize - 1);
                let yy = y.min(h as usize - 1);
                let byte = data[yy * (w as usize / 2) + xx / 2];
                if xx.is_multiple_of(2) {
                    byte >> 4
                } else {
                    byte & 0x0F
                }
            };
            let scale = 4usize;
            let ow = w as usize * scale;
            let oh = h as usize * scale;
            let mut rgba = vec![0u8; ow * oh * 4];
            for oy in 0..oh {
                let sy = (oy as f32 + 0.5) / scale as f32 - 0.5;
                let y0 = sy.floor() as i32;
                let ty = sy - y0 as f32;
                for ox in 0..ow {
                    let sx = (ox as f32 + 0.5) / scale as f32 - 0.5;
                    let x0 = sx.floor() as i32;
                    let tx = sx - x0 as f32;
                    let x0 = x0.max(0) as usize;
                    let y0 = y0.max(0) as usize;
                    let a = nibble(x0, y0) as f32;
                    let b = nibble(x0 + 1, y0) as f32;
                    let c = nibble(x0, y0 + 1) as f32;
                    let d = nibble(x0 + 1, y0 + 1) as f32;
                    let value = ((a * (1.0 - tx) + b * tx) * (1.0 - ty)
                        + (c * (1.0 - tx) + d * tx) * ty)
                        .round()
                        .clamp(0.0, 15.0) as u8
                        * 17;
                    let i = (oy * ow + ox) * 4;
                    rgba[i] = value;
                    rgba[i + 1] = value;
                    rgba[i + 2] = value;
                    rgba[i + 3] = 255;
                }
            }
            Some(((ow as u32, oh as u32, rgba), soil_mask))
        })
        .map(|((w, h, rgba), mask)| (Some(std::sync::Arc::new((w, h, rgba))), mask))
        .unwrap_or((None, Vec::new()));
    if !soil_mask.is_empty() {
        level_log(&format!("TERRAIN_SOIL_MASK vertices={}", soil_mask.len()));
    }
    if let Some(lm) = lightmap.as_ref() {
        level_log(&format!(
            "TERRAIN_LIGHTMAP {}x{} bytes={}",
            lm.0,
            lm.1,
            lm.2.len()
        ));
    } else {
        level_log("TERRAIN_LIGHTMAP_MISS");
    }
    // The tile lookup is baked on the GPU from these packed indices; no CPU
    // pixels are produced here. A missing base diffuse must not remove the
    // whole heightfield: bind a neutral 1x1 atlas instead so terrain stays
    // visible with its authored shape and lightmap.
    let atlas = ground
        .as_ref()
        .map(|(_, tex)| tex.clone())
        .unwrap_or_else(|| std::sync::Arc::new((1u32, 1u32, vec![128u8, 128, 128, 255])));
    let source = crate::state::TerrainSource {
        grid_w: geom.width as u32,
        grid_h: geom.height as u32,
        tiles: pack_terrain_tiles(&geom, &soil_mask),
        atlas,
        lightmap: lightmap.clone(),
        side_atlas: terrain_side_atlas(library, game_root, palette_name).map(std::sync::Arc::new),
    };
    level_log(&format!(
        "TERRAIN_GPU_SOURCE {}x{} tiles={}",
        source.grid_w,
        source.grid_h,
        source.tiles.len()
    ));
    let uvs: Vec<Vector2> = (0..geom.height)
        .flat_map(|y| {
            (0..geom.width).map(move |x| Vector2 {
                x: x as f32 / geom.width.saturating_sub(1).max(1) as f32,
                y: y as f32 / geom.height.saturating_sub(1).max(1) as f32,
            })
        })
        .collect();
    let tangents: Vec<Vector4> = vec![
        Vector4 {
            x: 1.0,
            y: 0.0,
            z: 0.0,
            w: 1.0,
        };
        count
    ];
    // Terrain geometry is already Y-up (x/z horizontal, y = elevation 12..27).
    let rest_positions = geom
        .positions
        .iter()
        .map(|p| Vector3 {
            x: p[0],
            y: p[1],
            z: p[2],
        })
        .collect();
    let rest_normals = normals
        .iter()
        .map(|n| {
            let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            if len > 1e-6 {
                Vector3 {
                    x: n[0] / len,
                    y: n[1] / len,
                    z: n[2] / len,
                }
            } else {
                Vector3 {
                    x: 0.0,
                    y: 1.0,
                    z: 0.0,
                }
            }
        })
        .collect();
    let mut bounds = [geom.min_pos, geom.max_pos];
    // Same fixed correction as placed objects.
    let correction = glam::Mat4::from_rotation_x((-90.0f32).to_radians());
    let mut positions: Vec<Vector3> = rest_positions;
    let mut norm_out: Vec<Vector3> = rest_normals;
    for p in &mut positions {
        let v = correction.transform_point3(glam::Vec3::new(p.x, p.y, p.z));
        *p = Vector3 {
            x: v.x,
            y: v.y,
            z: v.z,
        };
    }
    for n in &mut norm_out {
        let v = correction.transform_vector3(glam::Vec3::new(n.x, n.y, n.z));
        *n = Vector3 {
            x: v.x,
            y: v.y,
            z: v.z,
        };
    }
    if correction != glam::Mat4::IDENTITY {
        let mut min = [f32::INFINITY; 3];
        let mut max = [f32::NEG_INFINITY; 3];
        for p in &positions {
            let a = [p.x, p.y, p.z];
            for k in 0..3 {
                min[k] = min[k].min(a[k]);
                max[k] = max[k].max(a[k]);
            }
        }
        bounds = [min, max];
    }
    let rest_positions = positions;
    let rest_normals = norm_out;
    let basins = if geom.has_water_level {
        Vec::new()
    } else {
        geom.water_basins()
    };
    // Interpolated per-cell data for the screen-space atlas lookup:
    // x main tile, y cliff tile, z side slot, w ground flag.
    let side_index = |weights: u8| -> u8 {
        let mut best = weights & 3;
        let mut slot = 0u8;
        for s in 1..4u8 {
            let weight = (weights >> (s * 2)) & 3;
            if weight > best {
                best = weight;
                slot = s;
            }
        }
        slot
    };
    let cell_weights: Vec<Vector4> = (0..count)
        .map(|index| Vector4 {
            x: (geom.colors[index][0] * 15.0).round(),
            y: 0.0,
            z: side_index(geom.side_weights[index]) as f32,
            w: if geom.cell_flags[index] & 2 != 0 {
                1.0
            } else {
                0.0
            },
        })
        .collect();
    let mesh = RenderSubmesh {
        name: "Terrain".into(),
        rest_positions,
        rest_normals,
        rest_tangents: tangents,
        joints: vec![[0; 4]; count],
        weights: cell_weights,
        bones: Vec::new(),
        indices: geom.indices,
        uvs,
        // The GPU bake owns the terrain diffuse; no CPU texture upload here.
        texture: None,
        normal_texture: None,
        mask_texture: None,
        has_skin_data: false,
        is_terrain: true,
        stride: 24,
        attribute_names: vec!["Position".into(), "Normal".into()],
        palette_names: Vec::new(),
        aux_block_ids: Vec::new(),
        auxiliary_matrix_count: 0,
        deform_centers: Vec::new(),
        colors: Vec::new(),
        alpha_mode: Default::default(),
    };
    let mut part = crate::scene::LevelPart::new("Terrain".into(), mesh, bounds, 0);
    part.detail = match ground.as_ref() {
        Some((file, _)) => format!("Heightfield | ground: {file}"),
        None => "Heightfield | no ground texture".into(),
    };

    // Water surfaces, drawn with the blended mesh pipeline in the
    // environment's water colour: the stored water level when the map has one,
    // otherwise the basins read out of the grid (a documented heuristic).
    let water_colour = environment
        .and_then(|environment| environment.water)
        .map(|water| water.color)
        .unwrap_or([0.18, 0.32, 0.42, 0.55]);
    let mut waters = Vec::new();
    if geom.has_water_level {
        if geom.positions.iter().any(|p| p[1] < geom.water_level) {
            waters.push(water_part(
                0.0,
                0.0,
                geom.width.saturating_sub(1) as f32,
                geom.height.saturating_sub(1) as f32,
                geom.water_level,
                water_colour,
            ));
        }
    } else {
        for basin in basins.into_iter().take(8) {
            waters.push(water_part(
                basin.min_x as f32,
                basin.min_z as f32,
                basin.max_x as f32,
                basin.max_z as f32,
                // the surface sits one grid step above the bed
                basin.level + 1.0 / 32.0,
                water_colour,
            ));
        }
    }
    Some((part, source, waters))
}

/// A flat, translucent water quad over `x0..x1` by `z0..z1` at `level`, in the
/// raw Y-up OMP basis with the editor's display correction applied.
fn water_part(
    x0: f32,
    z0: f32,
    x1: f32,
    z1: f32,
    level: f32,
    colour: [f32; 4],
) -> crate::scene::LevelPart {
    use treovl_core::engine::math::{Vector2, Vector3, Vector4};
    use treovl_core::engine::project::types::RenderSubmesh;

    let corners = [
        [x0, level, z0],
        [x1, level, z0],
        [x0, level, z1],
        [x1, level, z1],
    ];
    let correction = glam::Mat4::from_rotation_x((-90.0f32).to_radians());
    let positions: Vec<Vector3> = corners
        .iter()
        .map(|corner| {
            let v = correction.transform_point3(glam::Vec3::from_array(*corner));
            Vector3 {
                x: v.x,
                y: v.y,
                z: v.z,
            }
        })
        .collect();
    let n = correction.transform_vector3(glam::Vec3::Y);
    let normal = Vector3 {
        x: n.x,
        y: n.y,
        z: n.z,
    };
    let rgba: Vec<u8> = colour
        .iter()
        .map(|channel| (channel.clamp(0.0, 1.0) * 255.0) as u8)
        .collect();
    // One ripple repeat every four world units, like the terrain ground span.
    let repeats = ((x1 - x0).max(1.0) / 4.0, (z1 - z0).max(1.0) / 4.0);
    let mesh = RenderSubmesh {
        name: "Water".into(),
        rest_positions: positions,
        rest_normals: vec![normal; 4],
        rest_tangents: vec![
            Vector4 {
                x: 1.0,
                y: 0.0,
                z: 0.0,
                w: 1.0,
            };
            4
        ],
        joints: vec![[0; 4]; 4],
        weights: vec![
            Vector4 {
                x: 0.0,
                y: 0.0,
                z: 0.0,
                w: 0.0,
            };
            4
        ],
        bones: Vec::new(),
        indices: vec![0, 1, 2, 1, 3, 2],
        uvs: vec![
            Vector2 { x: 0.0, y: 0.0 },
            Vector2 {
                x: repeats.0,
                y: 0.0,
            },
            Vector2 {
                x: 0.0,
                y: repeats.1,
            },
            Vector2 {
                x: repeats.0,
                y: repeats.1,
            },
        ],
        texture: Some(std::sync::Arc::new((1, 1, rgba))),
        normal_texture: None,
        mask_texture: None,
        has_skin_data: false,
        is_terrain: false,
        stride: 32,
        attribute_names: vec!["Position".into(), "Normal".into(), "Uv".into()],
        palette_names: Vec::new(),
        aux_block_ids: Vec::new(),
        auxiliary_matrix_count: 0,
        deform_centers: Vec::new(),
        colors: Vec::new(),
        alpha_mode: Default::default(),
    };
    let bounds = submesh_bounds(&mesh);
    let mut water = crate::scene::LevelPart::new("Water".into(), mesh, bounds, 0);
    water.detail = format!("Water | level {level:.2}");
    water.blend = true;
    water.water = true;
    water
}

pub(crate) fn level_log(text: &str) {
    let path = crate::logs::level_log_file();
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        use std::io::Write;
        let seconds = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let _ = writeln!(file, "{seconds} {text}");
        let _ = file.flush();
    }
}

mod app_impl;
