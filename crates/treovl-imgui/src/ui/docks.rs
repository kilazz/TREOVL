//! Modular, dockable panel layout (Blender-like).
//!
//! Every panel is a real ImGui window with a stable `WindowKey`, so it can be
//! dragged, tabbed together with another panel, or split off again.
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::OnceLock;

use dear_imgui_rs::{DockLayout, DockSplit, Ui, WindowKey};
use serde::Deserialize;

use super::workspace::{AnimationBar, draw_animation_bar, draw_viewport_content};
use super::*;

mod effects;
mod library;
mod map;
mod material;

use self::effects::draw_effects_tab;
use self::library::draw_library_tab;
use self::map::draw_map_panel;
use self::material::draw_material_editor;

struct Keys {
    outliner: WindowKey,
    viewport: WindowKey,
    studio: WindowKey,
    tools: WindowKey,
    native: WindowKey,
    inspector: WindowKey,
    timeline: WindowKey,
    log: WindowKey,
    workbench: WindowKey,
}

static KEYS: OnceLock<Keys> = OnceLock::new();

fn keys() -> &'static Keys {
    KEYS.get_or_init(|| Keys {
        outliner: WindowKey::new("asset_browser", "Asset Browser").expect("valid window key"),
        viewport: WindowKey::new("viewport", "3D Viewer").expect("valid window key"),
        studio: WindowKey::new("studio", "Studio Workspace").expect("valid window key"),
        tools: WindowKey::new("tools", "Tools").expect("valid window key"),
        native: WindowKey::new("native", "Native Editor").expect("valid window key"),
        inspector: WindowKey::new("properties", "Properties").expect("valid window key"),
        timeline: WindowKey::new("timeline", "Timeline / NLA").expect("valid window key"),
        log: WindowKey::new("log", "Terminal Log").expect("valid window key"),
        workbench: WindowKey::new("workbench", "Workbench").expect("valid window key"),
    })
}

pub(crate) fn default_layout() -> DockLayout {
    let k = keys();
    DockLayout::split(
        DockSplit::Left,
        0.22,
        DockLayout::tabs([&k.outliner]),
        DockLayout::split(
            DockSplit::Right,
            0.78,
            DockLayout::split(
                DockSplit::Up,
                0.72,
                DockLayout::tabs([&k.studio, &k.tools, &k.native, &k.viewport, &k.workbench]),
                DockLayout::tabs([&k.timeline, &k.log]),
            ),
            DockLayout::tabs([&k.inspector]),
        ),
    )
}

fn level_part_kind(part: &scene::LevelPart) -> &'static str {
    if part.name == "Terrain" {
        "Terrain"
    } else if part.name.starts_with("locator:") {
        "Locator"
    } else if part.name.starts_with("vfx:") {
        "Effect"
    } else if part.clip.is_some() || part.name.contains('/') {
        "Actor"
    } else {
        "Object"
    }
}

