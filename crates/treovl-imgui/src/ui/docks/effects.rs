use super::*;

/// The effects and sound actions of one pack, edited record by record.
pub(super) fn draw_effects_tab(
    ui: &Ui,
    editor: &mut crate::state::EffectsEditorState,
    library_root: Option<&PathBuf>,
    actions: &Rc<RefCell<Vec<GuiAction>>>,
) {
    ui.text_colored(theme::accent::GOLD, "Effects and sound actions");
    if let Some(root) = library_root {
        let resources = root.join("Resources");
        ui.text_disabled(format!("Folder: {}", resources.display()));
        ui.same_line();
        if wide_button(ui, "Scan") {
            actions
                .borrow_mut()
                .push(GuiAction::ScanEffects { root: resources });
        }
    } else {
        ui.text_disabled("Scan the asset library first");
    }
    if editor.packs.is_empty() {
        ui.text_disabled("No packs listed");
        return;
    }
    ui.text_colored(theme::accent::MINT, format!("{} packs", editor.packs.len()));
    ui.child_window("##effect_packs")
        .size([0.0, 90.0])
        .build(ui, || {
            for (index, pack) in editor.packs.iter().enumerate() {
                let label = pack
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let selected = editor.pack_index == index;
                if ui.selectable_config(label).selected(selected).build() {
                    editor.pack_index = index;
                }
            }
        });
    if wide_button(ui, "Load pack")
        && let Some(pack) = editor.packs.get(editor.pack_index).cloned()
    {
        actions.borrow_mut().push(GuiAction::LoadEffects { pack });
    }
    if !editor.status.is_empty() {
        ui.text_colored(theme::accent::MINT, editor.status.clone());
    }
    if editor.effects.is_empty() {
        return;
    }
    ui.input_text("Filter##effect_filter", &mut editor.filter)
        .build();
    // The rows are copied so the list can change the selection while drawn.
    let needle = editor.filter.to_ascii_lowercase();
    let rows: Vec<(usize, u32, String, u8, usize, usize)> = editor
        .effects
        .iter()
        .enumerate()
        .filter(|(_, effect)| {
            needle.is_empty() || effect.name.to_ascii_lowercase().contains(&needle)
        })
        .map(|(index, effect)| {
            (
                index,
                effect.global_id,
                effect.name.clone(),
                effect.flag,
                effect.emitters.len(),
                effect.event_count(),
            )
        })
        .collect();
    let mut picked = None;
    ui.child_window("##effect_list")
        .size([0.0, 220.0])
        .build(ui, || {
            for (index, id, name, flag, emitters, events) in &rows {
                let label =
                    format!("{id}  {name}  flag {flag}  emitters {emitters}  events {events}");
                let selected = editor.selected == Some(*index);
                if ui.selectable_config(label).selected(selected).build() {
                    picked = Some(*index);
                    editor.name_input = name.clone();
                    editor.flag_input = *flag as i32;
                }
            }
            if rows.is_empty() {
                ui.text_disabled("No matching effects");
            }
        });
    if let Some(index) = picked {
        editor.selected = Some(index);
    }
    ui.text_disabled(format!(
        "{} effects, {} actions ({} + {} records do not parse)",
        editor.effects.len(),
        editor.actions.len(),
        editor.unparsed_effects,
        editor.unparsed_actions
    ));
    let selected = editor
        .selected
        .and_then(|index| editor.effects.get(index))
        .map(|effect| {
            (
                effect.global_id,
                effect.emitters.len(),
                effect.event_count(),
            )
        });
    let Some((global_id, emitters, events)) = selected else {
        ui.text_disabled("Select an effect to edit it");
        return;
    };
    ui.text_colored(
        theme::accent::MINT,
        format!("Global id {global_id} | emitters {emitters} | events {events}"),
    );
    ui.input_text("Name##effect_name", &mut editor.name_input)
        .build();
    ui.input_int("Flag##effect_flag", &mut editor.flag_input);
    ui.text_disabled("Field 21 (name) and field 23 (flag) of the record");
    if wide_button(ui, "Save effect")
        && let Some(pack) = editor.loaded.clone()
    {
        actions.borrow_mut().push(GuiAction::SaveEffect {
            pack,
            id: global_id,
            name: editor.name_input.clone(),
            flag: editor.flag_input.clamp(0, 255) as u8,
        });
    }
    ui.checkbox(
        "Backup the pack before the first write##effect_backup",
        &mut editor.backup,
    );
    if !editor.undo_stack.is_empty()
        && ui.button_with_size("Undo", [80.0, 22.0])
        && editor.loaded.is_some()
    {
        actions.borrow_mut().push(GuiAction::UndoEffects);
    }
    ui.same_line();
    if !editor.redo_stack.is_empty()
        && ui.button_with_size("Redo", [80.0, 22.0])
        && editor.loaded.is_some()
    {
        actions.borrow_mut().push(GuiAction::RedoEffects);
    }
    ui.separator();
    draw_effect_structure(ui, editor, actions);
    ui.separator();
    draw_actions_section(ui, editor, actions);
}

