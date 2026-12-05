//! Dear ImGui frontend: layout, panels and widgets.
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use dear_imgui_rs::{DockLayoutApply, Ui};

use crate::{i18n, icons, scene, state::*, theme};

pub mod docks;
pub mod inspector;
pub mod menu;
pub mod native_editor;
pub mod nla;
pub mod resources;
pub mod toolbox;
pub mod viewport;
pub mod workspace;

pub(crate) use inspector::*;
pub(crate) use menu::draw_menu_bar;
pub(crate) use native_editor::draw_native_editor;
pub(crate) use nla::draw_nla_editor;
pub(crate) use resources::*;
pub(crate) use viewport::*;

/// Menu, popups and process-wide progress state.
pub(crate) struct ShellUi<'a> {
    pub(crate) status: &'a str,
    pub(crate) log: &'a Rc<RefCell<LogBuffer>>,
    pub(crate) is_busy: bool,
    pub(crate) progress_value: f32,
    pub(crate) progress_label: &'a str,
    pub(crate) catalog: &'a i18n::Catalog,
    pub(crate) actions: &'a Rc<RefCell<Vec<GuiAction>>>,
    pub(crate) project: Option<&'a PathBuf>,
    pub(crate) mono_font: Option<dear_imgui_rs::FontId>,
    pub(crate) bold_font: Option<dear_imgui_rs::FontId>,
    pub(crate) active_toolbox_tab: &'a mut usize,
    pub(crate) show_new_project: &'a mut bool,
    pub(crate) show_authoring: &'a mut bool,
    pub(crate) author_parent: &'a mut String,
    pub(crate) author_id: &'a mut i32,
    pub(crate) show_mods: &'a mut bool,
    pub(crate) mod_id: &'a mut String,
    pub(crate) new_project_dir: &'a mut String,
    pub(crate) new_project_name: &'a mut String,
    pub(crate) on_pack: &'a dyn Fn(),
    pub(crate) on_new_project: &'a dyn Fn(),
    pub(crate) on_open: &'a dyn Fn(),
    pub(crate) on_unpack: &'a dyn Fn(),
}

/// Resource browser and native leaf editor state.
pub(crate) struct AssetUi<'a> {
    pub(crate) resources: &'a [ResourceEntry],
    pub(crate) selected: &'a mut Option<usize>,
    pub(crate) filter: &'a mut String,
    pub(crate) native_leaves: &'a [NativeLeaf],
    pub(crate) native_filter: &'a mut String,
    pub(crate) native_leaf: Option<&'a treovl_core::engine::container::native_edit::NativeLeaf>,
    pub(crate) selected_native: &'a mut Option<usize>,
    pub(crate) element_hex: &'a mut String,
    pub(crate) element_msg: &'a mut String,
    pub(crate) on_open_leaf: &'a dyn Fn(usize),
    pub(crate) on_apply_element: &'a dyn Fn(usize, String),
    pub(crate) on_restore_element: &'a dyn Fn(usize),
    pub(crate) character_index: &'a treovl_core::engine::project::CharacterIndex,
    pub(crate) selected_character: &'a mut Option<usize>,
}

/// Viewport, timeline, scene graph and preview state.
pub(crate) struct SceneUi<'a> {
    pub(crate) viewport_settings: &'a mut ViewportSettings,
    pub(crate) scene_tex: Option<dear_imgui_wgpu::ExternalTextureId>,
    pub(crate) scene_info: Option<(bool, f32, f32, f32)>,
    pub(crate) scene: Option<&'a scene::SceneRenderer>,
    pub(crate) tex_preview: &'a mut TexturePreview,
    pub(crate) material_editor: &'a mut MaterialEditorState,
    pub(crate) class_browser: &'a mut ClassBrowserState,
    pub(crate) mesh_stats: &'a mut MeshStatsCache,
    pub(crate) rig_cache: &'a mut RigCache,
    pub(crate) facefx_cache: &'a mut FaceFxCache,
    pub(crate) transform: &'a mut [[f32; 3]; 3],
    pub(crate) on_update_transform: &'a dyn Fn(),
    pub(crate) entities: &'a [SceneEntity],
    pub(crate) active_entity: Option<usize>,
    pub(crate) loaded_level: Option<&'a PathBuf>,
    pub(crate) map_editor: &'a mut crate::state::MapEditorState,
    pub(crate) level_explorer_filter: &'a mut String,
    pub(crate) selected_level_part: &'a mut Option<usize>,
    pub(crate) level_logic: Option<&'a crate::state::LevelLogic>,
    pub(crate) cutscene_editor: &'a mut CutsceneEditorState,
    pub(crate) on_orbit: &'a dyn Fn(f32, f32),
    pub(crate) on_zoom: &'a dyn Fn(f32),
    pub(crate) on_pan: &'a dyn Fn(f32, f32, f32),

    pub(crate) on_select_object: &'a dyn Fn(),
    pub(crate) on_view: &'a dyn Fn(u8),
    pub(crate) on_frame: &'a dyn Fn(),
    pub(crate) on_add: &'a dyn Fn(u8),
    pub(crate) on_reset_transform: &'a dyn Fn(),
    pub(crate) on_dup: &'a dyn Fn(),
    pub(crate) on_del: &'a dyn Fn(),
    pub(crate) on_toggle_play: &'a dyn Fn(),
    pub(crate) on_set_time: &'a dyn Fn(f32),
    pub(crate) on_load_mesh: &'a dyn Fn(),
    pub(crate) on_load_anim: &'a dyn Fn(),
    pub(crate) on_load_texture: &'a dyn Fn(),
}

