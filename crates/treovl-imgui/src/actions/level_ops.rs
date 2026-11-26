//! Level loading and OMP dependency commands.
use super::*;

pub(crate) fn level_log(text: &str) {
    let path = std::env::temp_dir().join("treovl_level_load.log");
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        use std::io::Write;
        let _ = writeln!(file, "{text}");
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
                "[!] Level load panicked: {text} (see %TEMP%\\treovl_level_load.log)"
            ));
        }
    }

    fn handle_level_action_inner(&mut self, action: GuiAction) {
        match action {
            GuiAction::LoadLevel { path } => {
                use treovl_core::engine::assets::world::map::extract_map_instances;
                use treovl_core::engine::project::load_mesh_with_smart_texture;
                use treovl_core::engine::project::normalize_asset_tag;
                level_log(&format!("START {}", path.display()));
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
                let lights: Vec<[f32; 3]> = instances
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
                    let resources = game_dir.join("Resources");
                    if resources.is_dir() {
                        self.perform_action(GuiAction::ScanAssetLibrary { root: resources });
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
                level_log(&format!("BUILD parts from {} instances", instances.len()));
                let mut parts = Vec::new();
                let mut processed = 0usize;
                let mut missing = 0usize;
                let mut actors_assembled = 0usize;
                let mut actor_parts = 0usize;
                let mut animated_parts = 0usize;
                let mut missing_details: Vec<String> = Vec::new();
                for inst in &instances {
                    processed += 1;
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
                                if missing_details.len() < 12 {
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
                                if missing_details.len() < 12 {
                                    missing_details
                                        .push(format!("{} [{}]", inst.name, inst.mesh_ref));
                                }
                                continue;
                            }
                        }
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
                        if missing_details.len() < 12 {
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
                        if missing_details.len() < 12 {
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
                    "DONE parts={count} missing={missing} actors={actors_assembled} posed={animated_parts}"
                ));
                if !missing_details.is_empty() {
                    level_log(&format!("MISSING_DETAILS {}", missing_details.join(" | ")));
                }
                if let Some(s) = self.scene.as_mut() {
                    s.set_level_parts(parts);
                    s.set_level_waypoints(waypoints);
                    s.set_level_lights(lights);
                    if animated_parts > 0 {
                        s.play();
                    }
                }
                self.log(format!(
                    "[+] Level instances: {count} parts ({actors_assembled} actors / {actor_parts} parts, {animated_parts} posed), {missing} meshes missing, {waypoint_count} waypoints, {light_count} lights, {} cutscenes, {} quests",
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
