//! Helpers shared by the CE dock layout: viewport overlays, timeline and progress.
use std::cell::RefCell;
use std::rc::Rc;

use dear_imgui_rs::Ui;

use super::*;

// ---- Extracted drawing helpers -------------------------------------------

pub(crate) fn draw_workspace_progress(
    ui: &Ui,
    is_busy: bool,
    progress_value: f32,
    progress_label: &str,
) {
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
        ui.get_window_draw_list().add_text(
            [view_pos[0] + 10.0, view_pos[1] + 22.0],
            [0.55, 0.85, 1.0, 1.0],
            format!("Rig: {name}"),
        );
    }
    // Bone-name overlay for the Names toggle.
    if viewport_settings.names
        && let Some(s) = scene
    {
        let dl = ui.get_window_draw_list();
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
        let dl = ui.get_window_draw_list();
        for (idx, ndc) in s.joint_labels() {
            let x = view_pos[0] + (ndc[0] * 0.5 + 0.5) * view_size[0];
            let y = view_pos[1] + (0.5 - ndc[1] * 0.5) * view_size[1];
            dl.add_text([x - 10.0, y + 12.0], [0.3, 0.8, 1.0, 1.0], &idx);
        }
    }
    // Statistics: FPS, draw calls, geometry and the visible level parts.
    if viewport_settings.show_stats {
        let mut lines = vec![format!("FPS {:.0}", viewport_settings.fps)];
        if let Some(s) = scene {
            let stats = s.render_stats();
            lines.push(format!(
                "draws {} (opaque {} / blend {})  culled {}  tris {}  verts {}",
                stats.draw_calls,
                stats.opaque_draws,
                stats.blended_draws,
                stats.culled,
                stats.triangles,
                stats.vertices
            ));
            let parts = s.level_parts();
            if !parts.is_empty() {
                let visible = parts
                    .iter()
                    .filter(|part| s.level_part_visible(part))
                    .count();
                lines.push(format!("level parts {visible}/{} visible", parts.len()));
            }
            lines.push(format!(
                "upload {:.1} ms  render {:.1} ms",
                stats.upload_ms, stats.render_ms
            ));
        }
        let dl = ui.get_window_draw_list();
        // Bottom-left, clear of the vertical tool shelf.
        let line_height = 15.0;
        let top = view_pos[1] + view_size[1] - lines.len() as f32 * line_height - 10.0;
        for (index, line) in lines.iter().enumerate() {
            dl.add_text(
                [view_pos[0] + 10.0, top + index as f32 * line_height],
                [0.75, 0.95, 0.75, 1.0],
                line,
            );
        }
    }
}

pub(crate) struct AnimationBar<'a> {
    pub scene_info: Option<(bool, f32, f32, f32)>,
    pub face_info: Option<(f32, f32, f32)>,
    pub scene: Option<&'a scene::SceneRenderer>,
    pub actions: &'a Rc<RefCell<Vec<GuiAction>>>,
    pub viewport_settings: &'a ViewportSettings,
    pub on_toggle_play: &'a dyn Fn(),
    pub on_set_time: &'a dyn Fn(f32),
    pub anim_h: f32,
}