/// Global asset library and its edit state.
pub(crate) struct LibraryUi<'a> {
    pub(crate) asset_library: &'a treovl_core::engine::project::AssetLibrary,
    pub(crate) library_root: Option<&'a PathBuf>,
    pub(crate) library_filter: &'a mut String,
    pub(crate) localization_filter: &'a mut String,
    pub(crate) library_kind: &'a mut treovl_core::engine::project::LibraryKind,
    pub(crate) effects_editor: &'a mut crate::state::EffectsEditorState,
    pub(crate) selected_quest: &'a mut Option<usize>,
    pub(crate) selected_library_asset: &'a mut Option<usize>,
    pub(crate) quest_edit_fields: &'a mut [String; 4],
    pub(crate) quest_edit_stage: &'a mut String,
    pub(crate) quest_edit_loaded: &'a mut Option<usize>,
}

/// Everything the ImGui drawing layer needs, grouped by concern.
pub(crate) struct UiContext<'a> {
    pub(crate) shell: ShellUi<'a>,
    pub(crate) assets: AssetUi<'a>,
    pub(crate) scene: SceneUi<'a>,
    pub(crate) library: LibraryUi<'a>,
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_ui<'a>(ui: &Ui, ctx: &mut UiContext<'a>) {
    // Slint-style workspace: one full-window surface with a top menu bar,
    // three workspace tabs, a colored Toolbox and a three-column editor area.
    draw_menu_bar(
        ui,
        ctx.shell.status,
        ctx.shell.on_pack,
        ctx.shell.on_open,
        &ctx.shell.on_unpack,
        ctx.shell.show_new_project,
        ctx.shell.show_authoring,
        ctx.shell.show_mods,
        ctx.shell.actions,
        ctx.shell.catalog,
        ctx.shell.project,
        ctx.assets.resources.len(),
    );

    // Docking must be submitted before any window that can be hosted by it,
    // but after the menu bar (which repositions its cursor for the right-side
    // summary). Hosting it inside a tab item made every panel immovable.
    // CE dock layout is the only workspace style. The dockspace is submitted
    // before any panel so every panel can be docked into it.
    let _ = ui
        .dockspace()
        .main_viewport()
        .layout(&docks::default_layout(), DockLayoutApply::IfMissing)
        .build();

    docks::draw_docked_workspace(
        ui,
        ctx.assets.resources,
        ctx.assets.selected,
        ctx.assets.filter,
        ctx.assets.character_index,
        ctx.assets.selected_character,
        ctx.scene.viewport_settings,
        ctx.shell.actions,
        ctx.shell.project,
        ctx.shell.is_busy,
        ctx.shell.progress_value,
        ctx.shell.progress_label,
        ctx.scene.on_view,
        ctx.scene.on_frame,
        ctx.scene.on_add,
        ctx.scene.on_reset_transform,
        ctx.scene.on_dup,
        ctx.scene.on_del,
        ctx.scene.on_load_anim,
        ctx.scene.on_load_texture,
        ctx.scene.on_load_mesh,
        ctx.scene.scene,
        ctx.scene.scene_tex,
        ctx.scene.scene_info,
        ctx.scene.scene.and_then(|s| s.face_timeline()),
        ctx.shell.bold_font,
        ctx.shell.mono_font,
        ctx.shell.log,
        ctx.scene.tex_preview,
        ctx.scene.material_editor,
        ctx.scene.class_browser,
        ctx.scene.mesh_stats,
        ctx.scene.rig_cache,
        ctx.scene.facefx_cache,
        ctx.scene.transform,
        ctx.scene.on_update_transform,
        ctx.scene.entities,
        ctx.scene.active_entity,
        ctx.scene.loaded_level,
        ctx.scene.map_editor,
        ctx.scene.level_explorer_filter,
        ctx.scene.selected_level_part,
        ctx.shell.catalog,
        ctx.scene.on_orbit,
        ctx.scene.on_zoom,
        ctx.scene.on_pan,
        ctx.scene.on_select_object,
        ctx.scene.on_toggle_play,
        ctx.scene.on_set_time,
        ctx.shell.active_toolbox_tab,
        ctx.assets.native_leaves,
        ctx.assets.native_filter,
        ctx.assets.native_leaf,
        ctx.assets.selected_native,
        ctx.assets.element_hex,
        ctx.assets.element_msg,
        ctx.assets.on_open_leaf,
        ctx.assets.on_apply_element,
        ctx.assets.on_restore_element,
        ctx.scene.level_logic,
        ctx.scene.cutscene_editor,
        ctx.library.asset_library,
        ctx.library.library_root,
        ctx.library.library_filter,
        ctx.library.localization_filter,
        ctx.library.library_kind,
        ctx.library.effects_editor,
        ctx.library.selected_quest,
        ctx.library.selected_library_asset,
        ctx.library.quest_edit_fields,
        ctx.library.quest_edit_stage,
        ctx.library.quest_edit_loaded,
    );

    // Authoring popup: real Add Leaf / Add Container operations.
    if *ctx.shell.show_authoring {
        ui.open_popup("Add Leaf / Container");
    }
    if let Some(_popup) = ui.begin_popup("Add Leaf / Container") {
        ui.text("Parent path (e.g. 0/23):");
        ui.input_text("##author_parent", ctx.shell.author_parent)
            .build();
        ui.text("Type ID (-1 = auto):");
        ui.input_int("##author_id", ctx.shell.author_id);
        let id = if *ctx.shell.author_id < 0 {
            None
        } else {
            Some(*ctx.shell.author_id as u32)
        };
        if ui.button("Add Leaf... (raw .bin)") {
            ctx.shell.actions.borrow_mut().push(GuiAction::AddLeaf {
                parent: ctx.shell.author_parent.clone(),
                id,
            });
            *ctx.shell.show_authoring = false;
            ui.close_current_popup();
        }
        ui.same_line();
        if ui.button("Add Container") {
            ctx.shell
                .actions
                .borrow_mut()
                .push(GuiAction::AddContainer {
                    parent: ctx.shell.author_parent.clone(),
                    id,
                });
            *ctx.shell.show_authoring = false;
            ui.close_current_popup();
        }
        ui.same_line();
        if ui.button("Cancel") {
            *ctx.shell.show_authoring = false;
            ui.close_current_popup();
        }
    }

    // Mods popup: pick a mod id and apply/revert it for real.
    if *ctx.shell.show_mods {
        ui.open_popup("Mods");
    }
    if let Some(_popup) = ui.begin_popup("Mods") {
        ui.text("Mod ID:");
        ui.input_text("##mod_id", ctx.shell.mod_id).build();
        let mods_dir = ctx
            .shell
            .project
            .map(|p| p.join("mods"))
            .unwrap_or_else(|| PathBuf::from("mods"));
        let available: Vec<String> = std::fs::read_dir(&mods_dir)
            .ok()
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| {
                let p = e.path();
                if p.join("manifest.json").exists() {
                    p.file_name().map(|n| n.to_string_lossy().into_owned())
                } else {
                    None
                }
            })
            .collect();
        if !available.is_empty() {
            ui.text(format!("Installed: {}", available.join(", ")));
        }
        if ui.button("Apply Mod") && !ctx.shell.mod_id.is_empty() {
            ctx.shell.actions.borrow_mut().push(GuiAction::ApplyMod {
                id: ctx.shell.mod_id.clone(),
            });
        }
        ui.same_line();
        if ui.button("Revert Mod") && !ctx.shell.mod_id.is_empty() {
            ctx.shell.actions.borrow_mut().push(GuiAction::RevertMod {
                id: ctx.shell.mod_id.clone(),
            });
        }
        ui.separator();
        if ui.button("Close") {
            *ctx.shell.show_mods = false;
            ui.close_current_popup();
        }
    }

    if *ctx.shell.show_new_project {
        ui.open_popup("New Project");
    }
    if let Some(_popup) = ui.begin_popup("New Project") {
        ui.text("Directory:");
        ui.input_text("##np_dir", ctx.shell.new_project_dir).build();
        ui.text("Package name:");
        ui.input_text("##np_name", ctx.shell.new_project_name)
            .build();
        if ui.button("Create") {
            (ctx.shell.on_new_project)();
            ui.close_current_popup();
        }
        ui.same_line();
        if ui.button("Cancel") {
            *ctx.shell.show_new_project = false;
            ui.close_current_popup();
        }
    }
}

