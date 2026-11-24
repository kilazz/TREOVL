//! Dear ImGui frontend: layout, panels and widgets.
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use dear_imgui_rs::{Condition, Ui};

use crate::{i18n, icons, scene, state::*, theme};

pub mod inspector;
pub mod menu;
pub mod native_editor;
pub mod resources;
pub mod viewport;
pub mod workspace;

pub(crate) use inspector::*;
pub(crate) use menu::draw_menu_bar;
pub(crate) use native_editor::draw_native_editor;
pub(crate) use resources::*;
pub(crate) use viewport::*;
pub(crate) use workspace::draw_studio_workspace;
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_ui(
    ui: &Ui,
    status: &str,
    log: &Rc<RefCell<LogBuffer>>,
    resources: &[ResourceEntry],
    native_leaves: &[NativeLeaf],
    selected: &mut Option<usize>,
    filter: &mut String,
    native_filter: &mut String,
    show_new_project: &mut bool,
    show_authoring: &mut bool,
    author_parent: &mut String,
    author_id: &mut i32,
    show_mods: &mut bool,
    mod_id: &mut String,
    new_project_dir: &mut String,
    new_project_name: &mut String,
    left_panel_visible: &mut bool,
    right_panel_visible: &mut bool,
    active_toolbox_tab: &mut usize,
    sidebar_width: &mut f32,
    inspector_width: &mut f32,
    log_height: &mut f32,
    is_busy: bool,
    progress_value: f32,
    progress_label: &str,
    catalog: &i18n::Catalog,
    actions: &Rc<RefCell<Vec<GuiAction>>>,
    mono_font: Option<dear_imgui_rs::FontId>,
    bold_font: Option<dear_imgui_rs::FontId>,
    project: Option<&PathBuf>,
    scene_tex: Option<dear_imgui_wgpu::ExternalTextureId>,
    scene_info: Option<(bool, f32, f32, f32)>, // playing, time, duration, frame_rate
    tex_preview: &mut TexturePreview,
    mesh_stats: &mut MeshStatsCache,
    rig_cache: &mut RigCache,
    facefx_cache: &mut FaceFxCache,
    transform: &mut [[f32; 3]; 3],
    on_update_transform: &dyn Fn(),
    entities: &[SceneEntity],
    active_entity: Option<usize>,
    viewport_settings: &mut ViewportSettings,
    on_view: &dyn Fn(u8),
    on_frame: &dyn Fn(),
    on_add: &dyn Fn(u8),
    on_reset_transform: &dyn Fn(),
    on_dup: &dyn Fn(),
    on_del: &dyn Fn(),
    on_select_object: &dyn Fn(),
    scene: Option<&scene::SceneRenderer>,

    on_orbit: &dyn Fn(f32, f32),
    on_zoom: &dyn Fn(f32),
    on_load_mesh: &dyn Fn(),
    on_load_anim: &dyn Fn(),
    on_load_texture: &dyn Fn(),
    on_toggle_play: &dyn Fn(),
    on_set_time: &dyn Fn(f32),
    on_pack: &dyn Fn(),
    on_new_project: &dyn Fn(),
    on_open: &dyn Fn(),
    on_unpack: &dyn Fn(),
    native_leaf: Option<&treovl_core::engine::container::native_edit::NativeLeaf>,
    selected_native: &mut Option<usize>,
    element_hex: &mut String,
    element_msg: &mut String,
    on_open_leaf: &dyn Fn(usize),
    on_apply_element: &dyn Fn(usize, String),
    on_restore_element: &dyn Fn(usize),
) {
    // Slint-style workspace: one full-window surface with a top menu bar,
    // three workspace tabs, a colored Toolbox and a three-column editor area.
    draw_menu_bar(
        ui,
        status,
        on_pack,
        on_open,
        &on_unpack,
        show_new_project,
        show_authoring,
        show_mods,
        actions,
        catalog,
        project,
        resources.len(),
    );

    let avail = ui.io().display_size();
    // Leave room for the main menu bar drawn before this window.
    let menu_h = 20.0;
    let root_flags = dear_imgui_rs::WindowFlags::NO_TITLE_BAR
        | dear_imgui_rs::WindowFlags::NO_RESIZE
        | dear_imgui_rs::WindowFlags::NO_MOVE
        | dear_imgui_rs::WindowFlags::NO_COLLAPSE
        | dear_imgui_rs::WindowFlags::NO_SCROLLBAR
        | dear_imgui_rs::WindowFlags::NO_SCROLL_WITH_MOUSE;
    ui.window("##workspace_root")
        .position([0.0, menu_h], Condition::Always)
        .size([avail[0], avail[1] - menu_h], Condition::Always)
        .flags(root_flags)
        .build(|| {
            if let Some(_bar) = ui.tab_bar("##workspace_tabs") {
                if let Some(_tab) = ui.tab_item(catalog.tr("ui.imgui.studio_workspace")) {
                    draw_studio_workspace(
                        ui,
                        resources,
                        selected,
                        filter,
                        scene_tex,
                        scene_info,
                        on_orbit,
                        on_zoom,
                        on_load_anim,
                        on_load_texture,
                        on_toggle_play,
                        on_set_time,
                        project,
                        on_load_mesh,
                        on_pack,
                        status,
                        bold_font,
                        left_panel_visible,
                        right_panel_visible,
                        active_toolbox_tab,
                        sidebar_width,
                        inspector_width,
                        log_height,
                        is_busy,
                        progress_value,
                        progress_label,
                        log,
                        mono_font,
                        viewport_settings,
                        on_view,
                        on_frame,
                        on_add,
                        on_reset_transform,
                        on_dup,
                        on_del,
                        on_select_object,
                        scene,
                        actions,
                        tex_preview,
                        mesh_stats,
                        rig_cache,
                        facefx_cache,
                        transform,
                        on_update_transform,
                        entities,
                        active_entity,
                        catalog,
                    );
                }
                if let Some(_tab) = ui.tab_item(catalog.tr("ui.imgui.native_editor")) {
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
                }
            }
        });

    // Authoring popup: real Add Leaf / Add Container operations.
    if *show_authoring {
        ui.open_popup("Add Leaf / Container");
    }
    if let Some(_popup) = ui.begin_popup("Add Leaf / Container") {
        ui.text("Parent path (e.g. 0/23):");
        ui.input_text("##author_parent", author_parent).build();
        ui.text("Type ID (-1 = auto):");
        ui.input_int("##author_id", author_id);
        let id = if *author_id < 0 {
            None
        } else {
            Some(*author_id as u32)
        };
        if ui.button("Add Leaf... (raw .bin)") {
            actions.borrow_mut().push(GuiAction::AddLeaf {
                parent: author_parent.clone(),
                id,
            });
            *show_authoring = false;
            ui.close_current_popup();
        }
        ui.same_line();
        if ui.button("Add Container") {
            actions.borrow_mut().push(GuiAction::AddContainer {
                parent: author_parent.clone(),
                id,
            });
            *show_authoring = false;
            ui.close_current_popup();
        }
        ui.same_line();
        if ui.button("Cancel") {
            *show_authoring = false;
            ui.close_current_popup();
        }
    }

    // Mods popup: pick a mod id and apply/revert it for real.
    if *show_mods {
        ui.open_popup("Mods");
    }
    if let Some(_popup) = ui.begin_popup("Mods") {
        ui.text("Mod ID:");
        ui.input_text("##mod_id", mod_id).build();
        let mods_dir = project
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
        if ui.button("Apply Mod") && !mod_id.is_empty() {
            actions
                .borrow_mut()
                .push(GuiAction::ApplyMod { id: mod_id.clone() });
        }
        ui.same_line();
        if ui.button("Revert Mod") && !mod_id.is_empty() {
            actions
                .borrow_mut()
                .push(GuiAction::RevertMod { id: mod_id.clone() });
        }
        ui.separator();
        if ui.button("Close") {
            *show_mods = false;
            ui.close_current_popup();
        }
    }

    if *show_new_project {
        ui.open_popup("New Project");
    }
    if let Some(_popup) = ui.begin_popup("New Project") {
        ui.text("Directory:");
        ui.input_text("##np_dir", new_project_dir).build();
        ui.text("Package name:");
        ui.input_text("##np_name", new_project_name).build();
        if ui.button("Create") {
            on_new_project();
            ui.close_current_popup();
        }
        ui.same_line();
        if ui.button("Cancel") {
            *show_new_project = false;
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
    let dl = ui.get_foreground_draw_list();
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
        "LMB orbit  |  Wheel zoom",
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
pub(crate) fn splitter_bar(
    ui: &Ui,
    id: &str,
    width: &mut f32,
    min: f32,
    max: f32,
    invert: bool,
    visible: &mut bool,
) {
    let h = ui.content_region_avail()[1].max(24.0);
    let p = ui.cursor_screen_pos();

    // Hit area first (so `is_item_hovered` refers to the splitter).
    ui.invisible_button(id, [8.0, h]);
    let hovered = ui.is_item_hovered();
    let active = ui.is_item_active();

    // Draw the divider visuals on the foreground draw list.
    let dl = ui.get_foreground_draw_list();
    let bg = if hovered || active {
        [
            0x3e as f32 / 255.0,
            0x3e as f32 / 255.0,
            0x42 as f32 / 255.0,
            1.0,
        ]
    } else {
        [
            0x14 as f32 / 255.0,
            0x14 as f32 / 255.0,
            0x14 as f32 / 255.0,
            1.0,
        ]
    };
    dl.add_rect([p[0], p[1]], [p[0] + 8.0, p[1] + h], bg)
        .filled(true)
        .build();
    let gx = p[0] + 3.0;
    let gy = p[1] + (h - 24.0) * 0.5;
    let grip = [
        0x80 as f32 / 255.0,
        0x80 as f32 / 255.0,
        0x80 as f32 / 255.0,
        1.0,
    ];
    dl.add_rect([gx, gy], [gx + 2.0, gy + 24.0], grip)
        .filled(true)
        .build();

    if active && ui.is_mouse_dragging(dear_imgui_rs::MouseButton::Left) {
        let d = ui.mouse_drag_delta(dear_imgui_rs::MouseButton::Left);
        let delta = if invert { -d[0] } else { d[0] };
        let next = *width + delta;
        // Dragging past the minimum collapses the panel (Blender-style),
        // matching how the toggle buttons hide/show panels in Slint.
        if next < min * 0.6 {
            *visible = false;
        } else {
            *width = next.clamp(min, max);
        }
        ui.reset_mouse_drag_delta(dear_imgui_rs::MouseButton::Left);
    }
}

/// Horizontal splitter for stacking the terminal log under the viewport.
pub(crate) fn hsplitter_bar(ui: &Ui, id: &str, height: &mut f32, min: f32, max: f32) {
    let w = ui.content_region_avail()[0].max(24.0);
    let p = ui.cursor_screen_pos();
    ui.invisible_button(id, [w, 6.0]);
    let hovered = ui.is_item_hovered();
    let active = ui.is_item_active();
    let dl = ui.get_foreground_draw_list();
    let col = if hovered || active {
        [
            0x3e as f32 / 255.0,
            0x3e as f32 / 255.0,
            0x42 as f32 / 255.0,
            1.0,
        ]
    } else {
        [
            0x14 as f32 / 255.0,
            0x14 as f32 / 255.0,
            0x14 as f32 / 255.0,
            1.0,
        ]
    };
    dl.add_rect([p[0], p[1]], [p[0] + w, p[1] + 6.0], col)
        .filled(true)
        .build();
    if active && ui.is_mouse_dragging(dear_imgui_rs::MouseButton::Left) {
        let d = ui.mouse_drag_delta(dear_imgui_rs::MouseButton::Left);
        *height = (*height - d[1]).clamp(min, max);
        ui.reset_mouse_drag_delta(dear_imgui_rs::MouseButton::Left);
    }
}

/// Thin edge handle shown when a panel is collapsed; dragging it inward
/// restores the panel (Blender-style). `from_left` = handle on the left edge.
pub(crate) fn restore_splitter(
    ui: &Ui,
    id: &str,
    width: &mut f32,
    default: f32,
    from_left: bool,
    visible: &mut bool,
) {
    let h = ui.content_region_avail()[1].max(24.0);
    let p = ui.cursor_screen_pos();
    const HANDLE_W: f32 = 14.0;
    ui.invisible_button(id, [HANDLE_W, h]);
    let hovered = ui.is_item_hovered();
    let active = ui.is_item_active();
    let clicked = ui.is_item_clicked();
    let dl = ui.get_foreground_draw_list();
    let col = if hovered || active {
        [
            0x4a as f32 / 255.0,
            0x4a as f32 / 255.0,
            0x52 as f32 / 255.0,
            1.0,
        ]
    } else {
        [
            0x2b as f32 / 255.0,
            0x2d as f32 / 255.0,
            0x31 as f32 / 255.0,
            1.0,
        ]
    };
    dl.add_rect([p[0], p[1]], [p[0] + HANDLE_W, p[1] + h], col)
        .filled(true)
        .build();
    let gy = p[1] + (h - 24.0) * 0.5;
    dl.add_rect(
        [p[0] + 6.0, gy],
        [p[0] + 8.0, gy + 24.0],
        [0xa0 as f32 / 255.0; 4],
    )
    .filled(true)
    .build();

    // A click always restores the panel; dragging inward works as before.
    let mut restore = clicked;
    if active && ui.is_mouse_dragging(dear_imgui_rs::MouseButton::Left) {
        let d = ui.mouse_drag_delta(dear_imgui_rs::MouseButton::Left);
        let inward = if from_left { d[0] > 4.0 } else { d[0] < -4.0 };
        if inward {
            restore = true;
        }
        ui.reset_mouse_drag_delta(dear_imgui_rs::MouseButton::Left);
    }
    if restore {
        *width = default;
        *visible = true;
    }
}

/// Docked terminal log.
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
