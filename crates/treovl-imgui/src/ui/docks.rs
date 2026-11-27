//! Modular, dockable panel layout (Blender-like).
//!
//! Every panel is a real ImGui window with a stable `WindowKey`, so it can be
//! dragged, tabbed together with another panel, or split off again.
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::OnceLock;

use dear_imgui_rs::{DockLayout, DockSplit, Ui, WindowKey};

use super::workspace::{draw_animation_bar, draw_viewport_content};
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

/// Live list of everything currently present in the 3D scene, grouped by kind.
#[allow(clippy::too_many_arguments)]
fn draw_level_explorer(
    ui: &Ui,
    scene: Option<&scene::SceneRenderer>,
    entities: &[SceneEntity],
    active_entity: Option<usize>,
    loaded_level: Option<&PathBuf>,
    filter: &mut String,
    selected_part: &mut Option<usize>,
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
            for (group, kind) in [
                ("Terrain", "Terrain"),
                ("Objects", "Object"),
                ("Actors", "Actor"),
                ("Effects", "Effect"),
                ("Locators", "Locator"),
            ] {
                let matches: Vec<usize> = visible
                    .iter()
                    .copied()
                    .filter(|&i| level_part_kind(&parts[i]) == kind)
                    .collect();
                if matches.is_empty() {
                    continue;
                }
                if ui
                    .tree_node(format!("{group} ({})", matches.len()))
                    .is_some()
                {
                    for i in matches {
                        let p = &parts[i];
                        let label = if p.detail.is_empty() {
                            p.name.clone()
                        } else {
                            format!("{}  |  {}", p.name, p.detail)
                        };
                        if ui
                            .selectable_config(&label)
                            .selected(*selected_part == Some(i))
                            .build()
                        {
                            *selected_part = Some(i);
                        }
                    }
                }
            }
            if !entities.is_empty()
                && ui
                    .tree_node(format!("Scene entities ({})", entities.len()))
                    .is_some()
            {
                for (i, entity) in entities.iter().enumerate() {
                    let label = format!("{}  {}", entity.kind, entity.name);
                    if ui
                        .selectable_config(&label)
                        .selected(active_entity == Some(i))
                        .build()
                    {
                        actions.borrow_mut().push(GuiAction::SelectEntity(i));
                    }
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
    mesh_stats: &mut MeshStatsCache,
    rig_cache: &mut RigCache,
    facefx_cache: &mut FaceFxCache,
    transform: &mut [[f32; 3]; 3],
    on_update_transform: &dyn Fn(),
    entities: &[SceneEntity],
    active_entity: Option<usize>,
    loaded_level: Option<&PathBuf>,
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
    asset_library: &treovl_core::engine::project::AssetLibrary,
    library_root: Option<&PathBuf>,
    library_filter: &mut String,
    localization_filter: &mut String,
    library_kind: &mut treovl_core::engine::project::LibraryKind,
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

    ui.window(k.studio.label("Studio Workspace"))
        .size([960.0, 118.0], dear_imgui_rs::Condition::FirstUseEver)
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
            resources,
            selected,
            filter,
            ui.content_region_avail()[1].max(60.0),
            selected_character.and_then(|i| character_index.characters.get(i)),
            &mut viewport_settings.flags.character_filter,
            &mut viewport_settings.auto_filter,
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
            on_orbit,
            on_zoom,
            on_pan,
            on_select_object,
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
            scene_info,
            face_info,
            scene,
            actions,
            viewport_settings,
            on_toggle_play,
            on_set_time,
            ui.content_region_avail()[1].max(80.0),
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
                        actions,
                    );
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
                            if ui.tree_node(seq.id.clone()).is_some() {
                                for ev in &seq.events {
                                    ui.text(format!(
                                        "  {} - {}",
                                        ev.name,
                                        ev.description.as_deref().unwrap_or("")
                                    ));
                                    for track in &ev.tracks {
                                        if let Some(script) = &track.script_code {
                                            ui.text_colored(
                                                theme::accent::MINT,
                                                format!(
                                                    "    [{}] {}",
                                                    track.track_type, track.label
                                                ),
                                            );
                                            ui.text_wrapped(script);
                                        }
                                    }
                                }
                            }
                            drop(_id);
                        }
                        ui.separator();
                        for (i, quest) in logic.quests.iter().enumerate() {
                            let _id = ui.push_id(1000 + i as i32);
                            if ui.tree_node(quest.context.clone()).is_some() {
                                ui.text_colored(
                                    theme::accent::MINT,
                                    quest.event_tag.as_deref().unwrap_or("no event tag"),
                                );
                                ui.text_wrapped(&quest.lua_condition);
                            }
                            drop(_id);
                        }
                    } else {
                        ui.text_disabled("Load an .omp to inspect its logic");
                    }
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
        if wide_button(ui, "Rescan") {
            actions
                .borrow_mut()
                .push(GuiAction::ScanAssetLibrary { root: root.clone() });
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
            && let Ok(bytes) = std::fs::read(&asset.chunk_path)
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