/// Repair UTF-8 bytes that were decoded as Latin-1.
pub(crate) fn fix_mojibake(s: &str) -> String {
    if !s.chars().any(|c| ('\u{00C0}'..='\u{00FF}').contains(&c)) {
        return s.to_string();
    }
    let raw: Vec<u8> = s
        .chars()
        .take_while(|&c| (c as u32) <= 0xFF)
        .map(|c| c as u8)
        .collect();
    if raw.is_empty() {
        return s.to_string();
    }
    match String::from_utf8(raw) {
        Ok(ok) if !ok.contains('\u{FFFD}') => ok,
        _ => s.to_string(),
    }
}

/// Bold text helper using the Consolas Bold font from the Slint theme.
pub(crate) fn bold_text(ui: &Ui, font: Option<dear_imgui_rs::FontId>, color: [f32; 4], text: &str) {
    let _f = font.map(|f| ui.push_font(f));
    ui.text_colored(color, text);
}

/// Vertical tool shelf pinned to the TOP-LEFT of the viewport (Blender-style).
/// `local_top` is the local cursor position where the 3D image starts.
pub(crate) fn viewport_tool_shelf(ui: &Ui, local_top: [f32; 2], active_tool: &mut u8) -> f32 {
    // Blender-like tool icons rendered with vector-ish ASCII glyphs.
    // Index: 0 select-box, 1 cursor, 2 move, 3 rotate, 4 scale, 5 transform,
    //        6 annotate, 7 measure, 8 add-cube, 9 light.
    let glyphs = icons::TOOL_GLYPHS;
    const TIPS: [&str; 10] = [
        "Select Box",
        "3D Cursor",
        "Move",
        "Rotate",
        "Scale",
        "Transform",
        "Annotate",
        "Measure",
        "Add Cube",
        "Add Light",
    ];
    let saved = ui.cursor_pos();
    let _c = ui.push_style_color(
        dear_imgui_rs::StyleColor::Button,
        [
            0x2b as f32 / 255.0,
            0x2d as f32 / 255.0,
            0x31 as f32 / 255.0,
            0.92,
        ],
    );
    let _h = ui.push_style_color(
        dear_imgui_rs::StyleColor::ButtonHovered,
        [
            0x3e as f32 / 255.0,
            0x6a as f32 / 255.0,
            0x90 as f32 / 255.0,
            1.0,
        ],
    );
    for (i, glyph) in glyphs.iter().enumerate() {
        ui.set_cursor_pos([local_top[0] + 6.0, local_top[1] + 36.0 + i as f32 * 34.0]);
        // Highlight the active tool (Blender blue).
        let _sel = ui.push_style_color(
            dear_imgui_rs::StyleColor::Button,
            if *active_tool == i as u8 {
                [
                    0x25 as f32 / 255.0,
                    0x4c as f32 / 255.0,
                    0x7a as f32 / 255.0,
                    1.0,
                ]
            } else {
                [
                    0x2b as f32 / 255.0,
                    0x2d as f32 / 255.0,
                    0x31 as f32 / 255.0,
                    0.92,
                ]
            },
        );
        if ui.button_with_size(*glyph, [38.0, 30.0]) {
            *active_tool = i as u8;
        }
        drop(_sel);
        if ui.is_item_hovered() {
            // Tooltip via simple text next to the shelf (avoids nested popup).
            ui.set_cursor_pos([local_top[0] + 46.0, local_top[1] + 40.0 + i as f32 * 34.0]);
            ui.text_colored(theme::accent::GOLD, TIPS[i]);
            ui.set_cursor_pos([
                local_top[0] + 6.0,
                local_top[1] + 36.0 + (i + 1) as f32 * 34.0,
            ]);
        }
    }
    ui.set_cursor_pos(saved);
    // The patched ImGui asserts if a SetCursorPos call is the last operation
    // in a window; a zero-size item grows the boundary without drawing.
    ui.dummy([0.0, 0.0]);
    36.0
}

