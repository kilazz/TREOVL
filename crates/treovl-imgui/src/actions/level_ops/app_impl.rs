use super::*;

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
                use treovl_core::engine::project::normalize_asset_tag;
                level_log("=== OMP OPEN ===");
                level_log(&format!("START {}", path.display()));
                self.loaded_level = Some(path.clone());
                self.cutscene_editor.undo_stack.clear();
                self.cutscene_editor.redo_stack.clear();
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
                let cameras = treovl_core::engine::assets::world::map::parse_map_cameras(&bytes);
                let camera_markers: Vec<([f32; 3], [f32; 3])> = cameras
                    .iter()
                    .filter(|camera| camera.has_transform)
                    .map(|camera| {
                        (
                            [camera.position.x, camera.position.y, camera.position.z],
                            [camera.forward.x, camera.forward.y, camera.forward.z],
                        )
                    })
                    .collect();
                let logic_counts = (cutscenes.len(), quests.len());
                let clip_bindings =
                    treovl_core::engine::assets::world::map::collect_actor_clip_bindings(
                        &cutscenes,
                    );
                self.level_logic = Some(crate::state::LevelLogic {
                    cutscenes,
                    quests,
                    cameras,
                });
                let waypoint_count = waypoints.len();
                let instances = match extract_map_instances(&bytes) {
                    Ok(v) => v,
                    Err(e) => {
                        self.log(format!("[!] Level parse failed: {e}"));
                        return;
                    }
                };
                // Layers of the map in file order (contiguous), for the GRP
                // visibility toggles. A freshly opened level shows every layer
                // except those the map's DEFAULT state switches off.
                {
                    let mut group_names: Vec<String> = Vec::new();
                    for inst in &instances {
                        if let Some(name) = &inst.group_name
                            && group_names.last() != Some(name)
                        {
                            group_names.push(name.clone());
                        }
                    }
                    self.viewport.level_groups = group_names;
                    self.viewport.hidden_groups.clear();
                    let states = treovl_core::engine::assets::world::map::parse_map_states(&bytes);
                    if let Some(default) = states
                        .iter()
                        .find(|state| state.name.eq_ignore_ascii_case("default"))
                    {
                        for layer in &default.layers {
                            if layer.group_name().eq_ignore_ascii_case("BASE") {
                                continue;
                            }
                            match layer.value {
                                0 => {
                                    self.viewport
                                        .hidden_groups
                                        .insert(layer.group_name().to_string());
                                }
                                1 => {
                                    self.viewport.hidden_groups.remove(layer.group_name());
                                }
                                _ => {}
                            }
                        }
                        level_log(&format!(
                            "MAP_STATE_DEFAULT layers={} hidden={}",
                            default.layers.len(),
                            self.viewport.hidden_groups.len()
                        ));
                    }
                }
                let mut lights: Vec<crate::scene::LevelLight> = instances
                    .iter()
                    .filter_map(|inst| {
                        let light = inst.light.as_ref()?;
                        Some(crate::scene::LevelLight {
                            position: light.position(inst.position),
                            color: [light.red(), light.green(), light.blue()],
                            radius: light.radius,
                            intensity: 1.0,
                        })
                    })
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
                if self.game_root.is_none() {
                    for ancestor in path.ancestors() {
                        if ancestor.join("Extract").is_dir()
                            && (ancestor.join("Maps").is_dir()
                                || ancestor.join("Resources").is_dir())
                        {
                            self.game_root = Some(ancestor.to_path_buf());
                            break;
                        }
                    }
                }
                if self.asset_library.assets.is_empty()
                    && let Some(root) = self.game_root.clone()
                {
                    // First load scans the library; honour the chosen source.
                    self.perform_action(if self.viewport.asset_source_packs {
                        GuiAction::ScanAssetPacks { root }
                    } else {
                        GuiAction::ScanAssetLibrary { root }
                    });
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
                // One pass over the library builds every template index at
                // once (meshes, labels, kinds, asset paths and the parsed
                // template records with their scales and states).
                let template_catalog = self
                    .asset_library
                    .build_object_template_catalog(&dependencies);
                let template_records = &template_catalog.records;
                let template_lookup = &template_catalog.meshes;
                let template_labels = &template_catalog.labels;
                let template_kinds = &template_catalog.kinds;
                let template_asset_paths = &template_catalog.asset_paths;
                // Environment influencer zones: entities whose template is an
                // influencer, with the preset each one switches to.
                let mut zones: Vec<crate::scene::LevelZone> = Vec::new();
                if !template_catalog.environment_influencers.is_empty() {
                    let mut preset_cache: std::collections::HashMap<
                        u32,
                        Option<crate::scene::LevelEnvironment>,
                    > = std::collections::HashMap::new();
                    for inst in &instances {
                        let Some(template_id) = inst.template_id else {
                            continue;
                        };
                        let Some(&environment_id) =
                            template_catalog.environment_influencers.get(&template_id)
                        else {
                            continue;
                        };
                        let mut zone = crate::scene::LevelZone {
                            position: inst.position,
                            range_start: inst.zone_range.map(|r| r[0]).unwrap_or(0.0),
                            range_end: inst.zone_range.map(|r| r[1]).unwrap_or(0.0),
                            environment: None,
                        };
                        if environment_id != 0 {
                            let cached = preset_cache.entry(environment_id).or_insert_with(|| {
                                let path =
                                    template_catalog.environment_presets.get(&environment_id)?;
                                let bytes = self.asset_library.read_path(path)?;
                                let (type_id, fields) =
                                    treovl_core::engine::assets::parse_typed_container(&bytes)
                                        .ok()?;
                                if type_id != 0x0400_0083 {
                                    return None;
                                }
                                Some(crate::scene::LevelEnvironment::from_preset(
                                    &treovl_core::engine::assets::world::map::preset_of(&fields),
                                ))
                            });
                            zone.environment = cached.clone();
                        }
                        if let Some(environment) = &zone.environment
                            && zone.range_start == 0.0
                            && zone.range_end == 0.0
                        {
                            zone.range_start = environment.range[0];
                            zone.range_end = environment.range[1];
                        }
                        zones.push(zone);
                    }
                    level_log(&format!(
                        "ENV_ZONES zones={} with_preset={}",
                        zones.len(),
                        zones
                            .iter()
                            .filter(|zone| zone.environment.is_some())
                            .count()
                    ));
                }
                for inst in &instances {
                    if inst
                        .template_ref
                        .and_then(|key| template_kinds.get(&key))
                        .is_some_and(|kind| kind == "Light")
                        && lights.len() < 4096
                    {
                        lights.push(crate::scene::LevelLight {
                            position: inst.position,
                            color: [1.0, 0.82, 0.55],
                            radius: 25.0,
                            intensity: 1.4,
                        });
                    }
                }
                level_log(&format!(
                    "TEMPLATES meshes={} labels={} kinds={} lights={}",
                    template_lookup.len(),
                    template_labels.len(),
                    template_kinds.len(),
                    lights.len().min(8)
                ));
                level_log(&format!("BUILD parts from {} instances", instances.len()));
                let mut parts = Vec::new();
                let omp_pkg =
                    treovl_core::engine::assets::world::map::parse_omp_package(&bytes).ok();
                let palette_name = omp_pkg
                    .as_ref()
                    .and_then(|pkg| pkg.environment.terrain_textures.clone());
                let mut level_environment = omp_pkg
                    .as_ref()
                    .and_then(|pkg| {
                        // Item 28 is the map's own preset; item 27 is the
                        // editor selection and only a fallback.
                        let name = pkg
                            .environment
                            .night_preset
                            .as_deref()
                            .or(pkg.environment.day_preset.as_deref())
                            .unwrap_or_default();
                        let id = pkg
                            .environment
                            .night_preset_id
                            .or(pkg.environment.day_preset_id);
                        treovl_core::engine::assets::world::map::load_environment_preset(
                            &self.asset_library,
                            name,
                            id,
                        )
                    })
                    .map(|preset| {
                        level_log(&format!(
                            "ENV_PRESET name={} id={} light0={:?} dir={:?} light1={:?} ambient={:?} fog={}..{} sky={} water={}",
                            preset.name,
                            preset.id,
                            preset.light0_colour,
                            preset.light0_dir,
                            preset.light1_colour,
                            preset.ambient,
                            preset.fog_start,
                            preset.fog_end,
                            preset.sky.len(),
                            preset.has_water
                        ));
                        crate::scene::LevelEnvironment::from_preset(&preset)
                    });
                if level_environment.is_none() {
                    level_log("ENV_PRESET_MISS");
                }
                // Stored water surface of the map (field 36), for the
                // underwater fog of the viewport.
                let stored_water_level = omp_pkg.as_ref().and_then(|pkg| {
                    let (_, elements) =
                        treovl_core::engine::assets::parse_chunk_elements(&pkg.raw_payload).ok()?;
                    let (_, terrain) = elements.iter().find(|(id, _)| *id == 20)?;
                    let (_, inner) =
                        treovl_core::engine::assets::parse_chunk_elements(terrain).ok()?;
                    let (_, data) = inner.iter().find(|(id, _)| *id == 36)?;
                    data.get(0..4)
                        .map(|b| f32::from_le_bytes(b.try_into().unwrap()))
                });
                if let Some(environment) = level_environment.as_mut() {
                    environment.water_level = stored_water_level;
                }
                // The preset's avatar light shines on the player start.
                if let Some((colour, radius)) =
                    level_environment.as_ref().and_then(|env| env.avatar_light)
                {
                    let at = instances
                        .iter()
                        .find(|inst| inst.name.to_ascii_uppercase().contains("PLAYER"))
                        .map(|inst| inst.position)
                        .or_else(|| omp_pkg.as_ref().and_then(|pkg| pkg.manifest.player_spawn));
                    if let Some(at) = at {
                        lights.push(crate::scene::LevelLight {
                            position: at,
                            color: colour,
                            radius,
                            intensity: 1.0,
                        });
                    }
                }
                let terrain_loaded = terrain_part(
                    &bytes,
                    &self.asset_library,
                    self.game_root.as_deref(),
                    palette_name.as_deref(),
                    level_environment.as_ref(),
                )
                .is_some_and(|(part, source, waters)| {
                    level_log(&format!("TERRAIN_GROUND {}", part.detail));
                    self.terrain_source = Some(source);
                    parts.push(part);
                    for water in waters {
                        level_log(&format!("WATER {}", water.detail));
                        parts.push(water);
                    }
                    true
                });
                level_log(&format!("TERRAIN {terrain_loaded}"));
                let mut processed = 0usize;
                let mut missing = 0usize;
                let mut placeholders = 0usize;
                let mut textured = 0usize;
                let mut untextured_details: Vec<String> = Vec::new();
                let mut templates = 0usize;
                let mut locator_models = 0usize;
                let mut vfx_parts_count = 0usize;
                let mut actors_assembled = 0usize;
                let mut actor_parts = 0usize;
                let mut animated_parts = 0usize;
                let mut missing_details: Vec<String> = Vec::new();
                // Structure states a stage script can show: their models are
                // preloaded so a stage switch only toggles visibility.
                let stage_states: std::collections::HashMap<u32, std::collections::BTreeSet<i32>> = {
                    let mut out: std::collections::HashMap<u32, std::collections::BTreeSet<i32>> =
                        std::collections::HashMap::new();
                    if let Ok(map) =
                        treovl_core::engine::assets::world::map::parse_omp_map_model(&bytes)
                    {
                        let ints = Default::default();
                        for stage in
                            treovl_core::engine::assets::world::map::stage_scripts(&map, &ints)
                        {
                            if let Ok(states) =
                                treovl_core::engine::assets::world::map::stage_states(
                                    &map,
                                    std::slice::from_ref(&stage.name),
                                    &ints,
                                )
                            {
                                for (id, piece) in states.pieces {
                                    out.entry(id).or_default().insert(piece.state);
                                }
                            }
                        }
                    }
                    out
                };
                let mut stage_available: std::collections::HashSet<(u32, i32)> =
                    std::collections::HashSet::new();
                // One parsed mesh per asset key: repeated placements share
                // their vertex data source and their GPU texture.
                let mut mesh_cache: std::collections::HashMap<
                    String,
                    std::sync::Arc<treovl_core::engine::project::types::RenderSubmesh>,
                > = std::collections::HashMap::new();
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
                    // The template record is the authoritative description of
                    // the placed object: its model link and its scale range.
                    let template_record = inst.template_id.and_then(|id| template_records.get(&id));
                    // A stage script may show a structure in another state,
                    // whose model link replaces the template's default model.
                    // The default part always shows the template model; the
                    // state parts are preloaded below and toggled live.
                    // Structures default to state 0, like TowerHeart's
                    // view_state 0: their template model is often a stand-in.
                    let template_model = template_record
                        .and_then(|record| record.model_of_state(Some(0)))
                        .and_then(|chunk| template_catalog.mesh_of_model(chunk).cloned())
                        .or_else(|| {
                            inst.template_id
                                .and_then(|id| template_catalog.global_meshes.get(&id).cloned())
                        });
                    let scale = template_record
                        .map(|record| {
                            treovl_core::engine::assets::world::map::placement::instance_scale(
                                record.scale_min,
                                record.scale_max,
                                inst.seed,
                                1.0,
                            )
                        })
                        .unwrap_or(1.0);
                    // Materials the model binds, for library-backed textures.
                    let material_refs: Vec<String> = template_record
                        .and_then(|record| record.model_of_state(Some(0)))
                        .map(|model| {
                            template_catalog
                                .obj_materials
                                .get(&treovl_core::engine::project::normalize_asset_tag(model))
                                .cloned()
                                .unwrap_or_default()
                        })
                        .unwrap_or_default();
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
                    // Material bindings are keyed by the engine tag (for
                    // example `[PROPS]MESH\12`), never by the chunk file name.
                    // Recover it for every resolution path so a mesh found by
                    // OMP id or template reference gets its textures too.
                    let stem_for_path = |path: &Path| -> String {
                        self.asset_library
                            .asset_for_path(path)
                            .filter(|a| !a.key.is_empty())
                            .map(|a| a.key.clone())
                            .unwrap_or_else(|| {
                                path.file_stem()
                                    .map(|s| s.to_string_lossy().into_owned())
                                    .unwrap_or_else(|| inst.mesh_ref.clone())
                            })
                    };
                    // The OMP template reference (dependency, object) is the
                    // only dependency-scoped identity available. Raw ids from
                    // field 60 are global chunk indices/ids and collide across
                    // archives, so they must not outrank the template lookup.
                    let mut resolved_path: Option<PathBuf> = template_model.clone();
                    if resolved_path.is_some() {
                        templates += 1;
                    }
                    if resolved_path.is_none() {
                        resolved_path = inst
                            .template_ref
                            .and_then(|(dep, object)| template_lookup.get(&(dep, object)).cloned());
                        if resolved_path.is_some() {
                            templates += 1;
                        }
                    }
                    if resolved_path.is_none() {
                        resolved_path = self
                            .asset_library
                            .resolve(&inst.mesh_ref, inst.mesh_ref_ids)
                            .map(|asset| asset.chunk_path.clone());
                    }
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
                    let resolved_path_hint = resolved_path.clone();
                    let mut used_locator_model = false;
                    let (mesh_bytes, stem) = if let Some(path) = resolved_path {
                        match self.asset_library.read_path(&path) {
                            Some(b) => (b, stem_for_path(&path)),
                            None => {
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
                            Ok(b) => (b, stem_for_path(Path::new(&r.path))),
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
                    } else if let Some((path, model_stem)) =
                        locator_model(inst, &self.asset_library)
                    {
                        match self.asset_library.read_path(&path) {
                            Some(b) => {
                                locator_models += 1;
                                used_locator_model = true;
                                (b, model_stem)
                            }
                            None => {
                                missing += 1;
                                placeholders += 1;
                                parts.push(marker_placeholder(inst, template_label, template_kind));
                                continue;
                            }
                        }
                    } else if let Some((dep, object)) = inst.template_ref
                        && let Some(path) = template_lookup.get(&(dep, object))
                    {
                        match self.asset_library.read_path(path) {
                            Some(b) => (b, stem_for_path(path)),
                            None => {
                                missing += 1;
                                placeholders += 1;
                                parts.push(marker_placeholder(inst, template_label, template_kind));
                                continue;
                            }
                        }
                    } else if template_kind == Some("Vfx")
                        && let Some((dep, object)) = inst.template_ref
                        && let Some(path) = template_asset_paths.get(&(dep, object))
                    {
                        let emitted = vfx_parts(
                            inst,
                            path,
                            template_label.unwrap_or("vfx"),
                            &self.asset_library,
                        );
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
                        // Zero-origin markers without a template are editor
                        // anchors, not placed objects: don't leave a cube at
                        // the corner of the map for them.
                        if inst.template_ref.is_none()
                            && inst.position.iter().all(|v| v.abs() < 1e-3)
                        {
                            continue;
                        }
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
                    let source_path = resolved_path_hint
                        .or_else(|| {
                            self.asset_library
                                .resolve(&inst.mesh_ref, inst.mesh_ref_ids)
                                .map(|a| a.chunk_path.clone())
                        })
                        .or_else(|| {
                            inst.template_ref
                                .and_then(|(d, o)| template_lookup.get(&(d, o)).cloned())
                        });
                    let asset_project = source_path.as_deref().and_then(|path| {
                        path.ancestors()
                            .find(|dir| dir.join("edit").is_dir() && dir.join("data").is_dir())
                            .map(|dir| dir.to_path_buf())
                    });
                    // Meshes are shared by asset key: the same wall placed
                    // hundreds of times reuses one parsed mesh and one GPU
                    // texture instead of a copy per instance.
                    let Some(mesh) = load_level_mesh(
                        &self.asset_library,
                        &mut mesh_cache,
                        &stem,
                        &mesh_bytes,
                        asset_project.as_deref(),
                        &material_refs,
                    ) else {
                        missing += 1;
                        placeholders += 1;
                        parts.push(marker_placeholder(inst, template_label, template_kind));
                        if true {
                            missing_details.push(format!("{} [{}]", inst.name, inst.mesh_ref));
                        }
                        continue;
                    };
                    if mesh.texture.is_some() {
                        textured += 1;
                    } else if untextured_details.len() < 40 {
                        untextured_details
                            .push(format!("{} [{}] stem={}", inst.name, inst.mesh_ref, stem));
                    }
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
                    let mut part =
                        crate::scene::LevelPart::new(inst.name.clone(), mesh, bounds, material_id);
                    part.detail = if used_locator_model {
                        format!("{} | locator model: {}", inst.category, stem)
                    } else {
                        format!("{} | {}", inst.category, inst.mesh_ref)
                    };
                    part.position = inst.position;
                    part.group = inst.group_name.clone().unwrap_or_default();
                    part.entity_id = Some(inst.id);
                    part.set_instance_matrix(instance_world(inst, scale));
                    parts.push(part);
                    // A compound model (an OBJ names many mesh parts): draw
                    // every remaining part with the same instance transform.
                    if template_model.is_some()
                        && let Some(template_id) = inst.template_id
                        && let Some(all_parts) =
                            template_catalog.global_model_parts.get(&template_id)
                    {
                        for (extra_index, extra_path) in all_parts.iter().enumerate().skip(1) {
                            let Some(extra_bytes) = self.asset_library.read_path(extra_path) else {
                                continue;
                            };
                            let extra_stem = stem_for_path(extra_path);
                            let extra_project = extra_path
                                .ancestors()
                                .find(|dir| dir.join("edit").is_dir() && dir.join("data").is_dir())
                                .map(|dir| dir.to_path_buf());
                            let Some(extra_mesh) = load_level_mesh(
                                &self.asset_library,
                                &mut mesh_cache,
                                &extra_stem,
                                &extra_bytes,
                                extra_project.as_deref(),
                                &material_refs,
                            ) else {
                                continue;
                            };
                            let extra_bounds = submesh_bounds(&extra_mesh);
                            let mut extra_part = crate::scene::LevelPart::new(
                                format!("{} [part {extra_index}]", inst.name),
                                extra_mesh,
                                extra_bounds,
                                material_id,
                            );
                            extra_part.detail = format!("{} | {}", inst.category, extra_stem);
                            extra_part.position = inst.position;
                            extra_part.group = inst.group_name.clone().unwrap_or_default();
                            extra_part.entity_id = Some(inst.id);
                            extra_part.set_instance_matrix(instance_world(inst, scale));
                            parts.push(extra_part);
                        }
                    }
                    // Preload the state models a stage can show for this
                    // entity, hidden until the stage selects them.
                    if let Some(states) = stage_states.get(&inst.id) {
                        for state in states {
                            let state_parts: Vec<std::path::PathBuf> = template_record
                                .and_then(|record| record.model_of_state(Some(*state)))
                                .map(|model| template_catalog.mesh_parts_of_model(model).to_vec())
                                .unwrap_or_default();
                            for mesh_path in state_parts {
                                let Some(state_bytes) = self.asset_library.read_path(&mesh_path)
                                else {
                                    continue;
                                };
                                let state_stem = stem_for_path(&mesh_path);
                                let state_project = mesh_path
                                    .ancestors()
                                    .find(|dir| {
                                        dir.join("edit").is_dir() && dir.join("data").is_dir()
                                    })
                                    .map(|dir| dir.to_path_buf());
                                let state_refs: Vec<String> =
                                    template_record
                                        .and_then(|record| record.model_of_state(Some(*state)))
                                        .map(|model| {
                                            template_catalog
                                        .obj_materials
                                        .get(&treovl_core::engine::project::normalize_asset_tag(
                                            model,
                                        ))
                                        .cloned()
                                        .unwrap_or_default()
                                        })
                                        .unwrap_or_default();
                                let Some(state_mesh) = load_level_mesh(
                                    &self.asset_library,
                                    &mut mesh_cache,
                                    &state_stem,
                                    &state_bytes,
                                    state_project.as_deref(),
                                    &state_refs,
                                ) else {
                                    continue;
                                };
                                let state_bounds = submesh_bounds(&state_mesh);
                                let mut state_part = crate::scene::LevelPart::new(
                                    format!("{} [state {state}]", inst.name),
                                    state_mesh,
                                    state_bounds,
                                    material_id,
                                );
                                state_part.detail = format!("{} | state {state}", inst.category);
                                state_part.position = inst.position;
                                state_part.group = inst.group_name.clone().unwrap_or_default();
                                state_part.entity_id = Some(inst.id);
                                state_part.stage_state = Some(*state);
                                state_part.set_instance_matrix(instance_world(inst, scale));
                                stage_available.insert((inst.id, *state));
                                parts.push(state_part);
                            }
                        }
                    }
                }
                let count = parts.len();
                {
                    let mut min = [f32::INFINITY; 3];
                    let mut max = [f32::NEG_INFINITY; 3];
                    let mut sample: Vec<String> = Vec::new();
                    for part in &parts {
                        if part.detail.starts_with("Heightfield") {
                            continue;
                        }
                        for axis in 0..3 {
                            min[axis] = min[axis].min(part.position[axis]);
                            max[axis] = max[axis].max(part.position[axis]);
                        }
                        if sample.len() < 5 {
                            sample.push(format!("{:?}", part.position));
                        }
                    }
                    level_log(&format!(
                        "PARTS_POSITIONS min={min:?} max={max:?} sample={}",
                        sample.join(" ")
                    ));
                    // What the GPU actually receives: the instance translation.
                    let mut tmin = [f32::INFINITY; 3];
                    let mut tmax = [f32::NEG_INFINITY; 3];
                    let mut tsample: Vec<String> = Vec::new();
                    let mut near_zero = 0usize;
                    for part in &parts {
                        let translation = part.edit_transform.w_axis;
                        for axis in 0..3 {
                            tmin[axis] = tmin[axis].min(translation[axis]);
                            tmax[axis] = tmax[axis].max(translation[axis]);
                        }
                        if translation.length() < 1.0 {
                            near_zero += 1;
                        }
                        if tsample.len() < 5 {
                            tsample.push(format!(
                                "({:.1},{:.1},{:.1})",
                                translation.x, translation.y, translation.z
                            ));
                        }
                    }
                    level_log(&format!(
                        "PARTS_INSTANCE_MATRIX min={tmin:?} max={tmax:?} near_zero={near_zero}/{} sample={}",
                        parts.len(),
                        tsample.join(" ")
                    ));
                }
                level_log(&format!(
                    "DONE parts={count} textured={textured} missing={missing} templates={templates} locator_models={locator_models} vfx={vfx_parts_count} locators={placeholders} actors={actors_assembled} posed={animated_parts}"
                ));
                if !missing_details.is_empty() {
                    level_log(&format!("MISSING_DETAILS {}", missing_details.join(" | ")));
                }
                if !untextured_details.is_empty() {
                    level_log(&format!(
                        "UNTEXTURED_DETAILS {}",
                        untextured_details.join(" | ")
                    ));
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
                self.selected_level_part = None;
                // The map's own camera shot is used only when it looks at the
                // level; a downward editor leftover falls back to framing.
                let level_center = {
                    let mut min = [f32::INFINITY; 3];
                    let mut max = [f32::NEG_INFINITY; 3];
                    for inst in &instances {
                        for axis in 0..3 {
                            min[axis] = min[axis].min(inst.position[axis]);
                            max[axis] = max[axis].max(inst.position[axis]);
                        }
                    }
                    if min[0].is_finite() {
                        [
                            (min[0] + max[0]) * 0.5,
                            (min[1] + max[1]) * 0.5,
                            (min[2] + max[2]) * 0.5,
                        ]
                    } else {
                        [0.0; 3]
                    }
                };
                let camera_shot = omp_pkg
                    .as_ref()
                    .and_then(|pkg| pkg.camera_shot.as_ref())
                    .filter(|camera| {
                        let dot = (level_center[0] - camera.position[0]) * camera.forward[0]
                            + (level_center[1] - camera.position[1]) * camera.forward[1]
                            + (level_center[2] - camera.position[2]) * camera.forward[2];
                        dot > 0.0
                    });
                if let Some(s) = self.scene.as_mut() {
                    s.set_level_parts(parts);
                    s.set_stage_available(stage_available);
                    s.set_level_waypoints(waypoints);
                    s.set_level_lights(lights);
                    s.set_level_environment(level_environment);
                    s.set_level_zones(zones);
                    s.set_level_cameras(camera_markers);
                    if let Some(camera) = camera_shot {
                        s.look_through_camera(camera.position, camera.forward);
                    }
                }
                self.log(format!(
                    "[+] Level instances: {count} parts ({actors_assembled} actors / {actor_parts} parts, {animated_parts} posed, {templates} template meshes, {vfx_parts_count} VFX quads), {missing} meshes unresolved ({placeholders} locators shown), {waypoint_count} waypoints, {light_count} lights, {} cutscenes, {} quests",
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
                self.selected_level_part = None;
                self.level_logic = None;
                self.terrain_source = None;
                self.log("[*] Level instances cleared");
            }
            GuiAction::ApplyMapState { layers } => {
                let count = layers.len();
                for (group, value) in layers {
                    // The static layer is never switched off.
                    if group.eq_ignore_ascii_case("BASE") {
                        continue;
                    }
                    match value {
                        0 => {
                            self.viewport.hidden_groups.insert(group);
                        }
                        1 => {
                            self.viewport.hidden_groups.remove(&group);
                        }
                        _ => {}
                    }
                }
                self.log(format!("[*] Map state applied ({count} layers)"));
            }
            GuiAction::SetStagePieces { pieces } => {
                let count = pieces.len();
                if let Some(s) = self.scene.as_mut() {
                    s.set_stage_pieces(pieces);
                }
                self.log(format!("[*] Stage applied live ({count} pieces)"));
            }
            GuiAction::LookThroughCamera { position, forward } => {
                if let Some(s) = self.scene.as_mut() {
                    s.look_through_camera(position, forward);
                }
                self.log(format!(
                    "[*] Camera at ({:.1}, {:.1}, {:.1})",
                    position[0], position[1], position[2]
                ));
            }
            GuiAction::MoveLevelPart { entity_id, delta } => {
                if let Some(s) = self.scene.as_mut() {
                    s.translate_entity(entity_id, delta);
                }
                if let Some(entity) = self
                    .map_editor
                    .map
                    .as_mut()
                    .and_then(|map| map.entity_mut(entity_id))
                {
                    entity.position.x += delta[0];
                    entity.position.y += delta[1];
                    entity.position.z += delta[2];
                    self.map_editor.dirty = true;
                }
            }
            GuiAction::RotateLevelPart {
                entity_id,
                axis,
                angle,
            } => {
                if let Some(s) = self.scene.as_mut() {
                    s.rotate_entity(entity_id, axis as usize, angle);
                }
                if let Some(rotation) = self
                    .map_editor
                    .map
                    .as_mut()
                    .and_then(|map| map.entity_mut(entity_id))
                    .and_then(|entity| entity.rotation.as_mut())
                {
                    // The game stores row-vector rotations, the scene turns in
                    // column-vector world space: q' = q * delta^-1.
                    let axis = match axis {
                        0 => glam::Vec3::X,
                        1 => glam::Vec3::Y,
                        _ => glam::Vec3::Z,
                    };
                    let old = glam::Quat::from_xyzw(rotation.x, rotation.y, rotation.z, rotation.w);
                    let delta = glam::Quat::from_axis_angle(axis, -angle);
                    let new = old * delta;
                    rotation.x = new.x;
                    rotation.y = new.y;
                    rotation.z = new.z;
                    rotation.w = new.w;
                    self.map_editor.dirty = true;
                }
            }
            _ => {}
        }
    }
}
