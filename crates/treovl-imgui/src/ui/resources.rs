//! Resource explorer list and JSON property collector.
use dear_imgui_rs::Ui;

use super::*;
pub(crate) fn draw_resources(
    ui: &Ui,
    resources: &[ResourceEntry],
    selected: &mut Option<usize>,
    filter: &mut String,
    list_height: f32,
    character: Option<&treovl_core::engine::project::CharacterInfo>,
    character_filter: &mut bool,
) {
    // Character filter is opt-in: by default the whole package is listed.
    if let Some(info) = character {
        let label = if *character_filter {
            format!("[x] Only: {}", info.name)
        } else {
            "[] All characters".to_owned()
        };
        if ui.small_button(label) {
            *character_filter = !*character_filter;
        }
        ui.same_line();
    }
    // Filter stays fixed above the scrollable list.
    ui.input_text("##filter", filter)
        .hint("(?) Filter resources by name, ID or type...")
        .build();
    ui.separator();
    let list_h = list_height.max(60.0);
    ui.child_window("##resource_list")
        .size([0.0, list_h])
        .build(ui, || {
            draw_resource_list(
                ui,
                resources,
                selected,
                filter,
                if *character_filter { character } else { None },
            )
        });
}

pub(crate) fn draw_resource_list(
    ui: &Ui,
    resources: &[ResourceEntry],
    selected: &mut Option<usize>,
    filter: &str,
    character: Option<&treovl_core::engine::project::CharacterInfo>,
) {
    let f = filter.to_lowercase();
    for (idx, r) in resources.iter().enumerate() {
        if character.is_some_and(|c| !c.matches(&r.display_name)) {
            continue;
        }
        if !f.is_empty()
            && !r.display_name.to_lowercase().contains(&f)
            && !r.kind_name.to_lowercase().contains(&f)
        {
            continue;
        }
        let kind = r.kind_name.to_lowercase();
        let icon = if kind.contains("particle") || kind.contains("fire") {
            icons::KIND_PARTICLE
        } else if kind.contains("mesh") {
            icons::KIND_MESH
        } else if kind.contains("texture") {
            icons::KIND_TEXTURE
        } else if kind.contains("shader") {
            icons::KIND_SHADER
        } else {
            icons::KIND_DEFAULT
        };
        let label = format!(
            "[{}] {}\n       {} | {}",
            icon, r.display_name, r.kind_name, r.size
        );
        if ui
            .selectable_config(&label)
            .selected(*selected == Some(idx))
            .build()
        {
            *selected = Some(idx);
        }
    }
}

pub(crate) fn collect_props(v: &serde_json::Value, prefix: &str, out: &mut Vec<PropertyRow>) {
    match v {
        serde_json::Value::Object(map) => {
            for (k, val) in map {
                let key = if prefix.is_empty() {
                    k.clone()
                } else {
                    format!("{prefix}.{k}")
                };
                if val.is_object() || val.is_array() {
                    collect_props(val, &key, out);
                } else {
                    out.push(PropertyRow {
                        key,
                        value: val.to_string(),
                    });
                }
            }
        }
        serde_json::Value::Array(arr) => {
            for (i, val) in arr.iter().take(64).enumerate() {
                let key = format!("{prefix}[{i}]");
                if val.is_object() || val.is_array() {
                    collect_props(val, &key, out);
                } else {
                    out.push(PropertyRow {
                        key,
                        value: val.to_string(),
                    });
                }
            }
        }
        _ => {}
    }
}
