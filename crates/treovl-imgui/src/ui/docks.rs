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
    catalog: &i18n::Catalog,
    on_orbit: &dyn Fn(f32, f32),
    on_zoom: &dyn Fn(f32),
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
) {
    // The dockspace is submitted once at frame start over the main viewport
    // (see draw_ui). Panels below are real dockable windows; no declarative
    // layout is applied because re-parenting already-submitted windows aborts
    // inside Dear ImGui. Drag a tab to dock it anywhere.
    let k = keys();

    ui.window(k.studio.label("Studio Workspace"))
        .size([960.0, 118.0], dear_imgui_rs::Condition::FirstUseEver)
        .build(|| {
            draw_object_toolbar(
                ui,
                viewport_settings,
                actions,
                scene.and_then(|s| s.hdri_name()),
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
                    if let Some(_root) = ui.tree_node("Scene Entities") {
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
                    if let Some(_root) = ui.tree_node("Level Instances") {
                        let count = scene.map(|s| s.level_part_count()).unwrap_or(0);
                        ui.text(format!("Placed instances: {count}"));
                        if count > 0 && wide_button(ui, "Clear Level") {
                            actions.borrow_mut().push(GuiAction::ClearLevel);
                        }
                    }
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
                tabs.end();
            }
        });
}
