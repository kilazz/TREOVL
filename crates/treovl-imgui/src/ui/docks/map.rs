use super::*;

/// Map editor panel: parses the loaded OMP, lists entities and edits them in
/// memory. Edits can be exported as JSON next to the map.
pub(super) fn draw_map_panel(
    ui: &Ui,
    loaded_level: Option<&PathBuf>,
    state: &mut crate::state::MapEditorState,
    entities: &[SceneEntity],
    actions: &Rc<RefCell<Vec<GuiAction>>>,
    library: &treovl_core::engine::project::AssetLibrary,
) {
    let Some(path) = loaded_level else {
        ui.text_disabled("No level loaded");
        return;
    };

    if state.loaded_path.as_deref() != Some(path.as_path()) {
        reload_map(state, path);
    }

    ui.text_colored(
        theme::accent::MINT,
        path.file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
    );
    if ui.button("Reload") {
        reload_map(state, path);
    }
    ui.same_line();
    let can_save = state.map.is_some();
    if can_save
        && ui.button("Export JSON...")
        && let Some(target) = crate::dialogs::save_file("Save Map JSON", "json")
        && let Some(map) = &state.map
    {
        match serde_json::to_string_pretty(map) {
            Ok(text) => {
                if let Err(err) = std::fs::write(&target, text) {
                    state.error = Some(err.to_string());
                }
            }
            Err(err) => state.error = Some(err.to_string()),
        }
    }
    ui.same_line();
    if ui.button("Save to OMP") {
        save_map_positions(state, path);
    }
    ui.same_line();
    if ui.button("Undo") {
        undo_map(state, path);
    }
    ui.same_line();
    if ui.button("Redo") {
        redo_map(state, path);
    }
    if let Some(err) = &state.error {
        ui.text_colored([0.9, 0.35, 0.35, 1.0], err);
    }
    if !state.states.is_empty() {
        ui.separator();
        ui.text("Map state");
        ui.same_line();
        let labels: Vec<&str> = state.states.iter().map(|s| s.name.as_str()).collect();
        let mut index = state.state_index;
        ui.combo("##map_state", &mut index, &labels, |label| {
            std::borrow::Cow::Borrowed(*label)
        });
        if index != state.state_index {
            state.state_index = index;
            let layers: Vec<(String, i32)> = state.states[index]
                .layers
                .iter()
                .map(|layer| (layer.group_name().to_string(), layer.value))
                .collect();
            actions
                .borrow_mut()
                .push(GuiAction::ApplyMapState { layers });
        }
    }
    if !state.stages.is_empty() {
        ui.separator();
        if let Some(_stage_node) = ui.tree_node("Stage scripts") {
            let stages = state.stages.clone();
            for stage in &stages {
                let mut checked = state.checked_stages.contains(&stage.name);
                if ui.checkbox(
                    format!("{} ({} pieces)", stage.name, stage.pieces.len()),
                    &mut checked,
                ) {
                    if checked {
                        state.checked_stages.push(stage.name.clone());
                    } else {
                        state.checked_stages.retain(|name| name != &stage.name);
                    }
                }
            }
            if wide_button(ui, "Apply stage") {
                let checked = state.checked_stages.clone();
                let laid = state.map.as_ref().map(|map| {
                    treovl_core::engine::assets::map::stage_states(
                        map,
                        &checked,
                        &Default::default(),
                    )
                });
                match laid {
                    Some(Ok(states)) => {
                        state.stage_pieces = states
                            .pieces
                            .iter()
                            .map(|(id, piece)| (*id, piece.state))
                            .collect();
                        // Switch the preloaded state models live.
                        actions.borrow_mut().push(GuiAction::SetStagePieces {
                            pieces: state.stage_pieces.clone(),
                        });
                    }
                    Some(Err(err)) => state.error = Some(err),
                    None => {}
                }
            }
        }
    }
    ui.text_disabled("Names, positions, added and removed entities are written to the OMP; a new entity is a fresh field-10/11/20/60/61 record.");

    let Some(map) = &state.map else {
        ui.text_disabled("Failed to parse map");
        return;
    };

    let mut count = 0usize;
    for g in &map.groups {
        count += g.entities.len();
    }
    ui.text(format!("Entities: {}  (dirty: {})", count, state.dirty));
    ui.separator();

    let mut clicked = None;
    ui.child_window("##map_entities")
        .size([0.0, 220.0])
        .build(ui, || {
            for g in &map.groups {
                for e in &g.entities {
                    let label = format!(
                        "#{} {} @ ({:.1}, {:.1}, {:.1})",
                        e.id, e.display_name, e.position.x, e.position.y, e.position.z
                    );
                    let _id = ui.push_id(e.id as i32);
                    if ui
                        .selectable_config(&label)
                        .selected(state.selected == Some(e.id))
                        .build()
                    {
                        clicked = Some(e.id);
                    }
                    drop(_id);
                }
            }
        });

    if let Some(id) = clicked {
        state.selected = Some(id);
        if let Some(e) = map.entity(id) {
            state.name_buf = e.display_name.clone();
            state.pos_buf = [e.position.x, e.position.y, e.position.z];
            select_in_viewport(&e.display_name, entities, actions);
        }
    }

    if let Some(id) = state.selected {
        ui.separator();
        ui.text(format!("Entity #{id}"));
        if let Some(entity) = state.map.as_ref().and_then(|m| m.entity(id)) {
            if let Some((high, low)) = entity.template_ref {
                ui.text(format!(
                    "Template: global id {:#010X} (pack {high}, index {low})",
                    (high << 22) | low
                ));
            }
            ui.text(format!("Family: {:?}", entity.family()));
        }
        // Who points at this entity (links, members, scripts, cutscenes).
        if let (Some(map), Some(index)) = (state.map.as_ref(), state.script_index.as_ref()) {
            let references =
                treovl_core::engine::assets::map::references_to_in(map, index, id, &state.bodies);
            if !references.is_empty() {
                ui.text_colored(
                    theme::accent::GOLD,
                    format!("References ({})", references.len()),
                );
                for reference in references.iter().take(24) {
                    ui.bullet_text(format!(
                        "{}: {}",
                        treovl_core::engine::assets::map::reference_kind_name(reference.kind),
                        reference.what
                    ));
                }
            }
        }
        ui.input_text("Name##map_entity_name", &mut state.name_buf)
            .build();
        ui.input_float("X##map_entity_x", &mut state.pos_buf[0]);
        ui.input_float("Y##map_entity_y", &mut state.pos_buf[1]);
        ui.input_float("Z##map_entity_z", &mut state.pos_buf[2]);
        if ui.button("Select in viewport") {
            select_in_viewport(&state.name_buf, entities, actions);
        }
        ui.same_line();
        if ui.button("Apply") {
            let name = state.name_buf.clone();
            let pos = treovl_core::engine::math::Vector3 {
                x: state.pos_buf[0],
                y: state.pos_buf[1],
                z: state.pos_buf[2],
            };
            let old_name = state
                .map
                .as_ref()
                .and_then(|m| m.entity(id))
                .map(|e| e.display_name.clone());
            if let Some(map) = state.map.as_mut() {
                map.rename_entity(id, &name);
                map.move_entity(id, pos);
                state.dirty = true;
            }
            if old_name.as_deref() != Some(name.as_str()) {
                state.renamed.insert(id, name);
            }
        }
        ui.same_line();
        if ui.button("Delete") {
            if let Some(map) = state.map.as_mut() {
                map.remove_entity(id);
                state.dirty = true;
            }
            state.renamed.remove(&id);
            state.added_specs.remove(&id);
            if let Some(pos) = state.added.iter().position(|a| *a == id) {
                state.added.remove(pos);
            } else {
                state.removed.push(id);
            }
            state.selected = None;
        }
        if let Some(map) = &state.map {
            ui.separator();
            ui.text("References");
            let index = treovl_core::engine::assets::map::MapScriptIndex::build(map);
            let refs =
                treovl_core::engine::assets::map::references_to_in(map, &index, id, &state.bodies);
            if refs.is_empty() {
                ui.text_disabled("None");
            }
            for r in refs.iter().take(30) {
                ui.text(format!(
                    "{}: {}",
                    treovl_core::engine::assets::map::reference_kind_name(r.kind),
                    r.what
                ));
            }
        }
    }

    ui.separator();
    ui.text_colored(theme::accent::GOLD, "New entity");
    let type_names: Vec<&str> = NEW_ENTITY_TYPES.iter().map(|(_, name)| *name).collect();
    ui.combo(
        "Type##map_new_type",
        &mut state.new_type_index,
        &type_names,
        |t| std::borrow::Cow::Borrowed(*t),
    );
    let type_id = NEW_ENTITY_TYPES
        .get(state.new_type_index)
        .map(|(id, _)| *id)
        .unwrap_or(treovl_core::engine::assets::map::ENTITY_TYPE_SPAWNER_NODE);
    ui.input_text("Group##map_new_group", &mut state.new_group)
        .build();
    ui.input_text(
        "Template global id##map_new_template",
        &mut state.new_template_id,
    )
    .build();

    if state.templates.is_none() {
        if ui.button("Index Templates") {
            state.templates = Some(library.build_template_records());
        }
        ui.same_line();
        ui.text_disabled("required for the template picker");
    }
    if let Some(templates) = state.templates.as_ref() {
        {
            ui.text(format!("Templates indexed: {}", templates.len()));
            ui.same_line();
            let refresh = ui.button("Refresh##map_templates");
            ui.input_text("Filter##map_template_filter", &mut state.template_filter)
                .build();
            let needle = state.template_filter.to_lowercase();
            let mut matches: Vec<&treovl_core::engine::assets::map::TemplateRecord> = templates
                .values()
                .filter(|r| {
                    needle.is_empty()
                        || r.name.to_lowercase().contains(&needle)
                        || r.chunk.to_lowercase().contains(&needle)
                        || format!("{:08X}", r.global_id).contains(&needle.to_uppercase())
                })
                .collect();
            matches.sort_by(|a, b| a.name.cmp(&b.name));
            let mut chosen = None;
            ui.child_window("##map_template_matches")
                .size([0.0, 130.0])
                .build(ui, || {
                    for record in matches.iter().take(60) {
                        let label = format!(
                            "{}  [{}]  {:#010X}",
                            record.name, record.chunk, record.global_id
                        );
                        if ui.selectable_config(&label).selected(false).build() {
                            chosen = Some(*record);
                        }
                    }
                });
            if let Some(record) = chosen {
                state.new_template_id = format!("{:#010X}", record.global_id);
            }
            let current = parse_template_global_id(&state.new_template_id);
            if current != u32::MAX
                && let Some(record) = templates.get(&current)
            {
                ui.text_disabled(format!(
                    "Selected: {} [{}], {} model refs",
                    record.name,
                    record.chunk,
                    record.model_refs.len()
                ));
            }
            if refresh {
                state.templates = Some(library.build_template_records());
            }
        }
    }

    if ui.button("Add Entity") {
        let template = parse_template_global_id(&state.new_template_id);
        let group = parse_u32_field(&state.new_group).unwrap_or(0);
        let mut entity = treovl_core::engine::assets::map::Entity {
            display_name: "new_entity".into(),
            script_name: "new_entity".into(),
            ..Default::default()
        };
        if template != u32::MAX {
            entity.template_ref = Some((template >> 22, template & 0x003F_FFFF));
        }
        if let Some(map) = state.map.as_mut() {
            let id = map.insert_entity(entity);
            state.added.push(id);
            state.added_specs.insert(id, (type_id, group, template));
            state.selected = Some(id);
            state.name_buf = "new_entity".into();
            state.pos_buf = [0.0; 3];
            state.dirty = true;
        }
    }
}