/// Draw viewport overlay hints on top of the 3D image (CE5/Blender style).
pub(crate) fn dl_overlay(
    ui: &Ui,
    view_pos: [f32; 2],
    view_size: [f32; 2],
    selected: &Option<usize>,
    resources: &[ResourceEntry],
    has_texture: bool,
) {
    // Window draw list keeps hints inside the 3D viewer. The foreground list
    // paints over dock tabs and other panels, so hints appeared on top of the
    // whole application when docking was enabled.
    let dl = ui.get_window_draw_list();
    let _clip = dl.push_clip_rect(
        [view_pos[0], view_pos[1]],
        [view_pos[0] + view_size[0], view_pos[1] + view_size[1]],
        true,
    );
    // Top-left: title / object name.
    let title = if let Some(idx) = selected {
        resources
            .get(*idx)
            .map(|r| r.display_name.as_str())
            .unwrap_or("No Resource Selected")
    } else {
        "No Resource Selected"
    };
    dl.add_text(
        [view_pos[0] + 10.0, view_pos[1] + 8.0],
        theme::accent::GOLD,
        title,
    );
    // Bottom-left: axis/zoom hint.
    dl.add_text(
        [view_pos[0] + 10.0, view_pos[1] + view_size[1] - 20.0],
        [0.55, 0.55, 0.55, 1.0],
        "FREE: RMB look + WASD fly | CLS: LMB orbit + WASD | Wheel zoom/speed",
    );
    if !has_texture {
        // Centered hint when no mesh is loaded.
        let msg = "Select a Mesh resource, then click 'Load Mesh' to view it here.";
        let w = ui.calc_text_size(msg)[0];
        dl.add_text(
            [
                view_pos[0] + (view_size[0] - w) * 0.5,
                view_pos[1] + view_size[1] * 0.5,
            ],
            [0.75, 0.75, 0.75, 1.0],
            msg,
        );
    }
}

