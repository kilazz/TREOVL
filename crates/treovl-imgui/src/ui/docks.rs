//! Modular, dockable panel layout (Blender-like).
//!
//! Every panel is a real ImGui window with a stable `WindowKey`, so it can be
//! dragged, tabbed together with another panel, or split off again.
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::OnceLock;

use dear_imgui_rs::{Ui, WindowKey};

use super::workspace::{draw_animation_bar, draw_viewport_content};
use super::*;

struct Keys {
    outliner: WindowKey,
    viewport: WindowKey,
    inspector: WindowKey,
    timeline: WindowKey,
    log: WindowKey,
    workbench: WindowKey,
}

static KEYS: OnceLock<Keys> = OnceLock::new();

fn keys() -> &'static Keys {
    KEYS.get_or_init(|| Keys {
        outliner: WindowKey::new("outliner", "Outliner").expect("valid window key"),
        viewport: WindowKey::new("viewport", "3D Viewport").expect("valid window key"),
        inspector: WindowKey::new("inspector", "Inspector").expect("valid window key"),
        timeline: WindowKey::new("timeline", "Timeline / NLA").expect("valid window key"),
        log: WindowKey::new("log", "Terminal Log").expect("valid window key"),
        workbench: WindowKey::new("workbench", "Workbench").expect("valid window key"),
    })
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
) {
    let size = ui.content_region_avail();
    // Only host the dockspace. Applying a declarative layout here re-parents
    // windows while they are already submitted in this frame, which aborts
    // inside Dear ImGui. Panels remain dockable by dragging their tabs.
    let _ = ui
        .dockspace()
        .current_window([size[0].max(64.0), size[1].max(64.0)])
        .root_id(ui.get_id("##workspace_dock"))
        .build();

    let k = keys();

    ui.window(k.outliner.label("Outliner")).build(|| {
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

    ui.window(k.viewport.label("3D Viewport")).build(|| {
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

    ui.window(k.inspector.label("Inspector")).build(|| {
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
    ui.window(k.workbench.label("Workbench")).build(|| {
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
                    actions
                        .borrow_mut()
                        .push(GuiAction::LoadLevel { path });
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
                ui.text_disabled("Placed instances / level culling are in Inspector");
                tab.end();
            }
            if let Some(tab) = ui.tab_item("Properties") {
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
                tab.end();
            }
            if let Some(tab) = ui.tab_item("Asset Browser") {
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
                tab.end();
            }
            if let Some(tab) = ui.tab_item("Level Explorer") {
                ui.text_colored(theme::accent::GOLD, "Level Scene");
                ui.separator();
                let count = scene.map(|s| s.level_part_count()).unwrap_or(0);
                ui.text(format!("Placed instances: {count}"));
                if count > 0 && ui.small_button("Clear Level") {
                    actions.borrow_mut().push(GuiAction::ClearLevel);
                }
                ui.separator();
                ui.text_disabled("Load an .omp with Create Object > Load Level");
                tab.end();
            }
            if let Some(tab) = ui.tab_item("Console") {
                draw_log(ui, log, mono_font);
                tab.end();
            }
            tabs.end();
        }
    });
}