/// Live list of everything currently present in the 3D scene, grouped by the
/// object group (layer) of the map, like TowerHeart's Outliner. Each layer has
/// a visibility checkbox wired to the viewport's group switches.
#[allow(clippy::too_many_arguments)]
fn draw_level_explorer(
    ui: &Ui,
    scene: Option<&scene::SceneRenderer>,
    entities: &[SceneEntity],
    active_entity: Option<usize>,
    loaded_level: Option<&PathBuf>,
    filter: &mut String,
    selected_part: &mut Option<usize>,
    hidden_groups: &mut std::collections::BTreeSet<String>,
    actions: &Rc<RefCell<Vec<GuiAction>>>,
) {
    let parts: &[scene::LevelPart] = scene.map(|s| s.level_parts()).unwrap_or(&[]);
    if let Some(path) = loaded_level {
        ui.text_colored(
            theme::accent::MINT,
            path.file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| path.display().to_string()),
        );
    } else {
        ui.text_disabled("No level loaded");
    }
    ui.same_line();
    ui.text(format!("{} objects", parts.len()));
    ui.same_line();
    if wide_button(ui, "Clear Scene") {
        actions.borrow_mut().push(GuiAction::ClearLevel);
    }
    ui.input_text("##level_explorer_filter", filter)
        .hint("Filter by name or source...")
        .build();
    ui.separator();

    let needle = filter.trim().to_lowercase();
    let visible: Vec<usize> = parts
        .iter()
        .enumerate()
        .filter(|(_, p)| {
            needle.is_empty()
                || p.name.to_lowercase().contains(&needle)
                || p.detail.to_lowercase().contains(&needle)
                || level_part_kind(p).to_lowercase().contains(&needle)
        })
        .map(|(i, _)| i)
        .collect();

    ui.child_window("##level_explorer_list")
        .size([0.0, 260.0])
        .build(ui, || {
            if parts.is_empty() {
                ui.text_disabled("Scene is empty. Use Load Level or Add Mesh.");
                return;
            }
            if visible.is_empty() {
                ui.text_disabled("No objects match the filter.");
                return;
            }
            // Object groups in file order, each with its visibility switch.
            let mut groups: Vec<(String, Vec<usize>)> = Vec::new();
            for index in &visible {
                let part = &parts[*index];
                let name = if part.group.is_empty() {
                    "Whole map".to_string()
                } else {
                    part.group.clone()
                };
                match groups.iter_mut().find(|(group, _)| *group == name) {
                    Some((_, list)) => list.push(*index),
                    None => groups.push((name, vec![*index])),
                }
            }
            for (name, list) in groups {
                if name != "Whole map" {
                    let mut shown = !hidden_groups.contains(&name);
                    if ui.checkbox(format!("##group_{name}"), &mut shown) {
                        if shown {
                            hidden_groups.remove(&name);
                        } else {
                            hidden_groups.insert(name.clone());
                        }
                    }
                    ui.same_line();
                }
                if let Some(_node) = ui.tree_node(format!("{name} ({})", list.len())) {
                    for index in list {
                        let part = &parts[index];
                        let label = if part.detail.is_empty() {
                            part.name.clone()
                        } else {
                            format!(
                                "{}  |  {}  |  {}",
                                level_part_kind(part),
                                part.name,
                                part.detail
                            )
                        };
                        let _id = ui.push_id(index as i32);
                        if ui
                            .selectable_config(&label)
                            .selected(*selected_part == Some(index))
                            .build()
                        {
                            *selected_part = Some(index);
                        }
                        drop(_id);
                    }
                }
            }
            if !entities.is_empty()
                && let Some(_node) = ui.tree_node(format!("Scene entities ({})", entities.len()))
            {
                for (i, entity) in entities.iter().enumerate() {
                    let label = format!("{}  {}", entity.kind, entity.name);
                    let _id = ui.push_id(1000 + i as i32);
                    if ui
                        .selectable_config(&label)
                        .selected(active_entity == Some(i))
                        .build()
                    {
                        actions.borrow_mut().push(GuiAction::SelectEntity(i));
                    }
                    drop(_id);
                }
            }
        });

    ui.separator();
    if let Some(i) = *selected_part {
        if let Some(part) = parts.get(i) {
            ui.text_colored(theme::accent::GOLD, part.name.clone());
            ui.text(format!("Kind: {}", level_part_kind(part)));
            ui.text(format!(
                "Source: {}",
                if part.detail.is_empty() {
                    "-"
                } else {
                    &part.detail
                }
            ));
            ui.text(format!(
                "Position: [{:.1}, {:.1}, {:.1}]",
                part.position[0], part.position[1], part.position[2]
            ));
            ui.text(format!(
                "Verts: {} | Tris: {}",
                part.mesh.rest_positions.len(),
                part.mesh.indices.len() / 3
            ));
            ui.text(format!(
                "Material: {} | Textured: {}",
                part.material_id,
                if part.mesh.texture.is_some() {
                    "yes"
                } else {
                    "no"
                }
            ));
        } else {
            *selected_part = None;
        }
    } else if let Some(i) = active_entity {
        if let Some(entity) = entities.get(i) {
            ui.text_colored(theme::accent::GOLD, entity.name.clone());
            ui.text(format!("Kind: {}", entity.kind));
        }
    } else {
        ui.text_disabled("Select an object to inspect it.");
    }
}

#[derive(Deserialize)]
struct EngineClasses {
    classes: Vec<(String, String)>,
    #[serde(default)]
    vtables: std::collections::HashMap<String, serde_json::Value>,
    #[serde(default)]
    doc_facts: Vec<serde_json::Value>,
    #[serde(default)]
    vtable_index: std::collections::HashMap<String, String>,
    #[serde(default)]
    parent_index: std::collections::HashMap<String, Option<String>>,
    #[serde(default)]
    base_names: std::collections::HashMap<String, String>,
}

fn engine_classes() -> &'static EngineClasses {
    static CLASSES: std::sync::OnceLock<EngineClasses> = std::sync::OnceLock::new();
    CLASSES.get_or_init(|| {
        let embedded = include_str!("../../assets/engine_classes.json");
        let text = treovl_base::data::load_data("engine_classes.json", embedded);
        serde_json::from_str(&text)
            .or_else(|_| serde_json::from_str(embedded))
            .expect("embedded engine_classes.json must be valid")
    })
}

fn class_group(name: &str) -> &str {
    let rest = name.strip_prefix("TGC").unwrap_or(name);
    let stop = rest
        .find(|c: char| c.is_ascii_uppercase() && !matches!(c, 'I' | 'D'))
        .unwrap_or(rest.len());
    let head = &rest[..stop.max(2)];
    if head.len() < rest.len().min(4) {
        rest.get(..4).unwrap_or(head)
    } else {
        head
    }
}