/// Entity record types offered for a new placed entity.
const NEW_ENTITY_TYPES: &[(u32, &str)] = &[
    (
        treovl_core::engine::assets::map::ENTITY_TYPE_SPAWNER_NODE,
        "Spawner node (0x0046500E)",
    ),
    (
        treovl_core::engine::assets::map::ENTITY_TYPE_PROP_OBJECTS[0],
        "Prop object (0x0046200A)",
    ),
    (
        treovl_core::engine::assets::map::ENTITY_TYPE_PLACEMENT_OBJECTS[0],
        "Placement object (0x00464620)",
    ),
    (
        treovl_core::engine::assets::map::ENTITY_TYPE_MECHANISMS[0],
        "Mechanism (0x00463010)",
    ),
    (
        treovl_core::engine::assets::map::ENTITY_TYPE_LIGHT_MARKERS[0],
        "Light marker (0x00462104)",
    ),
    (
        treovl_core::engine::assets::map::ENTITY_TYPE_ACTOR_NODE,
        "Actor node (0x00464016)",
    ),
    (
        treovl_core::engine::assets::map::ENTITY_TYPE_TRIGGER_ZONE,
        "Trigger zone (0x0046501B)",
    ),
];

fn reload_map(state: &mut crate::state::MapEditorState, path: &PathBuf) {
    state.loaded_path = Some(path.clone());
    state.selected = None;
    state.dirty = false;
    state.error = None;
    state.renamed.clear();
    state.added.clear();
    state.added_specs.clear();
    state.removed.clear();
    let data = match std::fs::read(path) {
        Ok(data) => data,
        Err(err) => {
            state.map = None;
            state.bodies.clear();
            state.error = Some(err.to_string());
            return;
        }
    };
    match treovl_core::engine::assets::map::package::parse_omp_map_model(&data) {
        Ok(map) => {
            state.bodies = treovl_core::engine::assets::map::parse_cutscene_bodies(&data);
            state.states = treovl_core::engine::assets::map::parse_map_states(&data);
            state.state_index = 0;
            state.stages =
                treovl_core::engine::assets::map::stage_scripts(&map, &Default::default());
            state.script_index = Some(treovl_core::engine::assets::map::MapScriptIndex::build(
                &map,
            ));
            state
                .checked_stages
                .retain(|name| state.stages.iter().any(|stage| &stage.name == name));
            state.selected = map.entities().next().map(|e| e.id);
            if let Some(e) = state.selected.and_then(|id| map.entity(id)) {
                state.name_buf = e.display_name.clone();
                state.pos_buf = [e.position.x, e.position.y, e.position.z];
            }
            state.map = Some(map);
        }
        Err(err) => {
            state.map = None;
            state.bodies.clear();
            state.error = Some(err.to_string());
        }
    }
}

