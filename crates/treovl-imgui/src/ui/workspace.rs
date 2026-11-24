//! Three-column Studio Workspace with toolbox and docked log.
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use dear_imgui_rs::{TreeNodeFlags, Ui};

use super::*;
use toolbox::draw_toolbox;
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
    _on_view: &dyn Fn(u8),
    _on_frame: &dyn Fn(),
    _on_add: &dyn Fn(u8),
    _on_reset_transform: &dyn Fn(),
    _on_dup: &dyn Fn(),
    _on_del: &dyn Fn(),
    on_select_object: &dyn Fn(),
    scene: Option<&scene::SceneRenderer>,
    actions: &Rc<RefCell<Vec<GuiAction>>>,
    tex_preview: &mut TexturePreview,
    mesh_stats: &mut MeshStatsCache,
    rig_cache: &mut RigCache,
    facefx_cache: &mut FaceFxCache,
    character_index: &treovl_core::engine::project::CharacterIndex,
    selected_character: &mut Option<usize>,
    transform: &mut [[f32; 3]; 3],
    on_update_transform: &dyn Fn(),
    entities: &[SceneEntity],
    active_entity: Option<usize>,
    catalog: &i18n::Catalog,
) {
    draw_workspace_progress(ui, is_busy, progress_value, progress_label);

    // ---- Top panel: toolbox + every Object Editor setting ---------------
    draw_toolbox(ui, active_toolbox_tab, actions, catalog);
    ui.separator();
    draw_object_toolbar(
        ui,
        viewport_settings,
        actions,
        scene.and_then(|s| s.hdri_name()),
    );
    ui.separator();
    if viewport_settings.docks {
        docks::draw_docked_workspace(
            ui,
            resources,
            selected,
            filter,
            character_index,
            selected_character,
            viewport_settings,
            actions,
            project,
            on_load_mesh,
            scene,
            scene_tex,
            scene_info,
            scene.and_then(|s| s.face_timeline()),
            bold_font,
            mono_font,
            log,
            tex_preview,
            mesh_stats,
            rig_cache,
            facefx_cache,
            transform,
            on_update_transform,
            entities,
            active_entity,
            catalog,
            on_orbit,
            on_zoom,
            on_select_object,
            on_toggle_play,
            on_set_time,
        );
        draw_status_bar(ui, status);
        return;
    }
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
                        let list_h = ui.content_region_avail()[1].max(80.0);
                        draw_resources(
                            ui,
                            resources,
                            selected,
                            filter,
                            list_h,
                            selected_character.and_then(|i| character_index.characters.get(i)),
                            &mut viewport_settings.flags.character_filter,
                            &mut viewport_settings.auto_filter,
                        );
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
                    // The 3D view, with an animation bar and terminal log docked below.
                    let face_info = scene.and_then(|s| s.face_timeline());
                    let anim_h = if scene_info.is_some() && viewport_settings.anim_visible {
                        if viewport_settings.nla {
                            viewport_settings.animation_height
                        } else {
                            52.0
                        }
                    } else {
                        0.0
                    };
                    let log_h = if viewport_settings.log_visible {
                        *log_height
                    } else {
                        0.0
                    };
                    let avail = ui.content_region_avail();
                    // Two splitters: animation panel and terminal log.
                    let view_h = (avail[1] - log_h - anim_h - 12.0).max(64.0);
                    let view_size = [avail[0].max(64.0), view_h];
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
                    if scene_info.is_some() {
                        hsplitter_bar(
                            ui,
                            "##anim_splitter",
                            &mut viewport_settings.animation_height,
                            80.0,
                            420.0,
                            &mut viewport_settings.flags.anim_visible,
                            288.0,
                        );
                    }
                    draw_animation_bar(
                        ui,
                        scene_info,
                        face_info,
                        scene,
                        actions,
                        viewport_settings,
                        on_toggle_play,
                        on_set_time,
                        anim_h,
                    );
                    // Terminal log docked under the viewport via horizontal splitter.
                    hsplitter_bar(
                        ui,
                        "##log_splitter",
                        log_height,
                        40.0,
                        300.0,
                        &mut viewport_settings.flags.log_visible,
                        120.0,
                    );
                    if viewport_settings.log_visible {
                        ui.child_window("##docked_log")
                            .size([0.0, *log_height])
                            .border(true)
                            .build(ui, || draw_log(ui, log, mono_font));
                    }
                });
            draw_right_panel(
                ui,
                right_panel_visible,
                inspector_width,
                viewport_settings,
                selected,
                resources,
                bold_font,
                catalog,
                entities,
                active_entity,
                transform,
                on_update_transform,
                project,
                on_load_mesh,
                scene,
                actions,
                tex_preview,
                mesh_stats,
                rig_cache,
                facefx_cache,
                character_index,
                selected_character,
            );
        });
    draw_status_bar(ui, status);
}