/// Recovered engine type names from the shipped executable, grouped by family.
/// This is a name/address registry, not a recovered inheritance graph.
fn draw_class_browser(ui: &Ui, state: &mut ClassBrowserState) {
    let data = engine_classes();
    let needle = state.filter.trim().to_lowercase();
    ui.text(format!("{} engine types", data.classes.len()));
    ui.same_line();
    ascii_toggle(ui, "Addresses", &mut state.show_addresses);
    ui.same_line();
    ascii_toggle(ui, "Tree", &mut state.tree_view);
    ui.input_text("##class_filter", &mut state.filter)
        .hint("Filter by type name...")
        .build();
    ui.separator();

    let mut groups: std::collections::BTreeMap<&str, Vec<usize>> =
        std::collections::BTreeMap::new();
    for (i, (name, _)) in data.classes.iter().enumerate() {
        if !needle.is_empty() && !name.to_lowercase().contains(&needle) {
            continue;
        }
        groups.entry(class_group(name)).or_default().push(i);
    }
    ui.child_window("##class_tree")
        .size([0.0, 380.0])
        .build(ui, || {
            if groups.is_empty() {
                ui.text_disabled("No matching engine types.");
            }
            if state.tree_view {
                // Inheritance view built entirely from engine_classes.json.
                let mut children: std::collections::BTreeMap<String, Vec<String>> =
                    std::collections::BTreeMap::new();
                for (name, _) in &data.classes {
                    if !needle.is_empty() && !name.to_lowercase().contains(&needle) {
                        continue;
                    }
                    let parent = data
                        .vtables
                        .get(name)
                        .and_then(|v| v.get("base").and_then(|b| b.as_str()))
                        .or_else(|| data.parent_index.get(name).and_then(|v| v.as_deref()))
                        .filter(|b| !b.starts_with("0x") || *b == "0x95a4ec")
                        .unwrap_or("base 0x95a4ec (unnamed)");
                    children
                        .entry(parent.to_string())
                        .or_default()
                        .push(name.clone());
                }
                let root_label = format!(
                    "{} (0x95a4ec)",
                    data.base_names
                        .get("0x95a4ec")
                        .map(|s| s.as_str())
                        .unwrap_or("base")
                );
                if let Some(_node) = ui.tree_node(format!(
                    "{root_label} ({})",
                    children.get("base 0x95a4ec (unnamed)").map_or(0, Vec::len)
                )) {
                    let nodes = children
                        .remove("base 0x95a4ec (unnamed)")
                        .unwrap_or_default();
                    for name in nodes {
                        if let Some(i) = data.classes.iter().position(|(n, _)| n == &name) {
                            let _id = ui.push_id(i as i32);
                            if ui
                                .selectable_config(&name)
                                .selected(state.selected == Some(i))
                                .build()
                            {
                                state.selected = Some(i);
                            }
                            drop(_id);
                        }
                    }
                }
                for (parent, nodes) in children {
                    let Some(_node) = ui.tree_node(format!("{parent} ({})", nodes.len())) else {
                        continue;
                    };
                    for name in nodes {
                        if let Some(i) = data.classes.iter().position(|(n, _)| n == &name) {
                            let _id = ui.push_id(5000 + i as i32);
                            if ui
                                .selectable_config(&name)
                                .selected(state.selected == Some(i))
                                .build()
                            {
                                state.selected = Some(i);
                            }
                            drop(_id);
                        }
                    }
                }
            } else {
                for (group, indices) in groups {
                    let Some(_node) = ui.tree_node(format!("{group} ({})", indices.len())) else {
                        continue;
                    };
                    for i in indices {
                        let (name, address) = &data.classes[i];
                        let label = if state.show_addresses {
                            format!("{name}  @ {address}")
                        } else {
                            name.clone()
                        };
                        let _id = ui.push_id(i as i32);
                        if ui
                            .selectable_config(&label)
                            .selected(state.selected == Some(i))
                            .build()
                        {
                            state.selected = Some(i);
                        }
                        drop(_id);
                    }
                }
            }
            let doc_matches: Vec<usize> = data
                .doc_facts
                .iter()
                .enumerate()
                .filter(|(_, f)| {
                    let name = f.get("name").and_then(|v| v.as_str()).unwrap_or("");
                    needle.is_empty() || name.to_lowercase().contains(&needle)
                })
                .map(|(i, _)| i)
                .collect();
            if !doc_matches.is_empty()
                && let Some(_node) = ui.tree_node(format!("Doc RE facts ({})", doc_matches.len()))
            {
                for i in doc_matches {
                    let fact = &data.doc_facts[i];
                    let name = fact.get("name").and_then(|v| v.as_str()).unwrap_or("?");
                    let _id = ui.push_id(10000 + i as i32);
                    if ui
                        .selectable_config(name)
                        .selected(state.doc_selected == Some(i))
                        .build()
                    {
                        state.doc_selected = Some(i);
                        state.selected = None;
                    }
                    drop(_id);
                }
            }
        });

    ui.separator();
    if let Some(i) = state.doc_selected {
        if let Some(fact) = data.doc_facts.get(i) {
            ui.text_colored(
                theme::accent::GOLD,
                fact.get("name").and_then(|v| v.as_str()).unwrap_or("?"),
            );
            if let Some(a) = fact.get("address").and_then(|v| v.as_str()) {
                ui.text(format!("Address: {a}"));
            }
            if let Some(v) = fact.get("vtable").and_then(|v| v.as_str()) {
                ui.text(format!("Vtable: {v}"));
            }
            if let Some(v) = fact.get("verified").and_then(|v| v.as_str()) {
                ui.text_colored(theme::accent::MINT, format!("Verified: {v}"));
            }
            if let Some(n) = fact.get("note").and_then(|v| v.as_str()) {
                ui.text_wrapped(n);
            }
        }
    } else if let Some(i) = state.selected {
        if let Some((name, address)) = data.classes.get(i) {
            ui.text_colored(theme::accent::GOLD, name.clone());
            ui.text(format!("String address: {address}"));
            let detailed = data.vtables.get(name);
            let vtable_addr = detailed
                .and_then(|vt| vt.get("address").and_then(|v| v.as_str()))
                .or_else(|| data.vtable_index.get(name).map(|v| v.as_str()));
            if let Some(vtable_addr) = vtable_addr {
                let base = detailed
                    .and_then(|vt| vt.get("base").and_then(|v| v.as_str()))
                    .unwrap_or("unknown");
                ui.text_colored(
                    theme::accent::MINT,
                    format!("vtable: {vtable_addr}  base: {base}"),
                );
                if let Some(candidate) =
                    detailed.and_then(|vt| vt.get("base_candidate").and_then(|v| v.as_str()))
                {
                    ui.text(format!("Base name candidate: {candidate}"));
                }
                if let Some(sib) =
                    detailed.and_then(|vt| vt.get("sibling").and_then(|v| v.as_str()))
                {
                    ui.text(format!(
                        "Shares {} vtable slots with {sib}",
                        detailed
                            .and_then(|vt| vt.get("shared_slots").and_then(|v| v.as_u64()))
                            .unwrap_or(0)
                    ));
                }
                if let Some(other) = detailed
                    .and_then(|vt| vt.get("shared_with_TGCTerrain").and_then(|v| v.as_u64()))
                {
                    ui.text(format!("Shares {other} vtable slots with TGCTerrain"));
                }
            } else {
                ui.text_disabled("No vtable recovered for this type.");
            }
            ui.text_disabled(format!(
                "Base {} identified from its name getter at 0x95a518.",
                data.base_names
                    .get("0x95a4ec")
                    .map(|s| s.as_str())
                    .unwrap_or("0x95a4ec")
            ));
        }
    } else {
        ui.text_disabled("Select a type to inspect it.");
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_docked_workspace(
    ui: &Ui,
    resources: &[ResourceEntry],
    selected: &mut Option<usize>,
    filter: &mut String,
    character_index: &treovl_core::engine::project::CharacterIndex,
    selected_character: &mut Option<usize>,
    viewport_settings: &mut ViewportSettings,
    actions: &Rc<RefCell<Vec<GuiAction>>>,
    project: Option<&PathBuf>,
    is_busy: bool,
    progress_value: f32,
    progress_label: &str,
    on_view: &dyn Fn(u8),
    on_frame: &dyn Fn(),
    on_add: &dyn Fn(u8),
    on_reset_transform: &dyn Fn(),
    on_dup: &dyn Fn(),
    on_del: &dyn Fn(),
    on_load_anim: &dyn Fn(),
    on_load_texture: &dyn Fn(),
    on_load_mesh: &dyn Fn(),
    scene: Option<&scene::SceneRenderer>,
    scene_tex: Option<dear_imgui_wgpu::ExternalTextureId>,
    scene_info: Option<(bool, f32, f32, f32)>,
    face_info: Option<(f32, f32, f32)>,
    bold_font: Option<dear_imgui_rs::FontId>,
    mono_font: Option<dear_imgui_rs::FontId>,
    log: &Rc<RefCell<LogBuffer>>,
    tex_preview: &mut TexturePreview,
    material_editor: &mut MaterialEditorState,
    class_browser: &mut ClassBrowserState,
    mesh_stats: &mut MeshStatsCache,
    rig_cache: &mut RigCache,
    facefx_cache: &mut FaceFxCache,
    transform: &mut [[f32; 3]; 3],
    on_update_transform: &dyn Fn(),
    entities: &[SceneEntity],
    active_entity: Option<usize>,
    loaded_level: Option<&PathBuf>,
    map_editor: &mut crate::state::MapEditorState,
    level_explorer_filter: &mut String,
    selected_level_part: &mut Option<usize>,
    catalog: &i18n::Catalog,
    on_orbit: &dyn Fn(f32, f32),
    on_zoom: &dyn Fn(f32),
    on_pan: &dyn Fn(f32, f32, f32),

    on_select_object: &dyn Fn(),
    on_toggle_play: &dyn Fn(),
    on_set_time: &dyn Fn(f32),
    active_toolbox_tab: &mut usize,
    native_leaves: &[NativeLeaf],
    native_filter: &mut String,
    native_leaf: Option<&treovl_core::engine::container::native_edit::NativeLeaf>,
    selected_native: &mut Option<usize>,
    element_hex: &mut String,
    element_msg: &mut String,
    on_open_leaf: &dyn Fn(usize),
    on_apply_element: &dyn Fn(usize, String),
    on_restore_element: &dyn Fn(usize),
    level_logic: Option<&crate::state::LevelLogic>,
    cutscene_editor: &mut crate::state::CutsceneEditorState,
    asset_library: &treovl_core::engine::project::AssetLibrary,
    library_root: Option<&PathBuf>,
    library_filter: &mut String,
    localization_filter: &mut String,
    library_kind: &mut treovl_core::engine::project::LibraryKind,
    effects_editor: &mut crate::state::EffectsEditorState,
    selected_quest: &mut Option<usize>,
    selected_library_asset: &mut Option<usize>,
    quest_edit_fields: &mut [String; 4],
    quest_edit_stage: &mut String,
    quest_edit_loaded: &mut Option<usize>,
) {
    // The dockspace is submitted once at frame start over the main viewport
    // (see draw_ui). Panels below are real dockable windows; no declarative
    // layout is applied because re-parenting already-submitted windows aborts
    // inside Dear ImGui. Drag a tab to dock it anywhere.
    let k = keys();

    // imgui.ini persists the user-resized height; force enough room for the
    // MARK / LM / MSK / TIDX rows so the debug controls are never hidden.
    ui.window(k.studio.label("Studio Workspace"))
        .size([1100.0, 460.0], dear_imgui_rs::Condition::Always)
        .build(|| {
            super::workspace::draw_workspace_progress(ui, is_busy, progress_value, progress_label);
            draw_object_toolbar(
                ui,
                viewport_settings,
                actions,
                scene.and_then(|s| s.hdri_name()),
                on_view,
                on_frame,
                on_add,
                on_reset_transform,
                on_dup,
                on_del,
                on_load_anim,
                on_load_texture,
            );
        });

    // No explicit size: ImGui fits the window to its content, so no empty
    // area is left under the last button row.
    ui.window(k.tools.label("Tools")).build(|| {
        super::toolbox::draw_toolbox(ui, active_toolbox_tab, actions, catalog);
    });

    ui.window(k.native.label("Native Editor")).build(|| {
        draw_native_editor(
            ui,
            native_leaves,
            native_filter,
            native_leaf,
            selected_native,
            element_hex,
            element_msg,
            mono_font,
            on_open_leaf,
            on_apply_element,
            on_restore_element,
        );
    });

    ui.window(k.outliner.label("Asset Browser")).build(|| {
        draw_resources(
            ui,
            &mut ResourcesDraw {
                resources,
                selected,
                filter,
                list_height: ui.content_region_avail()[1].max(60.0),
                character: selected_character.and_then(|i| character_index.characters.get(i)),
                character_filter: &mut viewport_settings.flags.character_filter,
                auto_filter: &mut viewport_settings.auto_filter,
            },
        );
    });

    ui.window(k.viewport.label("3D Viewer")).build(|| {
        let avail = ui.content_region_avail();
        let view_size = [avail[0].max(64.0), avail[1].max(64.0)];
        viewport_settings.view_size = view_size;
        let view_pos = ui.cursor_screen_pos();
        viewport_settings.view_screen_pos = view_pos;
        let view_local = ui.cursor_pos();
        draw_viewport_content(
            ui,
            scene_tex,
            view_pos,
            view_size,
            view_local,
            selected,
            resources,
            scene,
            viewport_settings,
            selected_level_part,
            on_orbit,
            on_zoom,
            on_pan,
            on_select_object,
            &|entity_id, delta| {
                actions
                    .borrow_mut()
                    .push(GuiAction::MoveLevelPart { entity_id, delta });
            },
            &|entity_id, axis, angle| {
                actions.borrow_mut().push(GuiAction::RotateLevelPart {
                    entity_id,
                    axis,
                    angle,
                });
            },
        );
    });

    ui.window(k.inspector.label("Properties")).build(|| {
        bold_text(
            ui,
            bold_font,
            theme::accent::GOLD,
            &catalog.tr("ui.imgui.inspector"),
        );
        ui.separator();
        draw_inspector(
            ui,
            resources,
            *selected,
            project,
            on_load_mesh,
            scene,
            viewport_settings,
            actions,
            tex_preview,
            mesh_stats,
            rig_cache,
            facefx_cache,
            character_index,
            selected_character,
            entities,
            active_entity,
            catalog,
        );
        let _ = transform;
        let _ = on_update_transform;
    });

    ui.window(k.timeline.label("Timeline / NLA")).build(|| {
        draw_animation_bar(
            ui,
            &AnimationBar {
                scene_info,
                face_info,
                scene,
                actions,
                viewport_settings,
                on_toggle_play,
                on_set_time,
                anim_h: ui.content_region_avail()[1].max(80.0),
            },
        );
    });

    ui.window(k.log.label("Terminal Log")).build(|| {
        draw_log(ui, log, mono_font);
    });

    // CE-style workbench: one dockable window with the tabs a level editor
    // expects. Every tab renders the same real panels as the classic layout.
    ui.window(k.workbench.label("Workbench"))
        .size([420.0, 240.0], dear_imgui_rs::Condition::FirstUseEver)
        .build(|| {
            if let Some(tabs) = ui.tab_bar("##ce_workbench") {
                if let Some(tab) = ui.tab_item("Create Object") {
                    ui.text_colored(theme::accent::GOLD, "Add to scene");
                    ui.separator();
                    if ui.button_with_size("Add Mesh", [110.0, 24.0]) {
                        actions.borrow_mut().push(GuiAction::CharacterAddPart);
                    }
                    ui.same_line();
                    if ui.button_with_size("Auto Assemble", [110.0, 24.0]) {
                        actions.borrow_mut().push(GuiAction::CharacterAutoAssemble);
                    }
                    ui.same_line();
                    if ui.button_with_size("Clear", [70.0, 24.0]) {
                        actions.borrow_mut().push(GuiAction::CharacterClear);
                    }
                    ui.separator();
                    if ui.button_with_size("Load Level...", [110.0, 24.0])
                        && let Some(path) = crate::dialogs::pick_file("Overlord Map", &["omp"])
                    {
                        actions.borrow_mut().push(GuiAction::LoadLevel { path });
                    }
                    ui.same_line();
                    if ui.button_with_size("Unpack Deps...", [120.0, 24.0])
                        && let Some(path) = crate::dialogs::pick_file("Overlord Map", &["omp"])
                    {
                        actions
                            .borrow_mut()
                            .push(GuiAction::UnpackLevelDependencies { omp_path: path });
                    }
                    ui.separator();
                    ui.text_disabled("Level Explorer is a separate tab");
                    tab.end();
                }
                if let Some(tab) = ui.tab_item("Level Explorer") {
                    draw_level_explorer(
                        ui,
                        scene,
                        entities,
                        active_entity,
                        loaded_level,
                        level_explorer_filter,
                        selected_level_part,
                        &mut viewport_settings.hidden_groups,
                        actions,
                    );
                    tab.end();
                }
                if let Some(tab) = ui.tab_item("Map") {
                    draw_map_panel(
                        ui,
                        loaded_level,
                        map_editor,
                        entities,
                        actions,
                        asset_library,
                    );
                    tab.end();
                }
                if let Some(tab) = ui.tab_item("Material Editor") {
                    draw_material_editor(
                        ui,
                        project,
                        asset_library,
                        scene,
                        loaded_level,
                        material_editor,
                        actions,
                    );
                    tab.end();
                }
                if let Some(tab) = ui.tab_item("Class Browser") {
                    draw_class_browser(ui, class_browser);
                    tab.end();
                }
                if let Some(tab) = ui.tab_item("Logic") {
                    if let Some(logic) = level_logic {
                        ui.text_colored(
                            theme::accent::GOLD,
                            format!(
                                "Cutscenes: {} | Quest conditions: {}",
                                logic.cutscenes.len(),
                                logic.quests.len()
                            ),
                        );
                        ui.separator();
                        for (i, seq) in logic.cutscenes.iter().enumerate() {
                            let _id = ui.push_id(i as i32);
                            if let Some(_node) = ui.tree_node(seq.id.clone()) {
                                for ev in &seq.events {
                                    ui.text(format!(
                                        "  {} - {}",
                                        ev.name,
                                        ev.description.as_deref().unwrap_or("")
                                    ));
                                    for track in &ev.tracks {
                                        let mut line =
                                            format!("    [{}] {}", track.track_type, track.label);
                                        if let Some(time) = track.time {
                                            line += &format!("  t={time:.2}s");
                                        }
                                        if let Some(duration) = track.duration {
                                            line += &format!("  +{duration:.2}s");
                                        }
                                        if let Some(camera) = track.camera_id {
                                            line += &format!("  cam={camera}");
                                        }
                                        if let Some(subject) = &track.subject {
                                            line += &format!("  {subject}");
                                        }
                                        if let Some(animation) = &track.animation {
                                            line += &format!("  anim={animation}");
                                        }
                                        ui.text_colored(theme::accent::MINT, line);
                                        if let Some(camera_id) = track.camera_id
                                            && let Some(camera) = logic
                                                .cameras
                                                .iter()
                                                .find(|c| c.id == camera_id && c.has_transform)
                                        {
                                            if wide_button(ui, "Look") {
                                                actions.borrow_mut().push(
                                                    GuiAction::LookThroughCamera {
                                                        position: [
                                                            camera.position.x,
                                                            camera.position.y,
                                                            camera.position.z,
                                                        ],
                                                        forward: [
                                                            camera.forward.x,
                                                            camera.forward.y,
                                                            camera.forward.z,
                                                        ],
                                                    },
                                                );
                                            }
                                            ui.same_line();
                                            ui.text_disabled(&camera.name);
                                        }
                                        if let Some(script) = &track.script_code {
                                            ui.text_wrapped(script);
                                        }
                                    }
                                }
                            }
                            drop(_id);
                        }
                        if !logic.cutscenes.is_empty() {
                            ui.separator();
                            ui.text_colored(theme::accent::GOLD, "Cutscene timeline (read-only)");
                            ui.child_window("##cutscene_timeline")
                                .size([0.0, 160.0])
                                .build(ui, || {
                                    for seq in &logic.cutscenes {
                                        let mut rows: Vec<(f32, String)> = Vec::new();
                                        for ev in &seq.events {
                                            for track in &ev.tracks {
                                                rows.push((
                                                    track.time.unwrap_or(0.0),
                                                    format!(
                                                        "[{}] {} {}",
                                                        ev.name, track.track_type, track.label
                                                    ),
                                                ));
                                            }
                                        }
                                        rows.sort_by(|a, b| a.0.total_cmp(&b.0));
                                        if rows.is_empty() {
                                            continue;
                                        }
                                        ui.text_colored(theme::accent::MINT, seq.id.clone());
                                        for (time, label) in rows {
                                            ui.text(format!("{time:7.2}s  {label}"));
                                        }
                                    }
                                });
                        }
                        ui.separator();
                        for (i, quest) in logic.quests.iter().enumerate() {
                            let _id = ui.push_id(1000 + i as i32);
                            if let Some(_node) = ui.tree_node(quest.context.clone()) {
                                ui.text_colored(
                                    theme::accent::MINT,
                                    quest.event_tag.as_deref().unwrap_or("no event tag"),
                                );
                                ui.text_wrapped(&quest.lua_condition);
                            }
                            drop(_id);
                        }
                        if loaded_level.is_some() {
                            ui.separator();
                            ui.text_colored(theme::accent::GOLD, "Cutscene editor");
                            let body = cutscene_editor.body_index.max(0) as usize;
                            let track = cutscene_editor.track_index.max(0) as usize;
                            let event = cutscene_editor.event_index.max(0) as usize;
                            ui.input_int("body##cutscene_body", &mut cutscene_editor.body_index);
                            ui.input_int("track##cutscene_track", &mut cutscene_editor.track_index);
                            ui.input_int("event##cutscene_event", &mut cutscene_editor.event_index);
                            ui.input_text("##cutscene_name", &mut cutscene_editor.name_input)
                                .build();
                            ui.input_text(
                                "track title##cutscene_title",
                                &mut cutscene_editor.track_title,
                            )
                            .build();
                            ui.input_text_multiline(
                                "script##cutscene_script",
                                &mut cutscene_editor.script_input,
                                [0.0, 80.0],
                            )
                            .build();
                            ui.input_int(
                                "camera id##cutscene_camera",
                                &mut cutscene_editor.camera_id,
                            );
                            ui.input_float("time##cutscene_time", &mut cutscene_editor.time_input);
                            ui.input_int(
                                "order (-1 = shipped default)##cutscene_order",
                                &mut cutscene_editor.order_input,
                            );
                            if wide_button(ui, "Add body") {
                                let name = if cutscene_editor.name_input.is_empty() {
                                    "CS".to_string()
                                } else {
                                    cutscene_editor.name_input.clone()
                                };
                                actions
                                    .borrow_mut()
                                    .push(crate::state::GuiAction::CutsceneOp(
                                        crate::state::CutsceneOp::AddBody { name },
                                    ));
                            }
                            if wide_button(ui, "Remove body") {
                                actions
                                    .borrow_mut()
                                    .push(crate::state::GuiAction::CutsceneOp(
                                        crate::state::CutsceneOp::RemoveBody { body },
                                    ));
                            }
                            if wide_button(ui, "Rename body") {
                                actions
                                    .borrow_mut()
                                    .push(crate::state::GuiAction::CutsceneOp(
                                        crate::state::CutsceneOp::RenameBody {
                                            body,
                                            name: cutscene_editor.name_input.clone(),
                                        },
                                    ));
                            }
                            if wide_button(ui, "Set camera") {
                                actions
                                    .borrow_mut()
                                    .push(crate::state::GuiAction::CutsceneOp(
                                        crate::state::CutsceneOp::SetCamera {
                                            body,
                                            camera_id: cutscene_editor.camera_id.max(0) as u32,
                                        },
                                    ));
                            }
                            if wide_button(ui, "Add track") {
                                let title = if cutscene_editor.track_title.is_empty() {
                                    "START".to_string()
                                } else {
                                    cutscene_editor.track_title.clone()
                                };
                                actions
                                    .borrow_mut()
                                    .push(crate::state::GuiAction::CutsceneOp(
                                        crate::state::CutsceneOp::AddTrack { body, title },
                                    ));
                            }
                            if wide_button(ui, "Remove track") {
                                actions
                                    .borrow_mut()
                                    .push(crate::state::GuiAction::CutsceneOp(
                                        crate::state::CutsceneOp::RemoveTrack { body, track },
                                    ));
                            }
                            if wide_button(ui, "Add event") {
                                actions
                                    .borrow_mut()
                                    .push(crate::state::GuiAction::CutsceneOp(
                                        crate::state::CutsceneOp::AddEvent {
                                            body,
                                            track,
                                            time: cutscene_editor.time_input,
                                            order: (cutscene_editor.order_input >= 0)
                                                .then_some(cutscene_editor.order_input),
                                        },
                                    ));
                            }
                            if wide_button(ui, "Remove event") {
                                actions
                                    .borrow_mut()
                                    .push(crate::state::GuiAction::CutsceneOp(
                                        crate::state::CutsceneOp::RemoveEvent {
                                            body,
                                            track,
                                            event,
                                        },
                                    ));
                            }
                            if wide_button(ui, "Set event time") {
                                actions
                                    .borrow_mut()
                                    .push(crate::state::GuiAction::CutsceneOp(
                                        crate::state::CutsceneOp::SetEventTime {
                                            body,
                                            track,
                                            event,
                                            time: cutscene_editor.time_input,
                                        },
                                    ));
                            }
                            if wide_button(ui, "Set event order") {
                                let order = if cutscene_editor.order_input >= 0 {
                                    cutscene_editor.order_input
                                } else {
                                    (event as i32) * 2
                                };
                                actions
                                    .borrow_mut()
                                    .push(crate::state::GuiAction::CutsceneOp(
                                        crate::state::CutsceneOp::SetEventOrder {
                                            body,
                                            track,
                                            event,
                                            order,
                                        },
                                    ));
                            }
                            if wide_button(ui, "Set script") {
                                actions
                                    .borrow_mut()
                                    .push(crate::state::GuiAction::CutsceneOp(
                                        crate::state::CutsceneOp::SetScript {
                                            body,
                                            track,
                                            event,
                                            source: cutscene_editor.script_input.clone(),
                                        },
                                    ));
                            }
                            if wide_button(ui, "Undo") && !cutscene_editor.undo_stack.is_empty() {
                                actions
                                    .borrow_mut()
                                    .push(crate::state::GuiAction::UndoCutscene);
                            }
                            if wide_button(ui, "Redo") && !cutscene_editor.redo_stack.is_empty() {
                                actions
                                    .borrow_mut()
                                    .push(crate::state::GuiAction::RedoCutscene);
                            }
                            ui.text_disabled("Saves back to the loaded .omp");
                        }
                        // Disassemble a raw D3D9 token-stream shader
                        if wide_button(ui, "Disassemble shader")
                            && let Some(file) =
                                crate::dialogs::pick_file("shader", &["bin", "dxbc", "psp", "fx"])
                        {
                            actions
                                .borrow_mut()
                                .push(crate::state::GuiAction::DisassembleShader { file });
                        }
                        // rewriteCell on a SpreadsheetML workbook (formats/text)
                        ui.separator();
                        ui.text_colored(theme::accent::GOLD, "rewriteCell");
                        ui.input_int(
                            "row##rewrite_cell_row",
                            &mut cutscene_editor.rewrite_cell_row,
                        );
                        ui.input_int(
                            "col##rewrite_cell_col",
                            &mut cutscene_editor.rewrite_cell_column,
                        );
                        ui.input_text(
                            "text##rewrite_cell_text",
                            &mut cutscene_editor.rewrite_cell_text,
                        )
                        .build();
                        if wide_button(ui, "Rewrite cell")
                            && let Some(file) = crate::dialogs::pick_file("workbook", &["xml"])
                        {
                            actions
                                .borrow_mut()
                                .push(crate::state::GuiAction::RewriteCell {
                                    file,
                                    row: cutscene_editor.rewrite_cell_row.max(0) as usize,
                                    column: cutscene_editor.rewrite_cell_column.max(0) as usize,
                                    text: cutscene_editor.rewrite_cell_text.clone(),
                                });
                        }
                    } else {
                        ui.text_disabled("Load an .omp to inspect its logic");
                    }
                    tab.end();
                }
                if let Some(tab) = ui.tab_item("Effects") {
                    draw_effects_tab(ui, effects_editor, library_root, actions);
                    tab.end();
                }
                if let Some(tab) = ui.tab_item("Library") {
                    draw_library_tab(
                        ui,
                        asset_library,
                        library_root,
                        library_filter,
                        localization_filter,
                        library_kind,
                        selected_quest,
                        selected_library_asset,
                        quest_edit_fields,
                        quest_edit_stage,
                        quest_edit_loaded,
                        &mut viewport_settings.asset_source_packs,
                        actions,
                    );
                    tab.end();
                }
                tabs.end();
            }
        });
}
