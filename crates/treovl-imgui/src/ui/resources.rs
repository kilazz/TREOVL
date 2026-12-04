//! Resource explorer list and JSON property collector.
use dear_imgui_rs::Ui;

use super::*;
pub(crate) struct ResourcesDraw<'a> {
    pub resources: &'a [ResourceEntry],
    pub selected: &'a mut Option<usize>,
    pub filter: &'a mut String,
    pub list_height: f32,
    pub character: Option<&'a treovl_core::engine::project::CharacterInfo>,
    pub character_filter: &'a mut bool,
    pub auto_filter: &'a mut usize,
}

pub(crate) fn draw_resources(ui: &Ui, p: &mut ResourcesDraw<'_>) {
    const KIND_FILTERS: &[&str] = &[
        "All", "Mesh", "Anim", "Audio", "Texture", "Shader", "FaceFX", "Event", "Param", "Object",
        "Other",
    ];
    ui.set_next_item_width(110.0);
    ui.combo("##kind_filter", &mut *p.auto_filter, KIND_FILTERS, |s| {
        std::borrow::Cow::Borrowed(*s)
    });
    ui.same_line();
    // Character filter is opt-in: by default the whole package is listed.
    if let Some(info) = p.character {
        let label = if *p.character_filter {
            format!("[x] Only: {}", info.name)
        } else {
            "[] All characters".to_owned()
        };
        if wide_button(ui, label) {
            *p.character_filter = !*p.character_filter;
        }
        ui.same_line();
    }
    // Filter stays fixed above the scrollable list.
    ui.input_text("##filter", p.filter)
        .hint("(?) Filter resources by name, ID or type...")
        .build();
    ui.separator();
    let list_h = p.list_height.max(60.0);
    let character = if *p.character_filter {
        p.character
    } else {
        None
    };
    let auto_filter = *p.auto_filter;
    ui.child_window("##resource_list")
        .size([0.0, list_h])
        .build(ui, || {
            draw_resource_list(
                ui,
                p.resources,
                p.selected,
                p.filter,
                character,
                auto_filter,
            )
        });
}

pub(crate) fn draw_resource_list(
    ui: &Ui,
    resources: &[ResourceEntry],
    selected: &mut Option<usize>,
    filter: &str,
    character: Option<&treovl_core::engine::project::CharacterInfo>,
    auto_filter: usize,
) {
    let f = filter.to_lowercase();
    for (idx, r) in resources.iter().enumerate() {
        if character.is_some_and(|c| !c.matches(&r.display_name)) {
            continue;
        }
        let kind = r.kind_name.to_lowercase();
        let wanted = match auto_filter {
            1 => kind.contains("mesh"),
            2 => kind.contains("animation clip"),
            3 => kind.contains("sound") || kind.contains("voice") || kind.contains("audio"),
            4 => kind.contains("texture") || kind.contains("cubemap"),
            5 => kind.contains("shader") || kind.contains("material"),
            6 => kind.contains("facefx"),
            7 => kind.contains("event marker"),
            8 => kind.contains("parameter"),
            9 => {
                kind.contains("model resource")
                    || kind.contains("mechanism")
                    || kind.contains("character")
                    || kind.contains("item")
                    || kind.contains("projectile")
            }
            10 => {
                !(kind.contains("mesh")
                    || kind.contains("animation clip")
                    || kind.contains("sound")
                    || kind.contains("texture")
                    || kind.contains("shader")
                    || kind.contains("parameter"))
            }
            _ => true,
        };
        if !wanted {
            continue;
        }
        if !f.is_empty()
            && !r.display_name.to_lowercase().contains(&f)
            && !r.kind_name.to_lowercase().contains(&f)
        {
            continue;
        }
        let icon = icons::resource_icon(&r.kind_name);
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
