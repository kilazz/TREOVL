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
    let text = treovl_base::data::load_data(
        "marker_visuals.json",
        include_str!("../../assets/marker_visuals.json"),
    );
    Box::leak(Box::new(
        serde_json::from_str(&text).expect("marker_visuals.json must be valid"),
    ))
});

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
        stride: 32,
        attribute_names: vec!["Position".into(), "Normal".into(), "Uv".into()],
        palette_names: Vec::new(),
        aux_block_ids: Vec::new(),
        auxiliary_matrix_count: 0,
        deform_centers: Vec::new(),
    };
    bake_level_transform(&mut mesh, inst);
    let bounds = submesh_bounds(&mesh);
    crate::scene::LevelPart::new(
        format!("locator:{} [{display}]", inst.name),
        mesh,
        bounds,
        0,
    )
}

/// Turn a VFX template into small coloured quads, one per parsed emitter.
/// This is a lightweight stand-in for the game's particle system: emitter
/// count, size and colour come from the real VFX data, not from a guess.
fn vfx_parts(
    inst: &treovl_core::engine::assets::world::map::MapInstance,
    path: &std::path::Path,
    label: &str,
) -> Vec<crate::scene::LevelPart> {
    use std::sync::Arc;
    use treovl_core::engine::assets::vfx::export_vfx_to_json;
    use treovl_core::engine::math::{Vector2, Vector3, Vector4};
    use treovl_core::engine::project::types::RenderSubmesh;

    let Ok(bytes) = std::fs::read(path) else {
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
            stride: 32,
            attribute_names: vec!["Position".into(), "Normal".into(), "Uv".into()],
            palette_names: Vec::new(),
            aux_block_ids: Vec::new(),
            auxiliary_matrix_count: 0,
            deform_centers: Vec::new(),
        };
        let bounds = submesh_bounds(&mesh);
        let mut part =
            crate::scene::LevelPart::new(format!("vfx:{label}/emitter{index}"), mesh, bounds, 0);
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

/// Decode the terrain chunk of an OMP into a renderable submesh.
fn terrain_part(omp_bytes: &[u8]) -> Option<crate::scene::LevelPart> {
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
    let a = crate::state::tuning::world();
    let correction = glam::Mat4::from_euler(
        glam::EulerRot::XYZ,
        a[0].to_radians(),
        a[1].to_radians(),
        a[2].to_radians(),
    );
    let o = crate::state::tuning::world_offset();
    let offset = glam::Vec3::new(o[0], o[1], o[2]);
    let mut positions: Vec<Vector3> = rest_positions;
    let mut norm_out: Vec<Vector3> = rest_normals;
    for p in &mut positions {
        let v = correction.transform_point3(glam::Vec3::new(p.x, p.y, p.z)) + offset;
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
    if correction != glam::Mat4::IDENTITY || offset.length_squared() > 0.0 {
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
    let mesh = RenderSubmesh {
        name: "Terrain".into(),
        rest_positions,
        rest_normals,
        rest_tangents: vec![
            Vector4 {
                x: 1.0,
                y: 0.0,
                z: 0.0,
                w: 1.0,
            };
            count
        ],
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
        indices: geom.indices,
        uvs: vec![Vector2 { x: 0.0, y: 0.0 }; count],
        texture: None,
        normal_texture: None,
        mask_texture: None,
        has_skin_data: false,
        stride: 24,
        attribute_names: vec!["Position".into(), "Normal".into()],
        palette_names: Vec::new(),
        aux_block_ids: Vec::new(),
        auxiliary_matrix_count: 0,
        deform_centers: Vec::new(),
    };
    let mut part = crate::scene::LevelPart::new("Terrain".into(), mesh, bounds, 0);
    part.bounds_are_world = true;
    Some(part)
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

impl App {
    pub(crate) fn handle_level_action(&mut self, action: GuiAction) {
        // A panic while parsing/assembling a level must not take the whole
        // editor down. Log the stage reached so the crash is reproducible.
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            self.handle_level_action_inner(action);
        }));
        if let Err(payload) = outcome {
            let text = if let Some(s) = payload.downcast_ref::<&str>() {
                (*s).to_string()
            } else if let Some(s) = payload.downcast_ref::<String>() {
                s.clone()
            } else {
                "unknown panic".to_string()
            };
            level_log(&format!("PANIC: {text}"));
            self.log(format!(
                "[!] Level load panicked: {text} (see treovl_level_load.log next to TREOVL-ImGui.exe)"
            ));
        }
    }

    fn handle_level_action_inner(&mut self, action: GuiAction) {
        match action {
            GuiAction::LoadLevel { path } => {
                use treovl_core::engine::assets::world::map::{
                    extract_map_instances, parse_omp_dependencies,
                };
                use treovl_core::engine::project::load_mesh_with_smart_texture;
                use treovl_core::engine::project::normalize_asset_tag;
                level_log("=== OMP OPEN ===");
                level_log(&format!("START {}", path.display()));
                self.loaded_level = Some(path.clone());
                let Ok(bytes) = std::fs::read(&path) else {
                    self.log("[!] Cannot read level file");
                    level_log("FAIL read level file");
                    return;
                };
                let waypoints: Vec<[f32; 3]> =
                    treovl_core::engine::assets::world::map::parse_omp_map(&bytes)
                        .map(|m| {
                            m.waypoints
                                .iter()
                                .map(|w| [w.position.x, w.position.y, w.position.z])
                                .collect()
                        })
                        .unwrap_or_default();
                let (cutscenes, quests) = {
                    use treovl_core::engine::assets::world::map::{
                        extract_all_cutscenes, extract_quest_logic,
                    };
                    (extract_all_cutscenes(&bytes), extract_quest_logic(&bytes))
                };
                let logic_counts = (cutscenes.len(), quests.len());
                let clip_bindings =
                    treovl_core::engine::assets::world::map::collect_actor_clip_bindings(
                        &cutscenes,
                    );
                self.level_logic = Some(crate::state::LevelLogic { cutscenes, quests });
                let waypoint_count = waypoints.len();
                let instances = match extract_map_instances(&bytes) {
                    Ok(v) => v,
                    Err(e) => {
                        self.log(format!("[!] Level parse failed: {e}"));
                        return;
                    }
                };
                let mut lights: Vec<[f32; 3]> = instances
                    .iter()
                    .filter(|i| {
                        let s = format!("{} {}", i.name, i.category).to_ascii_lowercase();
                        s.contains("lightmarker") || s.contains("light")
                    })
                    .map(|i| i.position)
                    .collect();
                let light_count = lights.len();
                level_log(&format!(
                    "PARSED instances={} waypoints={} cutscenes={} quests={}",
                    instances.len(),
                    waypoint_count,
                    logic_counts.0,
                    logic_counts.1
                ));
                // A level next to `Resources` can build the whole-game index
                // automatically, so the first Load Level works without a scan.
                if self.asset_library.assets.is_empty() {
                    let parent = path.parent().unwrap_or(std::path::Path::new("."));
                    let game_dir = parent.parent().unwrap_or(parent);
                    if game_dir.is_dir() {
                        self.perform_action(GuiAction::ScanAssetLibrary {
                            root: game_dir.to_path_buf(),
                        });
                    }
                }
                // Without the referenced RPKs most instances cannot resolve a
                // mesh. Unpack them once into a per-map cache and index chunks
                // before trying to build the parts.
                if self.level_chunk_index.is_empty() {
                    let stem = path
                        .file_stem()
                        .map(|s| s.to_string_lossy().into_owned())
                        .unwrap_or_else(|| "level".into());
                    let out_root = self
                        .project_dir
                        .as_ref()
                        .map(|p| p.join("level_deps").join(&stem))
                        .unwrap_or_else(|| {
                            path.parent()
                                .unwrap_or(std::path::Path::new("."))
                                .join("level_deps")
                                .join(&stem)
                        });
                    let already_unpacked =
                        std::fs::read_dir(&out_root).ok().is_some_and(|entries| {
                            entries
                                .flatten()
                                .any(|e| e.path().join("named_map.json").is_file())
                        });
                    if !already_unpacked {
                        self.log("[*] Auto-unpacking level dependencies...");
                        self.unpack_deps_into(&path, &out_root);
                    }
                }
                level_log(&format!(
                    "LIBRARY assets={} characters={} deps_chunks={}",
                    self.asset_library.assets.len(),
                    self.asset_library.characters.len(),
                    self.level_chunk_index.len()
                ));
                // Field 11 of an OMP marker encodes (dependency index << 6) and
                // an object index in that dependency RPK. The core follows the
                // OBJ template to its MESH identity key.
                let dependencies = parse_omp_dependencies(&bytes);
                let template_lookup = self
                    .asset_library
                    .build_object_template_index(&dependencies);
                let template_labels = self
                    .asset_library
                    .build_object_template_labels(&dependencies);
                let template_kinds = self
                    .asset_library
                    .build_object_template_kinds(&dependencies);
                let template_asset_paths = self
                    .asset_library
                    .build_object_template_asset_paths(&dependencies);
                for inst in &instances {
                    if inst
                        .template_ref
                        .and_then(|key| template_kinds.get(&key))
                        .is_some_and(|kind| kind == "Light")
                        && lights.len() < 8
                    {
                        lights.push(inst.position);
                    }
                }
                level_log(&format!(
                    "TEMPLATES meshes={} labels={} kinds={} lights={}",
                    template_lookup.len(),
                    template_labels.len(),
                    template_kinds.len(),
                    lights.len().min(8)
                ));
                // Fields 22/23 are not a global pool table, but within one map
                // a tag that always resolves to the same template mesh can be
                // used as a local fallback for otherwise unresolved markers.
                let mut tag_votes: std::collections::HashMap<
                    u32,
                    std::collections::HashMap<PathBuf, usize>,
                > = std::collections::HashMap::new();
                for inst in &instances {
                    let Some((dep, object)) = inst.template_ref else {
                        continue;
                    };
                    let Some(path) = template_lookup.get(&(dep, object)) else {
                        continue;
                    };
                    for tag in [inst.tag22, inst.tag23].into_iter().flatten() {
                        *tag_votes
                            .entry(tag)
                            .or_default()
                            .entry(path.clone())
                            .or_default() += 1;
                    }
                }
                let tag_lookup: std::collections::HashMap<u32, PathBuf> = tag_votes
                    .into_iter()
                    .filter_map(|(tag, votes)| {
                        (votes.len() == 1).then(|| (tag, votes.into_keys().next().unwrap()))
                    })
                    .collect();
                let heur_enabled = std::env::var("TREOVL_DISABLE_HEURISTICS").is_err();
                level_log(&format!(
                    "TAG_FALLBACK {} enabled={heur_enabled}",
                    tag_lookup.len()
                ));
                // Entity-link inheritance: fields 22/23 are typed link IDs.
                // A marker without its own mesh can inherit one from a linked
                // entity that has one, keyed by entity id.
                let mut id_to_mesh: std::collections::HashMap<u32, PathBuf> =
                    std::collections::HashMap::new();
                for inst in &instances {
                    let path = self
                        .asset_library
                        .resolve(&inst.mesh_ref, inst.mesh_ref_ids)
                        .map(|a| a.chunk_path.clone())
                        .or_else(|| {
                            inst.template_ref
                                .and_then(|(d, o)| template_lookup.get(&(d, o)).cloned())
                        });
                    if let Some(path) = path {
                        id_to_mesh.entry(inst.id).or_insert(path);
                    }
                }
                level_log(&format!("ENTITY_LINKS {}", id_to_mesh.len()));
                level_log(&format!("BUILD parts from {} instances", instances.len()));
                let mut parts = Vec::new();
                let terrain_loaded = terrain_part(&bytes).is_some_and(|part| {
                    parts.push(part);
                    true
                });
                level_log(&format!("TERRAIN {terrain_loaded}"));
                let mut processed = 0usize;
                let mut missing = 0usize;
                let mut placeholders = 0usize;
                let mut templates = 0usize;
                let mut vfx_parts_count = 0usize;
                let mut tag_fallbacks = 0usize;
                let mut entity_links = 0usize;
                let mut actors_assembled = 0usize;
                let mut actor_parts = 0usize;
                let mut animated_parts = 0usize;
                let mut missing_details: Vec<String> = Vec::new();
                for inst in &instances {
                    processed += 1;
                    let template_label = inst
                        .template_ref
                        .and_then(|key| template_labels.get(&key))
                        .map(String::as_str);
                    let template_kind = inst
                        .template_ref
                        .and_then(|key| template_kinds.get(&key))
                        .map(String::as_str);
                    if processed.is_multiple_of(50) {
                        level_log(&format!(
                            "PROGRESS {processed}/{} parts={}",
                            instances.len(),
                            parts.len()
                        ));
                    }
                    let key = normalize_asset_tag(&inst.mesh_ref);
                    let resource = self.resources.iter().find(|r| {
                        if !r.kind_name.to_lowercase().contains("mesh") {
                            return false;
                        }
                        let name_match = normalize_asset_tag(
                            r.display_name.split('.').next().unwrap_or(&r.display_name),
                        ) == key;
                        if name_match {
                            return true;
                        }
                        if let (Some(ids), Some((chunk_idx, chunk_id))) =
                            (inst.mesh_ref_ids, chunk_numbers(&r.path))
                        {
                            return ids.contains(&chunk_idx) || ids.contains(&chunk_id);
                        }
                        false
                    });
                    // The whole-game library is the primary resolver: an OMP
                    // instance can point at any archive, not just the open one.
                    let mut resolved_path: Option<PathBuf> = self
                        .asset_library
                        .resolve(&inst.mesh_ref, inst.mesh_ref_ids)
                        .map(|asset| asset.chunk_path.clone());
                    if resolved_path.is_none()
                        && let Some(ids) = inst.mesh_ref_ids
                    {
                        for id in ids {
                            if let Some(path) = self.level_chunk_index.get(&id) {
                                resolved_path = Some(path.clone());
                                break;
                            }
                        }
                    }
                    let (mesh_bytes, stem) = if let Some(path) = resolved_path {
                        match std::fs::read(&path) {
                            Ok(b) => (
                                b,
                                path.file_stem()
                                    .map(|s| s.to_string_lossy().into_owned())
                                    .unwrap_or_else(|| inst.mesh_ref.clone()),
                            ),
                            Err(_) => {
                                missing += 1;
                                placeholders += 1;
                                parts.push(marker_placeholder(inst, template_label, template_kind));
                                if true {
                                    missing_details
                                        .push(format!("{} [{}]", inst.name, inst.mesh_ref));
                                }
                                continue;
                            }
                        }
                    } else if let Some(r) = resource {
                        match std::fs::read(&r.path) {
                            Ok(b) => (
                                b,
                                r.display_name
                                    .split('.')
                                    .next()
                                    .unwrap_or(&r.display_name)
                                    .to_owned(),
                            ),
                            Err(_) => {
                                missing += 1;
                                placeholders += 1;
                                parts.push(marker_placeholder(inst, template_label, template_kind));
                                if true {
                                    missing_details
                                        .push(format!("{} [{}]", inst.name, inst.mesh_ref));
                                }
                                continue;
                            }
                        }
                    } else if let Some((dep, object)) = inst.template_ref
                        && let Some(path) = template_lookup.get(&(dep, object))
                    {
                        match std::fs::read(path) {
                            Ok(b) => {
                                templates += 1;
                                (
                                    b,
                                    path.file_stem()
                                        .map(|s| s.to_string_lossy().into_owned())
                                        .unwrap_or_else(|| inst.mesh_ref.clone()),
                                )
                            }
                            Err(_) => {
                                missing += 1;
                                placeholders += 1;
                                parts.push(marker_placeholder(inst, template_label, template_kind));
                                continue;
                            }
                        }
                    } else if heur_enabled
                        && let Some(tag) = inst.tag22.or(inst.tag23)
                        && let Some(path) = tag_lookup.get(&tag)
                    {
                        match std::fs::read(path) {
                            Ok(b) => {
                                tag_fallbacks += 1;
                                (
                                    b,
                                    path.file_stem()
                                        .map(|s| s.to_string_lossy().into_owned())
                                        .unwrap_or_else(|| inst.mesh_ref.clone()),
                                )
                            }
                            Err(_) => {
                                placeholders += 1;
                                parts.push(marker_placeholder(inst, template_label, template_kind));
                                continue;
                            }
                        }
                    } else if heur_enabled
                        && let Some(path) = inst
                            .tag22
                            .and_then(|tag| id_to_mesh.get(&tag))
                            .or_else(|| inst.tag23.and_then(|tag| id_to_mesh.get(&tag)))
                    {
                        match std::fs::read(path) {
                            Ok(b) => {
                                entity_links += 1;
                                (
                                    b,
                                    path.file_stem()
                                        .map(|s| s.to_string_lossy().into_owned())
                                        .unwrap_or_else(|| inst.mesh_ref.clone()),
                                )
                            }
                            Err(_) => {
                                placeholders += 1;
                                parts.push(marker_placeholder(inst, template_label, template_kind));
                                continue;
                            }
                        }
                    } else if template_kind == Some("Vfx")
                        && let Some((dep, object)) = inst.template_ref
                        && let Some(path) = template_asset_paths.get(&(dep, object))
                    {
                        let emitted = vfx_parts(inst, path, template_label.unwrap_or("vfx"));
                        if emitted.is_empty() {
                            placeholders += 1;
                            parts.push(marker_placeholder(inst, template_label, template_kind));
                        } else {
                            vfx_parts_count += emitted.len();
                            parts.extend(emitted);
                        }
                        continue;
                    } else {
                        let assembled =
                            assemble_actor_parts(self, inst, &mut animated_parts, &clip_bindings);
                        if !assembled.is_empty() {
                            actors_assembled += 1;
                            actor_parts += assembled.len();
                            parts.extend(assembled);
                            continue;
                        }
                        missing += 1;
                        placeholders += 1;
                        parts.push(marker_placeholder(inst, template_label, template_kind));
                        if true {
                            missing_details.push(format!(
                                "{} [{}] cat={} group={:?} ids={:?}",
                                inst.name,
                                inst.mesh_ref,
                                inst.category,
                                inst.group_name,
                                inst.mesh_ref_ids
                            ));
                        }
                        continue;
                    };
                    let Some(mut mesh) = load_mesh_with_smart_texture(
                        &mesh_bytes,
                        &stem,
                        self.project_dir.as_deref(),
                    ) else {
                        missing += 1;
                        placeholders += 1;
                        parts.push(marker_placeholder(inst, template_label, template_kind));
                        if true {
                            missing_details.push(format!("{} [{}]", inst.name, inst.mesh_ref));
                        }
                        continue;
                    };
                    bake_level_transform(&mut mesh, inst);
                    let material_key =
                        treovl_core::engine::project::normalize_asset_tag(&inst.mesh_ref);
                    let material_id = self
                        .material_table
                        .iter()
                        .position(|m| {
                            let n = treovl_core::engine::project::normalize_asset_tag(m);
                            material_key.contains(&n) || n.contains(&material_key)
                        })
                        .unwrap_or(0);
                    let bounds = submesh_bounds(&mesh);
                    parts.push(crate::scene::LevelPart::new(
                        inst.name.clone(),
                        mesh,
                        bounds,
                        material_id,
                    ));
                }
                let count = parts.len();
                level_log(&format!(
                    "DONE parts={count} missing={missing} templates={templates} tag_fallback={tag_fallbacks} entity_links={entity_links} vfx={vfx_parts_count} locators={placeholders} actors={actors_assembled} posed={animated_parts}"
                ));
                if !missing_details.is_empty() {
                    level_log(&format!("MISSING_DETAILS {}", missing_details.join(" | ")));
                }
                if let Ok(pkg) = treovl_core::engine::assets::world::map::parse_omp_package(&bytes)
                {
                    level_log(&format!(
                        "OMP_FULL map={} size={}x{} header={} type={} root_chunk={} spawner_count={} waypoint_count={} dependencies={} cutscenes={} quests={} raw_bytes={}",
                        pkg.manifest.map_name,
                        pkg.header.map_width,
                        pkg.header.map_height,
                        pkg.header.header_size,
                        pkg.header.type_id_hex,
                        pkg.header.root_chunk_id,
                        pkg.manifest.spawner_count,
                        pkg.manifest.waypoint_count,
                        pkg.manifest.dependency_count,
                        pkg.manifest.cutscene_count,
                        pkg.manifest.extracted_script_count,
                        pkg.raw_payload.len(),
                    ));
                    let env = &pkg.environment;
                    level_log(&format!(
                        "ENV terrain_textures={:?} day={:?} night={:?} preset={:?} dependency_table={}",
                        env.terrain_textures,
                        env.day_preset,
                        env.night_preset,
                        env.global_preset,
                        env.dependency_table.len()
                    ));
                    for dep in &pkg.dependencies {
                        level_log(&format!(
                            "DEPENDENCY index={} name={} rpk={}",
                            dep.index, dep.display_name, dep.rpk_filename
                        ));
                    }
                }
                if let Some(s) = self.scene.as_mut() {
                    s.set_level_parts(parts);
                    s.set_level_waypoints(waypoints);
                    s.set_level_lights(lights);
                }
                self.log(format!(
                    "[+] Level instances: {count} parts ({actors_assembled} actors / {actor_parts} parts, {animated_parts} posed, {templates} template meshes, {tag_fallbacks} tag matches, {vfx_parts_count} VFX quads), {missing} meshes unresolved ({placeholders} locators shown), {waypoint_count} waypoints, {light_count} lights, {} cutscenes, {} quests",
                    logic_counts.0, logic_counts.1
                ));
                if missing > 0 {
                    self.log(format!(
                        "[!] Missing meshes (first {}): {}",
                        missing_details.len(),
                        missing_details.join(", ")
                    ));
                    if self.asset_library.assets.is_empty() {
                        self.log("[!] Asset library is empty - run Scan Asset Library on the game Resources folder");
                    } else if self.level_chunk_index.is_empty() {
                        self.log("[!] No dependency chunks indexed - run Unpack Deps... with this .omp, then Load Level again");
                    }
                }
            }
            GuiAction::UnpackLevelDependencies { omp_path } => {
                let Some(out_root) = crate::dialogs::pick_folder() else {
                    return;
                };
                self.unpack_deps_into(&omp_path, &out_root);
            }
            GuiAction::ClearLevel => {
                if let Some(s) = self.scene.as_mut() {
                    s.clear_level_parts();
                }
                self.level_logic = None;
                self.log("[*] Level instances cleared");
            }
            _ => {}
        }
    }
}