pub(crate) fn draw_animation_bar(ui: &Ui, p: &AnimationBar<'_>) {
    // Animation controls between the 3D view and the terminal log (Blender-style).
    if p.scene_info.is_some() {
        ui.child_window("##animation_bar")
            .size([0.0, p.anim_h])
            .border(false)
            .build(ui, || {
                if p.viewport_settings.nla {
                    draw_nla_editor(ui, p.scene, p.actions);
                    return;
                }
                let Some((playing, t, dur, fps)) = p.scene_info else {
                    return;
                };
                // --- Body timeline: only working controls ---
                if ui.button_with_size("|<<##tl_start", [34.0, 24.0]) {
                    (p.on_set_time)(0.0);
                }
                ui.same_line();
                if ui.button_with_size("<##tl_prev", [34.0, 24.0]) {
                    (p.on_set_time)(t - 1.0 / fps);
                }
                ui.same_line();
                if ui.button_with_size(
                    if playing { "||##tl_play" } else { ">##tl_play" },
                    [34.0, 24.0],
                ) {
                    (p.on_toggle_play)();
                }
                ui.same_line();
                if ui.button_with_size(">##tl_next", [34.0, 24.0]) {
                    (p.on_set_time)(t + 1.0 / fps);
                }
                ui.same_line();
                if ui.button_with_size(">|##tl_end", [34.0, 24.0]) {
                    (p.on_set_time)(dur);
                }
                ui.same_line();
                let frame = (t * fps).round() as i32;
                let total = (dur * fps).round() as i32;
                // One master phase drives body and FaceFX.
                let counter = if let Some((ft, fdur, ffps)) = p.face_info {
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
                    (p.on_set_time)(scrub);
                }
            });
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
    selected_level_part: &mut Option<usize>,
    on_orbit: &dyn Fn(f32, f32),
    on_zoom: &dyn Fn(f32),
    on_pan: &dyn Fn(f32, f32, f32),

    on_select_object: &dyn Fn(),
) {
    if let Some(tex) = scene_tex {
        ui.image(tex.texture_id(), view_size);
    } else {
        ui.dummy(view_size);
    }
    // Classic orbit camera input; Free Camera is handled by winit in runtime.rs.
    let gizmo_active = false;
    if ui.is_mouse_hovering_rect(
        view_pos,
        [view_pos[0] + view_size[0], view_pos[1] + view_size[1]],
    ) {
        // In Free Camera mode input comes from winit (see apply_free_camera),
        // not from ImGui; here we only handle the classic orbit camera.
        if !viewport_settings.free_camera {
            if ui.is_mouse_dragging(dear_imgui_rs::MouseButton::Left) && !gizmo_active {
                let d = ui.mouse_drag_delta(dear_imgui_rs::MouseButton::Left);
                on_orbit(d[0], d[1]);
                ui.reset_mouse_drag_delta(dear_imgui_rs::MouseButton::Left);
            }
            if ui.is_key_down(dear_imgui_rs::Key::W) {
                on_pan(0.0, 1.0, 0.0);
            }
            if ui.is_key_down(dear_imgui_rs::Key::S) {
                on_pan(0.0, -1.0, 0.0);
            }
            if ui.is_key_down(dear_imgui_rs::Key::A) {
                on_pan(-1.0, 0.0, 0.0);
            }
            if ui.is_key_down(dear_imgui_rs::Key::D) {
                on_pan(1.0, 0.0, 0.0);
            }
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
                // A loaded level comes first: the nearest non-terrain part
                // under the cursor. A click that hits no part clears it.
                if inside && s.level_part_count() > 0 {
                    *selected_level_part = s.pick_level_part(ndc);
                    if selected_level_part.is_some() {
                        viewport_settings.selected_object = false;
                    }
                }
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
    // Camera mode toggle: Free Camera vs classic orbit.
    let saved = ui.cursor_pos();
    ui.set_cursor_pos([view_local[0] + 6.0, view_local[1] + 36.0 + 10.0 * 34.0]);
    let label = if viewport_settings.free_camera {
        "FREE"
    } else {
        "CLS"
    };
    if ui.button_with_size(label, [38.0, 30.0]) {
        viewport_settings.free_camera = !viewport_settings.free_camera;
        crate::logs::append(
            "treovl_app.log",
            &format!(
                "CAMERA_MODE {}",
                if viewport_settings.free_camera {
                    "FREE"
                } else {
                    "CLASSIC"
                }
            ),
        );
    }
    if ui.is_item_hovered() {
        ui.set_cursor_pos([view_local[0] + 46.0, view_local[1] + 44.0 + 10.0 * 34.0]);
        ui.text_colored(
            theme::accent::GOLD,
            if viewport_settings.free_camera {
                "Free Camera: RMB look + WASD fly (Shift faster)"
            } else {
                "Classic camera: LMB orbit + WASD pan"
            },
        );
    }
    ui.set_cursor_pos(saved);
    ui.dummy([0.0, 0.0]);
    // Axis gizmo and grid are drawn by the original treovl-render.
}