fn draw_status_bar(ui: &Ui, status: &str) {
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

// ---- Extracted drawing helpers -------------------------------------------

fn draw_workspace_progress(ui: &Ui, is_busy: bool, progress_value: f32, progress_label: &str) {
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
}

#[allow(clippy::too_many_arguments)]
fn draw_viewport_overlays(
    ui: &Ui,
    view_pos: [f32; 2],
    view_size: [f32; 2],
    selected: &mut Option<usize>,
    resources: &[ResourceEntry],
    has_texture: bool,
    scene: Option<&scene::SceneRenderer>,
    viewport_settings: &ViewportSettings,
) {
    // Overlay hints drawn on top of the viewport.
    dl_overlay(ui, view_pos, view_size, selected, resources, has_texture);
    // Always show which rig is actually driving the animation.
    if let Some(name) = scene.and_then(|s| {
        let name = s.active_rig_name();
        (!name.is_empty()).then_some(name)
    }) {
        ui.get_foreground_draw_list().add_text(
            [view_pos[0] + 10.0, view_pos[1] + 22.0],
            [0.55, 0.85, 1.0, 1.0],
            format!("Rig: {name}"),
        );
    }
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
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_animation_bar(
    ui: &Ui,
    scene_info: Option<(bool, f32, f32, f32)>,
    face_info: Option<(f32, f32, f32)>,
    scene: Option<&scene::SceneRenderer>,
    actions: &Rc<RefCell<Vec<GuiAction>>>,
    viewport_settings: &ViewportSettings,
    on_toggle_play: &dyn Fn(),
    on_set_time: &dyn Fn(f32),
    anim_h: f32,
) {
    // Animation controls between the 3D view and the terminal log (Blender-style).
    if scene_info.is_some() {
        ui.child_window("##animation_bar")
            .size([0.0, anim_h])
            .border(false)
            .build(ui, || {
                if viewport_settings.nla {
                    draw_nla_editor(ui, scene, actions);
                    return;
                }
                let Some((playing, t, dur, fps)) = scene_info else {
                    return;
                };
                // --- Body timeline: only working controls ---
                if ui.button_with_size("|<<##tl_start", [34.0, 24.0]) {
                    on_set_time(0.0);
                }
                ui.same_line();
                if ui.button_with_size("<##tl_prev", [34.0, 24.0]) {
                    on_set_time(t - 1.0 / fps);
                }
                ui.same_line();
                if ui.button_with_size(
                    if playing { "||##tl_play" } else { ">##tl_play" },
                    [34.0, 24.0],
                ) {
                    on_toggle_play();
                }
                ui.same_line();
                if ui.button_with_size(">##tl_next", [34.0, 24.0]) {
                    on_set_time(t + 1.0 / fps);
                }
                ui.same_line();
                if ui.button_with_size(">|##tl_end", [34.0, 24.0]) {
                    on_set_time(dur);
                }
                ui.same_line();
                let frame = (t * fps).round() as i32;
                let total = (dur * fps).round() as i32;
                // One master phase drives body and FaceFX.
                let counter = if let Some((ft, fdur, ffps)) = face_info {
                    format!(
                        "Frame {frame} / {total}  |  Face {}/{}",
                        (ft * ffps).round() as i32,
                        (fdur * ffps).round() as i32
                    )
                } else {
                    format!("Frame {frame} / {total}")
                };
                ui.text(counter);
                ui.separator();
                ui.set_next_item_width(ui.content_region_avail_width());
                let mut scrub = t;
                if ui.slider("##timeline", 0.0, dur, &mut scrub) {
                    on_set_time(scrub);
                }
            });
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_right_panel(
    ui: &Ui,
    right_panel_visible: &mut bool,
    inspector_width: &mut f32,
    viewport_settings: &mut ViewportSettings,
    selected: &mut Option<usize>,
    resources: &[ResourceEntry],
    bold_font: Option<dear_imgui_rs::FontId>,
    catalog: &i18n::Catalog,
    entities: &[SceneEntity],
    active_entity: Option<usize>,
    transform: &mut [[f32; 3]; 3],
    on_update_transform: &dyn Fn(),
    project: Option<&PathBuf>,
    on_load_mesh: &dyn Fn(),
    scene: Option<&scene::SceneRenderer>,
    actions: &Rc<RefCell<Vec<GuiAction>>>,
    tex_preview: &mut TexturePreview,
    mesh_stats: &mut MeshStatsCache,
    rig_cache: &mut RigCache,
    facefx_cache: &mut FaceFxCache,
    character_index: &treovl_core::engine::project::CharacterIndex,
    selected_character: &mut Option<usize>,
) {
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
                let content_w = *inspector_width;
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
                        for (i, label) in ["ITEM", "SCENE", "TOOL"].iter().enumerate() {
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
                            if i < 2 {
                                ui.same_line();
                            }
                        }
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
                                        character_index,
                                        selected_character,
                                        entities,
                                        active_entity,
                                        catalog,
                                    );
                                }
                                if ui.collapsing_header(
                                    catalog.tr("ui.imgui.path"),
                                    TreeNodeFlags::NONE,
                                ) && let Some(idx) = *selected
                                    && let Some(r) = resources.get(idx)
                                {
                                    ui.text_wrapped(&r.path);
                                }
                                if ui.collapsing_header(
                                    catalog.tr("ui.imgui.links"),
                                    TreeNodeFlags::NONE,
                                ) {
                                    ui.text("No links");
                                }
                            }
                            // Tool: settings now live in the top panel.
                            _ => {
                                ui.text("Toolbox and settings are in the top panel.");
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
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_viewport_content(
    ui: &Ui,
    scene_tex: Option<dear_imgui_wgpu::ExternalTextureId>,
    view_pos: [f32; 2],
    view_size: [f32; 2],
    view_local: [f32; 2],
    selected: &mut Option<usize>,
    resources: &[ResourceEntry],
    scene: Option<&scene::SceneRenderer>,
    viewport_settings: &mut ViewportSettings,
    on_orbit: &dyn Fn(f32, f32),
    on_zoom: &dyn Fn(f32),
    on_select_object: &dyn Fn(),
) {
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

    draw_viewport_overlays(
        ui,
        view_pos,
        view_size,
        selected,
        resources,
        scene_tex.is_some(),
        scene,
        viewport_settings,
    );
    // Vertical tool shelf and axis gizmo (Blender-style).
    viewport_tool_shelf(ui, view_local, &mut viewport_settings.active_tool);
    // Axis gizmo and grid are drawn by the original treovl-render.
}
