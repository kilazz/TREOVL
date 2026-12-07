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

fn material_paths(
    project: Option<&PathBuf>,
    library: &treovl_core::engine::project::AssetLibrary,
) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let mut roots = Vec::new();
    if let Some(p) = project {
        roots.push(p.join("edit").join("materials"));
    }
    if let Ok(projects) = std::fs::read_dir(&library.root) {
        for dir in projects.flatten() {
            roots.push(dir.path().join("edit").join("materials"));
        }
    }
    for root in roots {
        if let Ok(entries) = std::fs::read_dir(root) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_file() && path.extension().and_then(|e| e.to_str()) == Some("json") {
                    files.push(path);
                }
            }
        }
    }
    // Pack-backed libraries: material records are opened from the archive.
    for asset in &library.assets {
        if asset.kind == treovl_core::engine::project::LibraryKind::Material
            && matches!(
                asset.backing,
                treovl_core::engine::project::AssetBacking::Pack { .. }
            )
        {
            files.push(asset.chunk_path.clone());
        }
    }
    files.sort();
    files.dedup();
    files
}

/// Material document of one path: a JSON projection on disk, or the record of
/// a pack exported to the same JSON shape.
fn read_material_document(
    library: &treovl_core::engine::project::AssetLibrary,
    path: &Path,
) -> Option<serde_json::Value> {
    if path.is_file() {
        let text = std::fs::read_to_string(path).ok()?;
        return serde_json::from_str(&text).ok();
    }
    let asset = library.asset_for_path(path)?;
    let bytes = library.read_asset(asset)?;
    let text =
        treovl_core::engine::assets::media::material::export_material_to_json(&bytes).ok()?;
    serde_json::from_str(&text).ok()
}

fn material_slot(doc: &serde_json::Value, id: u64, role: &str) -> Option<(usize, String, String)> {
    let blocks = doc.get("blocks")?.as_array()?;
    let index = blocks.iter().position(|b| {
        b.get("id").and_then(|v| v.as_u64()) == Some(id)
            || b.get("role")
                .and_then(|v| v.as_str())
                .is_some_and(|r| r.to_lowercase().contains(role))
    })?;
    let block = &blocks[index];
    Some((
        index,
        block
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string(),
        block
            .get("ptr")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string(),
    ))
}

fn find_texture_file(project_dir: &Path, name: &str) -> Option<PathBuf> {
    if name.is_empty() {
        return None;
    }
    let tag = treovl_core::engine::project::normalize_asset_tag(name);
    let dir = project_dir.join("edit").join("textures");
    std::fs::read_dir(dir).ok()?.flatten().find_map(|entry| {
        let path = entry.path();
        if path.is_file()
            && treovl_core::engine::project::normalize_asset_tag(
                &path.file_name().unwrap_or_default().to_string_lossy(),
            ) == tag
        {
            Some(path)
        } else {
            None
        }
    })
}

fn refresh_material_preview(
    preview: &mut TexturePreview,
    path: Option<&PathBuf>,
    library: &treovl_core::engine::project::AssetLibrary,
) {
    let path_text = path.map(|p| p.display().to_string()).unwrap_or_default();
    let stamp = path.map(|p| file_stamp(p)).unwrap_or_default();
    if preview.path == path_text && preview.stamp == stamp {
        return;
    }
    preview.id = None;
    preview.pending = None;
    preview.path = path_text;
    preview.stamp = stamp;
    let Some(path) = path else {
        return;
    };
    let Some(bytes) = library.read_path(path) else {
        return;
    };
    let Ok(tex) = treovl_core::engine::assets::texture::parse_texture_chunk(&bytes) else {
        return;
    };
    let rgba = treovl_core::utils::dds_decoder::decode_to_rgba(
        tex.width,
        tex.height,
        tex.format,
        &tex.pixel_data,
    );
    preview.width = tex.width;
    preview.height = tex.height;
    preview.pending = Some((rgba, tex.width, tex.height));
}