fn write_map_bytes(state: &mut crate::state::MapEditorState, path: &PathBuf, bytes: &[u8]) -> bool {
    match std::fs::write(path, bytes) {
        Ok(()) => {
            reload_map(state, path);
            true
        }
        Err(err) => {
            state.error = Some(err.to_string());
            false
        }
    }
}

fn save_map_positions(state: &mut crate::state::MapEditorState, path: &PathBuf) {
    let names = state.renamed.clone();
    let removed = state.removed.clone();
    let added = {
        let Some(map) = &state.map else {
            return;
        };
        let added_specs = &state.added_specs;
        state
            .added
            .iter()
            .filter_map(|id| {
                let (type_id, group, template_global_id) =
                    *added_specs.get(id).unwrap_or(&(0, 0, u32::MAX));
                map.entity(*id)
                    .map(|e| treovl_core::engine::assets::map::AddedEntity {
                        id: *id,
                        name: e.display_name.clone(),
                        position: [e.position.x, e.position.y, e.position.z],
                        type_id,
                        group,
                        template_global_id,
                    })
            })
            .collect::<Vec<_>>()
    };
    let positions = {
        let Some(map) = &state.map else {
            return;
        };
        map.entities()
            .map(|e| (e.id, [e.position.x, e.position.y, e.position.z]))
            .collect::<std::collections::HashMap<_, _>>()
    };
    let rotations = {
        let Some(map) = &state.map else {
            return;
        };
        map.entities()
            .filter_map(|entity| {
                entity
                    .rotation
                    .map(|rotation| (entity.id, [rotation.x, rotation.y, rotation.z, rotation.w]))
            })
            .collect::<std::collections::HashMap<_, _>>()
    };
    let current = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(err) => {
            state.error = Some(err.to_string());
            return;
        }
    };
    let repacked = match treovl_core::engine::assets::map::pack_omp_with_entity_edits(
        &current, &names, &added, &removed,
    ) {
        Ok(bytes) => bytes,
        Err(err) => {
            state.error = Some(err.to_string());
            return;
        }
    };
    let with_positions =
        match treovl_core::engine::assets::map::pack_omp_with_positions(&repacked, &positions) {
            Ok(bytes) => bytes,
            Err(err) => {
                state.error = Some(err.to_string());
                return;
            }
        };
    match treovl_core::engine::assets::map::pack_omp_with_rotations(&with_positions, &rotations) {
        Ok(packed) => {
            state.undo_stack.push(current);
            state.redo_stack.clear();
            write_map_bytes(state, path, &packed);
        }
        Err(err) => state.error = Some(err.to_string()),
    }
}

