//! Three-column Studio Workspace with toolbox and docked log.
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use dear_imgui_rs::{TreeNodeFlags, Ui};

use super::*;
use n_panel::draw_toolbox;
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_studio_workspace(
    ui: &Ui,
    resources: &[ResourceEntry],
    selected: &mut Option<usize>,
    filter: &mut String,
    scene_tex: Option<dear_imgui_wgpu::ExternalTextureId>,
    scene_info: Option<(bool, f32, f32, f32)>,
    on_orbit: &dyn Fn(f32, f32),
    on_zoom: &dyn Fn(f32),
    _on_load_anim: &dyn Fn(),
    _on_load_texture: &dyn Fn(),
    on_toggle_play: &dyn Fn(),
    on_set_time: &dyn Fn(f32),
    project: Option<&PathBuf>,
    on_load_mesh: &dyn Fn(),
    _on_pack: &dyn Fn(),
    status: &str,
    bold_font: Option<dear_imgui_rs::FontId>,
    left_panel_visible: &mut bool,
    right_panel_visible: &mut bool,
    active_toolbox_tab: &mut usize,
    sidebar_width: &mut f32,
    inspector_width: &mut f32,
    log_height: &mut f32,
    is_busy: bool,
    progress_value: f32,
    progress_label: &str,
    log: &Rc<RefCell<LogBuffer>>,
    mono_font: Option<dear_imgui_rs::FontId>,
    viewport_settings: &mut ViewportSettings,
    on_view: &dyn Fn(u8),
    on_frame: &dyn Fn(),
    on_add: &dyn Fn(u8),
    on_reset_transform: &dyn Fn(),
    on_dup: &dyn Fn(),
    on_del: &dyn Fn(),
    on_select_object: &dyn Fn(),
    scene: Option<&scene::SceneRenderer>,
    actions: &Rc<RefCell<Vec<GuiAction>>>,
    tex_preview: &mut TexturePreview,
    mesh_stats: &mut MeshStatsCache,
    rig_cache: &mut RigCache,
    facefx_cache: &mut FaceFxCache,
    transform: &mut [[f32; 3]; 3],
    on_update_transform: &dyn Fn(),
    entities: &[SceneEntity],
    active_entity: Option<usize>,
    catalog: &i18n::Catalog,
) {
    // ---- Progress bar (shown only while busy) -----------------------------
    if is_busy {
        let pct = progress_value.clamp(0.0, 1.0);
        let _bg = ui.push_style_color(
            dear_imgui_rs::StyleColor::PlotHistogram,
            [
                0x3e as f32 / 255.0,
                0x6a as f32 / 255.0,
                0x90 as f32 / 255.0,
                0.4,
            ],
        );
        let _frame = ui.push_style_color(
            dear_imgui_rs::StyleColor::FrameBg,
            [
                0x2b as f32 / 255.0,
                0x2d as f32 / 255.0,
                0x31 as f32 / 255.0,
                1.0,
            ],
        );
        let overlay = format!("{progress_label} ({}%)", (pct * 100.0).round() as i32);
        ui.progress_bar_with_overlay(pct, &overlay)
            .size([0.0, 24.0])
            .build();
        ui.separator();
    }

    // ---- Toolbox: 5 real category tabs + contextual action buttons ----------
    // ---- Three-column editor area (fills remaining height) ---------------
    let avail_h = ui.content_region_avail()[1] - 34.0; // reserve room for the status bar
    ui.child_window("##editor_area")
        .size([0.0, avail_h.max(120.0)])
        .flags(
            dear_imgui_rs::WindowFlags::NO_SCROLLBAR
                | dear_imgui_rs::WindowFlags::NO_SCROLL_WITH_MOUSE,
        )
        .build(ui, || {
            // Left: resource explorer ├óΓé¼ΓÇ¥ collapse/restore by dragging the splitter.
            // Note: draw_resources starts with a filter input. We keep margins aligned.
            if *left_panel_visible {
                ui.child_window("##resources_col")
                    .size([*sidebar_width, 0.0])
                    .border(true)
                    .build(ui, || {
                        // Reserve space for the Object Editor settings block so
                        // the resource list cannot push it out of the panel.
                        let avail_h = ui.content_region_avail()[1];
                        let list_h = (avail_h - 92.0).max(80.0);
                        draw_resources(ui, resources, selected, filter, list_h);
                        ui.separator();
                        draw_object_toolbar(ui, viewport_settings, actions);
                    });
                ui.same_line();
                splitter_bar(
                    ui,
                    "##left_splitter",
                    sidebar_width,
                    300.0,
                    650.0,
                    false,
                    left_panel_visible,
                );
                ui.same_line();
            } else {
                restore_splitter(
                    ui,
                    "##left_restore",
                    sidebar_width,
                    300.0,
                    true,
                    left_panel_visible,
                );
                ui.same_line();
            }

            // Center: 3D viewport (CE5 / Blender style ├óΓé¼ΓÇ¥ fills available space)
            // Reserve the 8px splitter/restore gutter so the collapsed right
            // panel still has a visible handle to drag from.
            let right_gutter = if *right_panel_visible {
                *inspector_width + 8.0
            } else {
                14.0
            };
            let center_w = ui.content_region_avail()[0] - right_gutter;
            ui.child_window("##center_col")
                .size([center_w.max(120.0), 0.0])
                .border(true)
                .flags(
                    dear_imgui_rs::WindowFlags::NO_SCROLLBAR
                        | dear_imgui_rs::WindowFlags::NO_SCROLL_WITH_MOUSE,
                )
                .build(ui, || {
                    // Blender-style viewport header ├óΓé¼ΓÇ¥ right-aligned compact menus.
                    // Compute the total width of the header widgets and push the
                    // Panel toggles stay pinned to the LEFT edge of the header.
                    if ui.button_with_size(
                        if *left_panel_visible { "L<<" } else { ">>L" },
                        [40.0, 24.0],
                    ) {
                        *left_panel_visible = !*left_panel_visible;
                    }
                    ui.same_line();
                    if ui.button_with_size(
                        if *right_panel_visible { "R>>" } else { "<<R" },
                        [40.0, 24.0],
                    ) {
                        *right_panel_visible = !*right_panel_visible;
                    }
                    ui.same_line();
                    if ui.button_with_size(
                        if viewport_settings.show_n_panel {
                            "N<"
                        } else {
                            "N>"
                        },
                        [34.0, 24.0],
                    ) {
                        viewport_settings.show_n_panel = !viewport_settings.show_n_panel;
                    }

                    if !viewport_settings.show_n_panel {
                        // View controls are right-aligned relative to the full child width.
                        let text_w = ui.calc_text_size("User Perspective")[0];
                        let controls_w = 34.0 * 4.0 + 38.0 * 3.0 + 8.0 * 6.0;
                        let hdr_w = controls_w + 8.0 + text_w;
                        // Right-align relative to the full child-window content width.
                        let win_w = ui.window_width();
                        if win_w > hdr_w {
                            ui.set_cursor_pos_x(win_w - hdr_w - 8.0);
                        }
                        if ui.button_with_size("V", [34.0, 24.0]) {
                            ui.open_popup("##view_menu");
                        }
                        if let Some(_p) = ui.begin_popup("##view_menu") {
                            let mut view = None;
                            let mut frame = false;
                            draw_view_menu(ui, &mut view, &mut frame);
                            if let Some(v) = view {
                                on_view(v);
                            }
                            if frame {
                                on_frame();
                            }
                        }
                        ui.same_line();
                        if ui.button_with_size("S", [34.0, 24.0]) {
                            ui.open_popup("##select_menu");
                        }
                        if let Some(_p) = ui.begin_popup("##select_menu") {
                            draw_select_menu(ui, selected, resources.len());
                        }
                        ui.same_line();
                        if ui.button_with_size("A", [34.0, 24.0]) {
                            ui.open_popup("##add_menu");
                        }
                        if let Some(_p) = ui.begin_popup("##add_menu") {
                            let mut add = None;
                            draw_add_menu(ui, &mut add);
                            if let Some(a) = add {
                                on_add(a);
                            }
                        }
                        ui.same_line();
                        if ui.button_with_size("O", [34.0, 24.0]) {
                            ui.open_popup("##object_menu");
                        }
                        if let Some(_p) = ui.begin_popup("##object_menu") {
                            let mut reset = false;
                            let mut dup = false;
                            let mut del = false;
                            draw_object_menu(ui, &mut reset, &mut dup, &mut del, *selected);
                            if reset {
                                on_reset_transform();
                            }
                            if dup {
                                on_dup();
                            }
                            if del {
                                on_del();
                            }
                        }
                        ui.same_line();
                        if ui.button_with_size("Ov", [38.0, 24.0]) {
                            ui.open_popup("##overlays_popup");
                        }
                        if let Some(_p) = ui.begin_popup("##overlays_popup") {
                            draw_overlays_popup(ui, viewport_settings);
                        }
                        ui.same_line();
                        if ui.button_with_size("Sh", [38.0, 24.0]) {
                            ui.open_popup("##shading_popup");
                        }
                        if let Some(_p) = ui.begin_popup("##shading_popup") {
                            draw_shading_popup(ui, viewport_settings);
                        }
                        ui.same_line();
                        if ui.button_with_size("Gz", [38.0, 24.0]) {
                            ui.open_popup("##gizmos_popup");
                        }
                        if let Some(_p) = ui.begin_popup("##gizmos_popup") {
                            draw_gizmos_popup(ui, viewport_settings);
                        }
                        ui.same_line();
                        ui.text_disabled("User Perspective");
                        ui.separator();
                    }

                    // The 3D view, with an animation bar and terminal log docked below.
                    let anim_h = if scene_info.is_some() { 48.0 } else { 0.0 };
                    let avail = ui.content_region_avail();
                    let view_h = (avail[1] - *log_height - anim_h - 6.0).max(64.0);
                    let view_size = [avail[0].max(64.0), view_h];
                    viewport_settings.view_size = view_size;
                    let view_pos = ui.cursor_screen_pos();
                    viewport_settings.view_screen_pos = view_pos;
                    let view_local = ui.cursor_pos();
                    if let Some(tex) = scene_tex {
                        ui.image(tex.texture_id(), view_size);
                    } else {
                        ui.dummy(view_size);
                    }
                    // Orbit / zoom anywhere in the viewport.
                    let gizmo_active = false;
                    if ui.is_mouse_hovering_rect(
                        view_pos,
                        [view_pos[0] + view_size[0], view_pos[1] + view_size[1]],
                    ) {
                        if ui.is_mouse_dragging(dear_imgui_rs::MouseButton::Left) && !gizmo_active {
                            let d = ui.mouse_drag_delta(dear_imgui_rs::MouseButton::Left);
                            on_orbit(d[0], d[1]);
                            ui.reset_mouse_drag_delta(dear_imgui_rs::MouseButton::Left);
                        }
                        if ui.get_mouse_wheel() != 0.0 {
                            on_zoom(ui.get_mouse_wheel());
                        }
                        // Exact triangle pick for loaded meshes; AABB fallback only
                        // for the default cube (which has no parsed geometry).
                        if ui.is_mouse_clicked(dear_imgui_rs::MouseButton::Left) {
                            let mp = ui.mouse_pos();
                            if let Some(s) = scene {
                                let inside = mp[0] >= view_pos[0]
                                    && mp[0] <= view_pos[0] + view_size[0]
                                    && mp[1] >= view_pos[1]
                                    && mp[1] <= view_pos[1] + view_size[1];
                                let ndc = [
                                    (mp[0] - view_pos[0]) / view_size[0].max(1.0) * 2.0 - 1.0,
                                    1.0 - (mp[1] - view_pos[1]) / view_size[1].max(1.0) * 2.0,
                                ];
                                let hit = if s.screen_bounds().is_some() {
                                    s.pick_mesh(ndc)
                                } else if inside {
                                    let ndc0 = s.world_to_ndc([0.0, 0.0, 0.0]);
                                    let cx = view_pos[0] + (ndc0[0] * 0.5 + 0.5) * view_size[0];
                                    let cy = view_pos[1] + (0.5 - ndc0[1] * 0.5) * view_size[1];
                                    ((mp[0] - cx).powi(2) + (mp[1] - cy).powi(2)).sqrt() < 70.0
                                } else {
                                    false
                                };
                                viewport_settings.selected_object = hit;
                                if hit {
                                    on_select_object();
                                }
                            }
                        }
                    }

                    // Overlay hints drawn on top of the viewport.
                    dl_overlay(
                        ui,
                        view_pos,
                        view_size,
                        selected,
                        resources,
                        scene_tex.is_some(),
                    );
                    // Bone-name overlay for the Names toggle.
                    if viewport_settings.names
                        && let Some(s) = scene
                    {
                        let dl = ui.get_foreground_draw_list();
                        for (name, ndc) in s.bone_labels() {
                            let x = view_pos[0] + (ndc[0] * 0.5 + 0.5) * view_size[0];
                            let y = view_pos[1] + (0.5 - ndc[1] * 0.5) * view_size[1];
                            dl.add_text([x + 2.0, y + 2.0], theme::accent::GOLD, &name);
                        }
                    }
                    // VL: joint indices (short labels next to bone names).
                    if viewport_settings.vertex_labels
                        && let Some(s) = scene
                    {
                        let dl = ui.get_foreground_draw_list();
                        for (idx, ndc) in s.joint_labels() {
                            let x = view_pos[0] + (ndc[0] * 0.5 + 0.5) * view_size[0];
                            let y = view_pos[1] + (0.5 - ndc[1] * 0.5) * view_size[1];
                            dl.add_text([x - 10.0, y + 12.0], [0.3, 0.8, 1.0, 1.0], &idx);
                        }
                    }
                    // Vertical tool shelf and axis gizmo (Blender-style).
                    viewport_tool_shelf(ui, view_local, &mut viewport_settings.active_tool);
                    // Axis gizmo and grid are drawn by the original treovl-render.

                    // Animation controls between the 3D view and the terminal log (Blender-style).
                    if let Some((playing, t, dur, fps)) = scene_info {
                        ui.child_window("##animation_bar")
                            .size([0.0, 48.0])
                            .border(false)
                            .build(ui, || {
                                // Blender-like Timeline header: menus, transport, frame range.
                                ui.text_disabled("View   Marker   Playback");
                                ui.same_line();
                                if ui.small_button("|<<##tl_start") {
                                    on_set_time(0.0);
                                }
                                ui.same_line();
                                if ui.small_button("<##tl_prev") {
                                    on_set_time(t - 1.0 / fps);
                                }
                                ui.same_line();
                                if ui.small_button(if playing {
                                    "||##tl_play"
                                } else {
                                    ">##tl_play"
                                }) {
                                    on_toggle_play();
                                }
                                ui.same_line();
                                if ui.small_button(">") {
                                    on_set_time(t + 1.0 / fps);
                                }
                                ui.same_line();
                                if ui.small_button(">|##tl_end") {
                                    on_set_time(dur);
                                }
                                ui.same_line();
                                let frame = (t * fps).round() as i32;
                                let total = (dur * fps).round() as i32;
                                ui.text(format!(
                                    "Frame {frame} / {total}  |  Start 0  End {total}"
                                ));
                                ui.separator();
                                let mut scrub = t;
                                if ui.slider("##timeline", 0.0, dur, &mut scrub) {
                                    on_set_time(scrub);
                                }
                            });
                    }

                    // Terminal log docked under the viewport via horizontal splitter.
                    hsplitter_bar(ui, "##log_splitter", log_height, 60.0, 300.0);
                    ui.child_window("##docked_log")
                        .size([0.0, *log_height])
                        .border(true)
                        .build(ui, || draw_log(ui, log, mono_font));
                });
            if *right_panel_visible {
                ui.same_line();
                splitter_bar(
                    ui,
                    "##right_splitter",
                    inspector_width,
                    220.0,
                    480.0,
                    true,
                    right_panel_visible,
                );
                ui.same_line();

                // Right: inspector
                ui.child_window("##inspector_col")
                    .size([*inspector_width, 0.0])
                    .border(true)
                    .build(ui, || {
                        let content_w = (*inspector_width - 30.0).max(120.0);
                        ui.child_window("##inspector_body")
                            .size([content_w, 0.0])
                            .build(ui, || {
                                bold_text(
                                    ui,
                                    bold_font,
                                    theme::accent::GOLD,
                                    &catalog.tr("ui.imgui.inspector"),
                                );
                                ui.separator();
                                if let Some(idx) = *selected {
                                    if let Some(r) = resources.get(idx) {
                                        ui.text(&r.display_name);
                                    }
                                } else {
                                    ui.text("No selection");
                                }
                                ui.separator();

                                // Blender-style Outliner is always visible at the top.
                                ui.text_colored(theme::accent::MINT, catalog.tr("ui.imgui.outliner"));
                                ui.child_window("##outliner")
                                    .size([0.0, 110.0])
                                    .border(true)
                                    .build(ui, || {
                                        for (i, ent) in entities.iter().enumerate() {
                                            ui.text(format!("[{}] {} ({})", i, ent.name, ent.kind));
                                        }
                                        if entities.is_empty() {
                                            ui.text("Use Add > Mesh / Light / Camera");
                                        }
                                        if let Some(i) = active_entity {
                                            ui.text(format!("Active: {i}"));
                                        }
                                    });
                                ui.separator();
                                match viewport_settings.props_tab {
                                    // Item: outliner + transform (Blender's Item tab).
                                    0 => {
                                        if ui.collapsing_header(
                                            catalog.tr("ui.imgui.transform"),
                                            TreeNodeFlags::DEFAULT_OPEN,
                                        ) {
                                            draw_transform_editor(
                                                ui,
                                                selected.and_then(|i| resources.get(i)),
                                                transform,
                                                on_update_transform,
                                            );
                                        }
                                    }
                                    // Scene: asset/mesh/animation inspectors.
                                    1 => {
                                        if ui.collapsing_header(
                                            catalog.tr("ui.imgui.properties"),
                                            TreeNodeFlags::DEFAULT_OPEN,
                                        ) {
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
                                                entities,
                                                active_entity,
                                                catalog,
                                            );
                                        }
                                        if ui.collapsing_header(catalog.tr("ui.imgui.path"), TreeNodeFlags::NONE)
                                            && let Some(idx) = *selected
                                            && let Some(r) = resources.get(idx)
                                        {
                                            ui.text_wrapped(&r.path);
                                        }
                                        if ui.collapsing_header(catalog.tr("ui.imgui.links"), TreeNodeFlags::NONE) {
                                            ui.text("No links");
                                        }
                                    }
                                    // Tool: toolbox + object settings.
                                    _ => {
                                        draw_toolbox(ui, active_toolbox_tab, actions, catalog);
                                        ui.separator();
                                        draw_object_toolbar(ui, viewport_settings, actions);
                                    }
                                }
                            });

                        ui.same_line();
                        ui.child_window("##props_tabs")
                            .size([28.0, 0.0])
                            .build(ui, || {
                                for (i, label) in ["O", "S", "T"].iter().enumerate() {
                                    let active = viewport_settings.props_tab == i as u8;
                                    let col = if active {
                                        [
                                            0xd2 as f32 / 255.0,
                                            0x8e as f32 / 255.0,
                                            0x1b as f32 / 255.0,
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
                                    if accent_button(ui, &format!("{label}##ptab{i}"), col) {
                                        viewport_settings.props_tab = i as u8;
                                    }
                                }
                            });
                    });
            } else {
                ui.same_line();
                restore_splitter(
                    ui,
                    "##right_restore",
                    inspector_width,
                    260.0,
                    false,
                    right_panel_visible,
                );
            }
        });
    if viewport_settings.show_n_panel {
        draw_n_panel(ui, viewport_settings, actions, catalog, active_toolbox_tab);
    }

    // ---- Status bar -------------------------------------------------------
    ui.separator();
    let status_color = if status.contains('!') || status.to_lowercase().contains("error") {
        theme::accent::RED
    } else {
        [
            0x4c as f32 / 255.0,
            0xaf as f32 / 255.0,
            0x50 as f32 / 255.0,
            1.0,
        ]
    };
    ui.text_colored(theme::accent::GOLD, "Project:");
    ui.same_line();
    ui.text_colored(status_color, status);
}