/// One field of a particle type or an event, as the panel shows it.
fn effect_field_preview(field: &treovl_core::engine::assets::logic::effect::Field) -> String {
    use treovl_core::engine::assets::logic::effect::FieldKind;
    match field.kind {
        FieldKind::Number => format!("{} / {}", field.as_int, field.as_float),
        FieldKind::Vec3 => format!(
            "[{:.3}, {:.3}, {:.3}]",
            field.vec3[0], field.vec3[1], field.vec3[2]
        ),
        FieldKind::Text => field.text.clone(),
        FieldKind::Byte => format!("{}", field.byte),
        _ => format!("{} bytes", field.size),
    }
}

/// Particle types, their events and the fields of whichever is selected.
fn draw_effect_structure(
    ui: &Ui,
    editor: &mut crate::state::EffectsEditorState,
    actions: &Rc<RefCell<Vec<GuiAction>>>,
) {
    use crate::state::EffectOp;
    use treovl_core::engine::assets::logic::effect::FieldKind;

    let Some(effect) = editor
        .selected
        .and_then(|index| editor.effects.get(index))
        .cloned()
    else {
        return;
    };
    let effect_id = effect.global_id;
    ui.text_colored(theme::accent::GOLD, "Particle types");
    let mut picked_emitter = None;
    ui.child_window("##effect_emitters")
        .size([0.0, 110.0])
        .build(ui, || {
            for emitter in &effect.emitters {
                let label = format!(
                    "{:4}  {:28} events {}",
                    emitter.id,
                    emitter.name,
                    emitter.events.len()
                );
                let selected = editor.emitter_selected == Some(emitter.id);
                if ui.selectable_config(label).selected(selected).build() {
                    picked_emitter = Some(emitter.id);
                }
            }
            if effect.emitters.is_empty() {
                ui.text_disabled("No particle types");
            }
        });
    if let Some(id) = picked_emitter {
        editor.emitter_selected = Some(id);
        editor.event_selected = None;
        editor.field_selected = None;
    }

    let mut op: Option<EffectOp> = None;
    let selected_emitter = editor
        .emitter_selected
        .and_then(|id| effect.emitter(id))
        .cloned();
    if let Some(emitter) = selected_emitter {
        let emitter_id = emitter.id;
        ui.text_colored(
            theme::accent::MINT,
            format!("Particle {emitter_id}  {}", emitter.name),
        );
        if wide_button(ui, "Duplicate particle") {
            op = Some(EffectOp::DuplicateEmitter {
                emitter: emitter_id,
            });
        }
        ui.same_line();
        if wide_button(ui, "Remove particle") {
            op = Some(EffectOp::RemoveEmitter {
                emitter: emitter_id,
            });
        }
        ui.text_colored(theme::accent::GOLD, "Events");
        let mut picked_event = None;
        ui.child_window("##effect_events")
            .size([0.0, 90.0])
            .build(ui, || {
                for event in &emitter.events {
                    let label = format!("{:4}  {}", event.id, event.name);
                    let selected = editor.event_selected == Some(event.id);
                    if ui.selectable_config(label).selected(selected).build() {
                        picked_event = Some(event.id);
                    }
                }
                if emitter.events.is_empty() {
                    ui.text_disabled("No events");
                }
            });
        if let Some(id) = picked_event {
            editor.event_selected = Some(id);
            editor.field_selected = None;
        }
        let selected_event = editor
            .event_selected
            .and_then(|id| emitter.events.iter().find(|event| event.id == id))
            .cloned();
        if let Some(event) = &selected_event {
            ui.text_colored(
                theme::accent::MINT,
                format!("Event {}  {}", event.id, event.name),
            );
            if wide_button(ui, "Duplicate event") {
                op = Some(EffectOp::DuplicateEvent {
                    emitter: emitter_id,
                    event: event.id,
                });
            }
            ui.same_line();
            if wide_button(ui, "Remove event") {
                op = Some(EffectOp::RemoveEvent {
                    emitter: emitter_id,
                    event: event.id,
                });
            }
            ui.same_line();
            if wide_button(ui, "Particle fields") {
                editor.event_selected = None;
                editor.field_selected = None;
            }
        }
        let fields = selected_event
            .as_ref()
            .map(|event| event.fields.clone())
            .unwrap_or_else(|| emitter.fields.clone());
        ui.text_disabled(if selected_event.is_some() {
            "Event fields"
        } else {
            "Particle fields"
        });
        let mut picked_field = None;
        ui.child_window("##effect_fields")
            .size([0.0, 130.0])
            .build(ui, || {
                for field in &fields {
                    let label = format!(
                        "{:4}  {:?}  {}",
                        field.id,
                        field.kind,
                        effect_field_preview(field)
                    );
                    let selected = editor.field_selected == Some(field.id);
                    if ui.selectable_config(label).selected(selected).build() {
                        editor.field_selected = Some(field.id);
                        editor.field_int = field.as_int;
                        editor.field_float = field.as_float;
                        editor.field_vec3 = field.vec3;
                        editor.field_text = field.text.clone();
                        picked_field = Some(field.id);
                    }
                }
            });
        if let Some(field) = picked_field
            .and_then(|id| fields.iter().find(|field| field.id == id))
            .cloned()
        {
            if field.id == 1 {
                ui.text_disabled("Field 1 is the record id of the list and is read-only");
            } else {
                let payload = match field.kind {
                    FieldKind::Number => {
                        ui.input_int("Int##effect_field_int", &mut editor.field_int);
                        let mut value = None;
                        if wide_button(ui, "Set int") {
                            value = Some(editor.field_int.to_le_bytes().to_vec());
                        }
                        ui.input_float("Float##effect_field_float", &mut editor.field_float);
                        if wide_button(ui, "Set float") {
                            value = Some(editor.field_float.to_le_bytes().to_vec());
                        }
                        value
                    }
                    FieldKind::Vec3 => {
                        ui.input_float("X##effect_field_x", &mut editor.field_vec3[0]);
                        ui.input_float("Y##effect_field_y", &mut editor.field_vec3[1]);
                        ui.input_float("Z##effect_field_z", &mut editor.field_vec3[2]);
                        if wide_button(ui, "Set vec3") {
                            let mut value = Vec::with_capacity(12);
                            for axis in editor.field_vec3 {
                                value.extend_from_slice(&axis.to_le_bytes());
                            }
                            Some(value)
                        } else {
                            None
                        }
                    }
                    FieldKind::Text => {
                        ui.input_text("Text##effect_field_text", &mut editor.field_text)
                            .build();
                        if wide_button(ui, "Set text") {
                            Some(treovl_core::engine::format::write_length_prefixed_string(
                                &editor.field_text,
                            ))
                        } else {
                            None
                        }
                    }
                    FieldKind::Byte => {
                        ui.input_int("Byte##effect_field_byte", &mut editor.field_int);
                        if wide_button(ui, "Set byte") {
                            Some(vec![editor.field_int.clamp(0, 255) as u8])
                        } else {
                            None
                        }
                    }
                    _ => {
                        ui.text_disabled("Read-only field");
                        None
                    }
                };
                if let Some(payload) = payload {
                    op = Some(match &selected_event {
                        Some(event) => EffectOp::SetEventField {
                            emitter: emitter_id,
                            event: event.id,
                            field: field.id,
                            payload,
                        },
                        None => EffectOp::SetEmitterField {
                            emitter: emitter_id,
                            field: field.id,
                            payload,
                        },
                    });
                }
            }
        }
    }
    if let (Some(pack), Some(op)) = (editor.loaded.clone(), op) {
        actions.borrow_mut().push(GuiAction::EditEffect {
            pack,
            id: effect_id,
            op,
        });
    }
}