/// Action button with a readable minimum width. `small_button` squeezed
/// labels like `|<<` or `Load` into unreadable slivers.
pub(crate) fn wide_button<T: AsRef<str>>(ui: &Ui, label: T) -> bool {
    let width = (ui.calc_text_size(label.as_ref())[0] + 16.0).max(64.0);
    ui.button_with_size(label, [width, 22.0])
}

/// Colored button helper matching the Slint toolbox/action rows.
pub(crate) fn accent_button(ui: &Ui, label: &str, color: [f32; 4]) -> bool {
    let _c = ui.push_style_color(dear_imgui_rs::StyleColor::Button, color);
    let _h = ui.push_style_color(
        dear_imgui_rs::StyleColor::ButtonHovered,
        [
            (color[0] + 0.15).min(1.0),
            (color[1] + 0.15).min(1.0),
            (color[2] + 0.15).min(1.0),
            1.0,
        ],
    );
    let w = (ui.calc_text_size(label)[0] + 12.0).max(72.0);
    ui.button_with_size(label, [w, 24.0])
}

/// Draggable splitter matching Slint's `SplitterBar` component:
/// 8px wide strip with a 2x24px grip (#808080), hover #3e3e42.
/// Uses an invisible button only for hit-testing; the visuals are drawn
/// directly with the window draw list so it looks like a real divider.
pub(crate) fn draw_log(
    ui: &Ui,
    log: &Rc<RefCell<LogBuffer>>,
    mono_font: Option<dear_imgui_rs::FontId>,
) {
    let _font = mono_font.map(|f| ui.push_font(f));
    let borrowed = log.borrow();
    for line in &borrowed.lines {
        ui.text(line);
    }
    drop(borrowed);
    if ui.button("Clear") {
        log.borrow_mut().lines.clear();
    }
}

// ---------------------------------------------------------------------------
// WGPU / winit boilerplate
// ---------------------------------------------------------------------------