/// CE-style material inspector: textures are read from and written back to
/// `edit/materials/*.json`; binary chunks are never touched.
#[allow(clippy::too_many_arguments)]
fn draw_material_editor(
    ui: &Ui,
    project: Option<&PathBuf>,
    library: &treovl_core::engine::project::AssetLibrary,
    scene: Option<&scene::SceneRenderer>,
    loaded_level: Option<&PathBuf>,
    ed: &mut MaterialEditorState,
    actions: &Rc<RefCell<Vec<GuiAction>>>,
) {
    if ed.paths.is_empty() {
        ed.paths = material_paths(project, library);
    }
    ui.text(format!("{} materials", ed.paths.len()));
    ui.same_line();
    if wide_button(ui, "Rescan") {
        ed.paths = material_paths(project, library);
        ed.selected = None;
        ed.doc = None;
    }
    ui.input_text("##material_filter", &mut ed.filter)
        .hint("Filter by file name...")
        .build();
    ui.separator();

    let needle = ed.filter.trim().to_lowercase();
    ui.child_window("##material_list")
        .size([0.0, 150.0])
        .build(ui, || {
            if ed.paths.is_empty() {
                ui.text_disabled("No edit/materials/*.json found.");
                return;
            }
            for (i, path) in ed.paths.iter().enumerate() {
                let name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                if !needle.is_empty() && !name.to_lowercase().contains(&needle) {
                    continue;
                }
                // File names repeat across projects; ID by list index.
                let _id = ui.push_id(i as i32);
                if ui
                    .selectable_config(&name)
                    .selected(ed.selected == Some(i))
                    .build()
                {
                    let doc = read_material_document(library, path);
                    ed.selected = Some(i);
                    ed.doc = doc.map(|d| (path.clone(), d));
                    ed.dirty = false;
                    ed.message.clear();
                }
                drop(_id);
            }
        });

    ui.separator();
    let Some((path, doc)) = ed.doc.as_mut() else {
        ui.text_disabled("Select a material to inspect it.");
        return;
    };
    ui.text_colored(
        theme::accent::GOLD,
        path.file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
    );
    let owner = library
        .asset_for_path(path.as_path())
        .map(|asset| asset.project.clone())
        .unwrap_or_else(|| {
            path.ancestors()
                .nth(3)
                .map(|p| p.display().to_string())
                .unwrap_or_default()
        });
    ui.text(format!("Project: {owner}"));
    if let Some(sphere) = ed.sphere.as_ref() {
        if let Some(id) = sphere.id {
            ui.image(id.texture_id(), [192.0, 192.0]);
            ui.same_line();
            ui.text("Sphere preview\nOverlord mesh pipeline\nStudio lighting");
        } else {
            ui.text_disabled("Sphere preview unavailable");
        }
    } else {
        ui.text_disabled("Sphere preview initializing...");
    }
    ui.separator();

    let project_dir = path.ancestors().nth(3).map(|p| p.to_path_buf());
    for (slot, (label, id, role)) in [
        ("Diffuse", 30u64, "diffuse"),
        ("Normal", 42, "normal"),
        ("Mask", 44, "mask"),
    ]
    .into_iter()
    .enumerate()
    {
        let Some((index, name, ptr)) = material_slot(doc, id, role) else {
            ui.text(format!("{label}: slot not present"));
            continue;
        };
        ui.text_colored(theme::accent::MINT, format!("{label}: {name}"));
        ui.text(format!(
            "  ptr: {}",
            if ptr.is_empty() { "-" } else { &ptr }
        ));
        let preview_path = project_dir
            .as_deref()
            .and_then(|dir| find_texture_file(dir, &name))
            .or_else(|| {
                // Pack-backed textures resolve by their engine key.
                library
                    .resolve_identity(&ptr)
                    .map(|asset| asset.chunk_path.clone())
            });
        refresh_material_preview(&mut ed.previews[slot], preview_path.as_ref(), library);
        if let Some(tex_id) = ed.previews[slot].id {
            let w = 96.0_f32.min(ui.content_region_avail()[0].max(48.0));
            let h =
                w * ed.previews[slot].height.max(1) as f32 / ed.previews[slot].width.max(1) as f32;
            ui.image(tex_id.texture_id(), [w, h.min(96.0)]);
        } else {
            ui.text_disabled("  preview unavailable");
        }
        if ui.button_with_size(format!("Replace...##mat_replace_{slot}"), [110.0, 22.0])
            && let Some(picked) = crate::dialogs::pick_file("DDS texture", &["dds"])
        {
            let allowed = project_dir.as_ref().is_some_and(|dir| {
                picked
                    .parent()
                    .is_some_and(|p| p == dir.join("edit").join("textures"))
            });
            if allowed {
                let file_name = picked
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                if let Some(blocks) = doc.get_mut("blocks").and_then(|b| b.as_array_mut())
                    && let Some(block) = blocks.get_mut(index)
                {
                    block["name"] = serde_json::Value::String(file_name.clone());
                    if let Some(identity) = project_dir.as_ref().and_then(|dir| {
                        treovl_core::engine::container::identity::IdentityMap::load(dir)
                            .ok()
                            .and_then(|map| {
                                map.entries.values().find_map(|v| {
                                    let n = v.get("name")?.as_str()?;
                                    if !n.eq_ignore_ascii_case(&file_name) {
                                        return None;
                                    }
                                    v.get("key").and_then(|k| k.as_str()).map(|s| s.to_string())
                                })
                            })
                    }) {
                        block["ptr"] = serde_json::Value::String(identity);
                    }
                    ed.dirty = true;
                    ed.message = format!("{label} set to {file_name} (not saved)");
                }
            } else {
                ed.message = "Texture must be inside this project's edit/textures".into();
            }
        }
        ui.same_line();
        if ui.button_with_size(format!("Clear##mat_clear_{slot}"), [60.0, 22.0])
            && let Some(blocks) = doc.get_mut("blocks").and_then(|b| b.as_array_mut())
            && let Some(block) = blocks.get_mut(index)
        {
            block["name"] = serde_json::Value::String(String::new());
            ed.dirty = true;
            ed.message = format!("{label} cleared (not saved)");
        }
    }

    ui.separator();
    ui.text_colored(theme::accent::GOLD, "BASE PROPERTIES");
    for (label, id) in [
        ("Mask Opacity / Threshold", 45u64),
        ("Normal Strength", 46),
        ("Specular Power", 47),
    ] {
        let Some(block) = doc
            .get_mut("blocks")
            .and_then(|b| b.as_array_mut())
            .and_then(|blocks| {
                blocks
                    .iter_mut()
                    .find(|b| b.get("id").and_then(|v| v.as_u64()) == Some(id))
            })
        else {
            continue;
        };
        let mut value = block
            .get("float_value")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0) as f32;
        if ui.slider(format!("##mat_scalar_{id}"), 0.0, 10.0, &mut value) {
            block["float_value"] = serde_json::json!(value);
            ed.dirty = true;
        }
        ui.same_line();
        ui.text(format!("{label}: {value:.2}"));
    }

    ui.separator();
    if ed.dirty && path.is_file() && ui.button_with_size("Save JSON", [100.0, 24.0]) {
        let text = serde_json::to_string_pretty(doc).unwrap_or_default();
        let prev = std::fs::read(&*path).ok();
        match std::fs::write(&*path, text) {
            Ok(()) => {
                if let Some(data) = prev {
                    ed.undo_stack.push(data);
                    ed.redo_stack.clear();
                }
                if let Some(dir) = project_dir.as_ref()
                    && let Ok(rel) = path.strip_prefix(dir)
                {
                    let _ = treovl_core::engine::container::sync::mark_leaf_custom(
                        dir,
                        &rel.to_string_lossy().replace('\\', "/"),
                    );
                }
                ed.dirty = false;
                ed.message = "Material JSON saved".into();
            }
            Err(e) => ed.message = format!("Save failed: {e}"),
        }
    }
    if ed.dirty && !path.is_file() {
        ui.text_disabled("Read-only: this material comes from a pack.");
    }
    let undo_path = path.clone();
    if !ed.undo_stack.is_empty()
        && ui.button_with_size("Undo JSON", [90.0, 24.0])
        && let Some(prev) = ed.undo_stack.pop()
    {
        if let Ok(current) = std::fs::read(&undo_path) {
            ed.redo_stack.push(current);
        }
        if std::fs::write(&undo_path, &prev).is_ok()
            && let Ok(text) = std::fs::read_to_string(&undo_path)
            && let Ok(val) = serde_json::from_str::<serde_json::Value>(&text)
        {
            ed.doc = Some((undo_path.clone(), val));
            ed.dirty = false;
            ed.message = "Undo applied".into();
        }
    }
    ui.same_line();
    if !ed.redo_stack.is_empty()
        && ui.button_with_size("Redo JSON", [90.0, 24.0])
        && let Some(next) = ed.redo_stack.pop()
    {
        if let Ok(current) = std::fs::read(&undo_path) {
            ed.undo_stack.push(current);
        }
        if std::fs::write(&undo_path, &next).is_ok()
            && let Ok(text) = std::fs::read_to_string(&undo_path)
            && let Ok(val) = serde_json::from_str::<serde_json::Value>(&text)
        {
            ed.doc = Some((undo_path.clone(), val));
            ed.dirty = false;
            ed.message = "Redo applied".into();
        }
    }
    ui.same_line();
    if ui.button_with_size("Reload Level", [110.0, 24.0])
        && let Some(level) = loaded_level
    {
        actions.borrow_mut().push(GuiAction::LoadLevel {
            path: level.clone(),
        });
    }
    ui.same_line();
    if let Some(s) = scene {
        ui.text(format!("{} objects loaded", s.level_part_count()));
    }
    if !ed.message.is_empty() {
        ui.text_colored(theme::accent::MINT, ed.message.clone());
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

#[allow(clippy::too_many_arguments)]
fn draw_library_tab(
    ui: &Ui,
    library: &treovl_core::engine::project::AssetLibrary,
    library_root: Option<&PathBuf>,
    filter: &mut String,
    l10n_filter: &mut String,
    kind: &mut treovl_core::engine::project::LibraryKind,
    selected_quest: &mut Option<usize>,
    selected_asset: &mut Option<usize>,
    fields: &mut [String; 4],
    stage: &mut String,
    loaded: &mut Option<usize>,
    source_packs: &mut bool,
    actions: &Rc<RefCell<Vec<GuiAction>>>,
) {
    use treovl_core::engine::project::LibraryKind;

    ui.text_colored(
        theme::accent::GOLD,
        format!(
            "Library: {} assets | {} quests",
            library.assets.len(),
            library.quests.len()
        ),
    );
    if let Some(root) = library_root {
        ui.text_disabled(format!("Root: {}", root.display()));
        ui.same_line();
        // One switch for both scans: unpacked Extract or the game's packs.
        let modes = ["Extract", "Game packs"];
        let mut mode = usize::from(*source_packs);
        ui.set_next_item_width(110.0);
        ui.combo("##asset_source", &mut mode, &modes, |label| {
            std::borrow::Cow::Borrowed(*label)
        });
        *source_packs = mode == 1;
        ui.same_line();
        if wide_button(ui, "Rescan") {
            actions.borrow_mut().push(if *source_packs {
                GuiAction::ScanAssetPacks { root: root.clone() }
            } else {
                GuiAction::ScanAssetLibrary { root: root.clone() }
            });
        }
        ui.same_line();
        if wide_button(ui, "Verify") {
            actions
                .borrow_mut()
                .push(GuiAction::VerifyExtract { root: root.clone() });
        }
    } else if wide_button(ui, "Scan Resources...")
        && let Some(root) = crate::dialogs::pick_folder()
    {
        actions
            .borrow_mut()
            .push(GuiAction::ScanAssetLibrary { root });
    }

    ui.input_text("##library_filter", filter)
        .hint("(?) Filter by name or identity...")
        .build();
    ui.separator();

    let kinds = [
        LibraryKind::Mesh,
        LibraryKind::Animation,
        LibraryKind::Texture,
        LibraryKind::Shader,
        LibraryKind::Script,
        LibraryKind::Vfx,
        LibraryKind::Font,
        LibraryKind::Voice,
        LibraryKind::Localization,
        LibraryKind::Quest,
        LibraryKind::Level,
        LibraryKind::System,
        LibraryKind::Other,
    ];
    for chunk in kinds.chunks(6) {
        for item in chunk {
            if ui.button_with_size(item.label(), [74.0, 22.0]) {
                *kind = *item;
            }
            ui.same_line();
        }
        ui.new_line();
    }
    ui.separator();

    let needle = filter.to_ascii_lowercase();
    ui.child_window("##library_assets")
        .size([0.0, 170.0])
        .build(ui, || {
            let mut shown = 0usize;
            for (index, asset) in library.assets.iter().enumerate() {
                if asset.kind != *kind {
                    continue;
                }
                if !needle.is_empty()
                    && !asset.display_name.to_ascii_lowercase().contains(&needle)
                    && !asset.identity.to_ascii_lowercase().contains(&needle)
                {
                    continue;
                }
                let label = format!(
                    "{}  {}  [{}]",
                    asset.kind.label(),
                    asset.display_name,
                    asset.project
                );
                if ui
                    .selectable_config(label)
                    .selected(*selected_asset == Some(index))
                    .build()
                {
                    *selected_asset = Some(index);
                }
                shown += 1;
                if shown >= 250 {
                    ui.text_disabled("... list truncated");
                    break;
                }
            }
            if shown == 0 {
                ui.text_disabled("No matching assets");
            }
        });

    if let Some(index) = *selected_asset
        && let Some(asset) = library.assets.get(index)
    {
        ui.text_colored(theme::accent::MINT, asset.display_name.clone());
        ui.text_disabled(format!("Identity: {}", asset.identity));
        ui.text_disabled(format!(
            "Chunk: {} ({})",
            asset.chunk_path.display(),
            asset.project
        ));
        if asset.kind == treovl_core::engine::project::LibraryKind::Font
            && let Some(bytes) = library.read_asset(asset)
            && let Ok(json) = treovl_core::engine::assets::font::export_font_to_json(&bytes)
        {
            ui.text_wrapped(json.lines().take(12).collect::<Vec<_>>().join("\n"));
        }
    }

    ui.separator();
    ui.text_colored(
        theme::accent::MINT,
        format!("Quests ({})", library.quests.len()),
    );
    ui.child_window("##library_quests")
        .size([0.0, 120.0])
        .build(ui, || {
            for (i, quest) in library.quests.iter().enumerate() {
                let label = format!("{:>3} | {} | stage {}", i, quest.name, quest.stage);
                if ui
                    .selectable_config(label)
                    .selected(*selected_quest == Some(i))
                    .build()
                {
                    *selected_quest = Some(i);
                }
            }
        });

    if let Some(index) = *selected_quest
        && let Some(quest) = library.quests.get(index)
    {
        if *loaded != Some(index) {
            *loaded = Some(index);
            fields[0] = quest.name.clone();
            fields[1] = quest.description.clone();
            fields[2] = quest.done.clone();
            fields[3] = quest.done_event.clone();
            *stage = quest.stage.to_string();
        }
        ui.input_text("##quest_name", &mut fields[0]).build();
        ui.input_text("##quest_desc", &mut fields[1]).build();
        ui.input_text("##quest_done", &mut fields[2]).build();
        ui.input_text("##quest_event", &mut fields[3]).build();
        ui.input_text("##quest_stage", stage).build();
        if wide_button(ui, "Apply Quest") {
            for (field, value) in [
                (crate::state::QuestField::Name, fields[0].clone()),
                (crate::state::QuestField::Description, fields[1].clone()),
                (crate::state::QuestField::Done, fields[2].clone()),
                (crate::state::QuestField::DoneEvent, fields[3].clone()),
                (crate::state::QuestField::Stage, stage.clone()),
            ] {
                actions.borrow_mut().push(GuiAction::SetQuestField {
                    index,
                    field,
                    value,
                });
            }
        }
        ui.same_line();
        if let Some(source) = library.quest_sources.get(index)
            && wide_button(ui, "Save SPF")
        {
            actions.borrow_mut().push(GuiAction::SaveQuestSpf {
                source: source.clone(),
            });
        }
    }

    ui.separator();
    ui.text_colored(
        theme::accent::GOLD,
        format!("Voice packages ({})", library.voice_packages.len()),
    );
    if library.voice_packages.is_empty() {
        ui.text_disabled("No voice packages found");
    }
    for (index, (language, path, package)) in library.voice_packages.iter().take(10).enumerate() {
        let _id = ui.push_id(index as i32);
        let file_name = path
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        ui.text(format!(
            "{} | bank {} | {} cues | {}",
            language,
            package.voice_bank_id,
            package.voice_cues.len(),
            file_name
        ));
        ui.text_disabled(format!("CLB: {}", package.base_voice_clb));
        if let Some(mappings) = library.voice_mappings.get(index) {
            for mapping in mappings.iter().take(3) {
                ui.text_disabled(format!(
                    "  cue {} [{}] -> {}",
                    mapping.cue_id, mapping.sample_id, mapping.cue_name
                ));
            }
            if mappings.len() > 3 {
                ui.text_disabled(format!("  ... {} more cues", mappings.len() - 3));
            }
        }
        if wide_button(ui, "Extract WAVs") {
            actions.borrow_mut().push(GuiAction::ExtractVoiceSamples {
                source: path.clone(),
            });
        }
        drop(_id);
    }

    ui.separator();
    ui.text_colored(
        theme::accent::GOLD,
        format!("Localization ({} lines)", library.localization.len()),
    );
    ui.input_text("##l10n_filter", l10n_filter)
        .hint("(?) Filter by text id or line...")
        .build();
    ui.child_window("##l10n_list")
        .size([0.0, 110.0])
        .build(ui, || {
            let needle = l10n_filter.to_ascii_lowercase();
            let mut shown = 0usize;
            for entry in library.localization.iter() {
                if !needle.is_empty()
                    && !entry.text_id.to_ascii_lowercase().contains(&needle)
                    && !entry.english.to_ascii_lowercase().contains(&needle)
                {
                    continue;
                }
                ui.text(format!("{} | {}", entry.text_id, entry.english));
                ui.text_disabled(format!(
                    "  FR {} | DE {} | ES {} | IT {}",
                    entry.french, entry.german, entry.spanish, entry.italian
                ));
                shown += 1;
                if shown >= 30 {
                    ui.text_disabled("... list truncated");
                    break;
                }
            }
            if shown == 0 {
                ui.text_disabled("No matching lines");
            }
        });
}

/// The effects and sound actions of one pack, edited record by record.
fn draw_effects_tab(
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

/// Map editor panel: parses the loaded OMP, lists entities and edits them in
/// memory. Edits can be exported as JSON next to the map.
fn draw_map_panel(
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