/// Sound actions: pick one of its events and rename it (field 2).
fn draw_actions_section(
    ui: &Ui,
    editor: &mut crate::state::EffectsEditorState,
    actions: &Rc<RefCell<Vec<GuiAction>>>,
) {
    use crate::state::ActionOp;
    ui.text_colored(theme::accent::GOLD, "Sound actions");
    let mut picked = None;
    ui.child_window("##effect_actions")
        .size([0.0, 90.0])
        .build(ui, || {
            for action in &editor.actions {
                let label = format!(
                    "{:10}  {:28} events {}",
                    action.global_id,
                    action.name,
                    action.events.len()
                );
                let selected = editor.action_selected == Some(action.global_id);
                if ui.selectable_config(label).selected(selected).build() {
                    picked = Some(action.global_id);
                }
            }
            if editor.actions.is_empty() {
                ui.text_disabled("No sound actions");
            }
        });
    if let Some(id) = picked {
        editor.action_selected = Some(id);
        editor.action_event_selected = None;
        editor.field_selected = None;
        if let Some(action) = editor.actions.iter().find(|action| action.global_id == id) {
            editor.action_name_input = action.name.clone();
            editor.action_flag_input = action.flag as i32;
            editor.action_max_sim = action.max_simultaneous.unwrap_or(0);
            editor.action_has_max = action.max_simultaneous.is_some();
            editor.action_next_delay = action.next_delay.unwrap_or(0.0);
            editor.action_has_delay = action.next_delay.is_some();
            editor.action_next_delay_spread = action.next_delay_spread.unwrap_or(0.0);
            editor.action_has_spread = action.next_delay_spread.is_some();
        }
    }
    let action = editor
        .action_selected
        .and_then(|id| editor.actions.iter().find(|action| action.global_id == id))
        .cloned();
    let Some(action) = action else {
        return;
    };
    ui.text_colored(
        theme::accent::MINT,
        format!(
            "Action {} | events {}",
            action.global_id,
            action.events.len()
        ),
    );
    ui.input_text("Name##action_name", &mut editor.action_name_input)
        .build();
    ui.input_int("Flag##action_flag", &mut editor.action_flag_input);
    ui.checkbox(
        "Has max simultaneous##action_has_max",
        &mut editor.action_has_max,
    );
    if editor.action_has_max {
        ui.input_int("Max simultaneous##action_max", &mut editor.action_max_sim);
    }
    ui.checkbox(
        "Has next delay##action_has_delay",
        &mut editor.action_has_delay,
    );
    if editor.action_has_delay {
        ui.input_float("Next delay##action_delay", &mut editor.action_next_delay);
    }
    ui.checkbox(
        "Has delay spread##action_has_spread",
        &mut editor.action_has_spread,
    );
    if editor.action_has_spread {
        ui.input_float(
            "Delay spread##action_spread",
            &mut editor.action_next_delay_spread,
        );
    }
    if wide_button(ui, "Save action properties")
        && let Some(pack) = editor.loaded.clone()
    {
        let name_payload =
            treovl_core::engine::format::write_length_prefixed_string(&editor.action_name_input);
        let mut queue = actions.borrow_mut();
        queue.push(GuiAction::EditActionOp {
            pack: pack.clone(),
            id: action.global_id,
            op: ActionOp::SetField {
                field: 21,
                payload: Some(name_payload),
            },
        });
        queue.push(GuiAction::EditActionOp {
            pack: pack.clone(),
            id: action.global_id,
            op: ActionOp::SetField {
                field: 23,
                payload: Some(vec![editor.action_flag_input.clamp(0, 255) as u8]),
            },
        });
        let max_payload = if editor.action_has_max {
            Some(editor.action_max_sim.to_le_bytes().to_vec())
        } else {
            None
        };
        queue.push(GuiAction::EditActionOp {
            pack: pack.clone(),
            id: action.global_id,
            op: ActionOp::SetProperty {
                field: 20,
                payload: max_payload,
            },
        });
        let delay_payload = if editor.action_has_delay {
            Some(editor.action_next_delay.to_le_bytes().to_vec())
        } else {
            None
        };
        queue.push(GuiAction::EditActionOp {
            pack: pack.clone(),
            id: action.global_id,
            op: ActionOp::SetProperty {
                field: 21,
                payload: delay_payload,
            },
        });
        let spread_payload = if editor.action_has_spread {
            Some(editor.action_next_delay_spread.to_le_bytes().to_vec())
        } else {
            None
        };
        queue.push(GuiAction::EditActionOp {
            pack,
            id: action.global_id,
            op: ActionOp::SetProperty {
                field: 22,
                payload: spread_payload,
            },
        });
    }
    let mut picked_event = None;
    ui.child_window("##action_events")
        .size([0.0, 90.0])
        .build(ui, || {
            for event in &action.events {
                let label = format!("{:4}  {}", event.id, event.name);
                let selected = editor.action_event_selected == Some(event.id);
                if ui.selectable_config(label).selected(selected).build() {
                    picked_event = Some(event.id);
                }
            }
        });
    if let Some(id) = picked_event {
        editor.action_event_selected = Some(id);
        editor.field_selected = action
            .events
            .iter()
            .find(|event| event.id == id)
            .map(|event| event.fields.first().map(|field| field.id).unwrap_or(0));
        if let Some(event) = action.events.iter().find(|event| event.id == id) {
            editor.field_text = event.name.clone();
            if let Some(field) = event.fields.first() {
                editor.field_int = field.as_int;
                editor.field_float = field.as_float;
                editor.field_vec3 = field.vec3;
                editor.field_text = field.text.clone();
            }
        }
    }
    let selected_event = editor
        .action_event_selected
        .and_then(|id| action.events.iter().find(|event| event.id == id))
        .cloned();
    if let Some(event) = &selected_event {
        ui.text_colored(
            theme::accent::MINT,
            format!("Event {}  {}", event.id, event.name),
        );
        if wide_button(ui, "Duplicate event")
            && let Some(pack) = editor.loaded.clone()
        {
            actions.borrow_mut().push(GuiAction::EditActionOp {
                pack,
                id: action.global_id,
                op: ActionOp::DuplicateEvent { event: event.id },
            });
        }
        ui.same_line();
        if wide_button(ui, "Remove event")
            && let Some(pack) = editor.loaded.clone()
        {
            actions.borrow_mut().push(GuiAction::EditActionOp {
                pack,
                id: action.global_id,
                op: ActionOp::RemoveEvent { event: event.id },
            });
        }
        ui.same_line();
        if wide_button(ui, "Event fields") {
            // keep selection, nothing to do
        }
    }
    let fields = selected_event
        .as_ref()
        .map(|event| event.fields.clone())
        .unwrap_or_default();
    if !fields.is_empty() {
        ui.text_disabled("Event fields");
        let mut picked_field = None;
        ui.child_window("##action_fields")
            .size([0.0, 130.0])
            .build(ui, || {
                for field in &fields {
                    let label = format!(
                        "{:4}  {:?}  {}",
                        field.id,
                        field.kind,
                        effect_field_preview(field)
                    );
                    let selected = editor.field_selected == Some(field.id);
                    if ui.selectable_config(label).selected(selected).build() {
                        editor.field_selected = Some(field.id);
                        editor.field_int = field.as_int;
                        editor.field_float = field.as_float;
                        editor.field_vec3 = field.vec3;
                        editor.field_text = field.text.clone();
                        picked_field = Some(field.id);
                    }
                }
            });
        if let Some(field_id) = picked_field
            .or(editor.field_selected)
            .and_then(|id| fields.iter().find(|field| field.id == id))
            .map(|field| field.id)
            && let Some(field) = fields.iter().find(|field| field.id == field_id).cloned()
        {
            if field.id == 1 {
                ui.text_disabled("Field 1 is the record id of the list and is read-only");
            } else {
                let payload = match field.kind {
                    treovl_core::engine::assets::logic::effect::FieldKind::Number => {
                        ui.input_int("Int##action_field_int", &mut editor.field_int);
                        let mut value = None;
                        if wide_button(ui, "Set int") {
                            value = Some(editor.field_int.to_le_bytes().to_vec());
                        }
                        ui.input_float("Float##action_field_float", &mut editor.field_float);
                        if wide_button(ui, "Set float") {
                            value = Some(editor.field_float.to_le_bytes().to_vec());
                        }
                        value
                    }
                    treovl_core::engine::assets::logic::effect::FieldKind::Vec3 => {
                        ui.input_float("X##action_field_x", &mut editor.field_vec3[0]);
                        ui.input_float("Y##action_field_y", &mut editor.field_vec3[1]);
                        ui.input_float("Z##action_field_z", &mut editor.field_vec3[2]);
                        if wide_button(ui, "Set vec3") {
                            let mut value = Vec::with_capacity(12);
                            for axis in editor.field_vec3 {
                                value.extend_from_slice(&axis.to_le_bytes());
                            }
                            Some(value)
                        } else {
                            None
                        }
                    }
                    treovl_core::engine::assets::logic::effect::FieldKind::Text => {
                        ui.input_text("Text##action_field_text", &mut editor.field_text)
                            .build();
                        if wide_button(ui, "Set text") {
                            Some(treovl_core::engine::format::write_length_prefixed_string(
                                &editor.field_text,
                            ))
                        } else {
                            None
                        }
                    }
                    treovl_core::engine::assets::logic::effect::FieldKind::Byte => {
                        ui.input_int("Byte##action_field_byte", &mut editor.field_int);
                        if wide_button(ui, "Set byte") {
                            Some(vec![editor.field_int.clamp(0, 255) as u8])
                        } else {
                            None
                        }
                    }
                    _ => {
                        ui.text_disabled("Read-only field");
                        None
                    }
                };
                if let (Some(payload), Some(event)) = (payload, selected_event.clone())
                    && let Some(pack) = editor.loaded.clone()
                {
                    actions.borrow_mut().push(GuiAction::EditActionOp {
                        pack,
                        id: action.global_id,
                        op: ActionOp::SetEventField {
                            event: event.id,
                            field: field.id,
                            payload,
                        },
                    });
                }
            }
        }
    }
    // Event name edit via field 2 (kept for convenience).
    if let Some(event) = selected_event {
        ui.input_text("Event name##action_event_name", &mut editor.field_text)
            .build();
        if wide_button(ui, "Set event name")
            && let Some(pack) = editor.loaded.clone()
        {
            let payload =
                treovl_core::engine::format::write_length_prefixed_string(&editor.field_text);
            actions.borrow_mut().push(GuiAction::EditAction {
                pack,
                id: action.global_id,
                event: event.id,
                field: 2,
                payload,
            });
        }
    }
}