fn undo_map(state: &mut crate::state::MapEditorState, path: &PathBuf) {
    let Some(previous) = state.undo_stack.pop() else {
        return;
    };
    if let Ok(current) = std::fs::read(path) {
        state.redo_stack.push(current);
    }
    if !write_map_bytes(state, path, &previous) {
        state.undo_stack.push(previous);
    }
}

fn redo_map(state: &mut crate::state::MapEditorState, path: &PathBuf) {
    let Some(next) = state.redo_stack.pop() else {
        return;
    };
    if let Ok(current) = std::fs::read(path) {
        state.undo_stack.push(current);
    }
    if !write_map_bytes(state, path, &next) {
        state.redo_stack.push(next);
    }
}

fn select_in_viewport(name: &str, entities: &[SceneEntity], actions: &Rc<RefCell<Vec<GuiAction>>>) {
    if let Some(index) = entities.iter().position(|e| e.name == name) {
        actions.borrow_mut().push(GuiAction::SelectEntity(index));
    }
}

/// Parse a template global id as decimal or `0x` hex; empty/invalid means none.
fn parse_template_global_id(text: &str) -> u32 {
    let text = text.trim();
    if text.is_empty() {
        return u32::MAX;
    }
    let parsed = if let Some(hex) = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
        u32::from_str_radix(hex, 16)
    } else {
        text.parse::<u32>()
    };
    match parsed {
        Ok(0) | Err(_) => u32::MAX,
        Ok(value) => value,
    }
}

/// Parse a decimal or `0x` hex u32.
fn parse_u32_field(text: &str) -> Option<u32> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    if let Some(hex) = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
        u32::from_str_radix(hex, 16).ok()
    } else {
        text.parse::<u32>().ok()
    }
}
