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
                "draws {} in {} batches (opaque {} / blend {})  culled {}  tris {}  verts {}",
                stats.draw_calls,
                stats.batches,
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
            if stats.vb_probe_valid {
                let p = stats.vb_probe;
                lines.push(format!(
                    "[VB] inst={} tri={} idx=({},{},{}) slot={} exp=({:.2},{:.2},{:.2}) v0=({},{},{}) w=({:.3},{:.3},{:.3})",
                    p[0], p[1], p[2], p[3], p[4], p[14],
                    f32::from_bits(p[5]), f32::from_bits(p[6]), f32::from_bits(p[7]),
                    p[8], p[9], p[10],
                    f32::from_bits(p[11]), f32::from_bits(p[12]), f32::from_bits(p[13]),
                ));
                lines.push(format!(
                    "     sp=({:.1},{:.1}) ({:.1},{:.1}) ({:.1},{:.1}) px=({},{}) bary=({:.3},{:.3},{:.3}) total={:.3e} lam=({:.3e},{:.3e},{:.3e})",
                    f32::from_bits(p[24]), f32::from_bits(p[25]),
                    f32::from_bits(p[26]), f32::from_bits(p[27]),
                    f32::from_bits(p[28]), f32::from_bits(p[29]),
                    p[30] & 0xffff, p[30] >> 16,
                    f32::from_bits(p[16]), f32::from_bits(p[17]), f32::from_bits(p[18]),
                    f32::from_bits(p[15]),
                    f32::from_bits(p[19]), f32::from_bits(p[20]), f32::from_bits(p[21])
                ));
            }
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
    on_move_level_part: &dyn Fn(u32, [f32; 3]),
    on_rotate_level_part: &dyn Fn(u32, u8, f32),
) {
    if let Some(tex) = scene_tex {
        ui.image(tex.texture_id(), view_size);
    } else {
        ui.dummy(view_size);
    }
    // Classic orbit camera input; Free Camera is handled by winit in runtime.rs.
    // A level object being dragged takes the mouse from the orbit camera.
    let gizmo_active = viewport_settings.level_drag.is_some();
    // Screen-space handles of the selected part's transform gizmo.
    let gizmo_target = selected_level_part.and_then(|index| {
        scene
            .and_then(|s| s.level_parts().get(index))
            .map(|part| (index, part.position, part.entity_id))
    });
    let handles = gizmo_target
        .and_then(|(_, at, _)| scene.map(|s| gizmo_handles(s, at, view_pos, view_size)));
    // Axis under the cursor (rotation rings are hit by their drawn circle).
    let hovered_axis = match (handles, gizmo_target, scene) {
        (Some((origin, tip, size)), Some((_, at, _)), Some(s)) => {
            let mouse = ui.mouse_pos();
            let mut best = (20.0f32, None);
            for axis in 0..3 {
                let distance = if viewport_settings.active_tool == 3 {
                    ring_points(s, at, axis, size * 0.8, view_pos, view_size)
                        .windows(2)
                        .map(|pair| distance_to_segment(mouse, pair[0], pair[1]))
                        .fold(f32::INFINITY, f32::min)
                } else {
                    distance_to_segment(mouse, origin[axis], tip[axis])
                };
                if distance < best.0 {
                    best = (distance, Some(axis as u8));
                }
            }
            best.1
        }
        _ => None,
    };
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
                // Gizmo handles take the click before the object under them.
                if let Some(axis) = hovered_axis.filter(|_| inside) {
                    viewport_settings.level_drag_axis = Some(axis);
                    viewport_settings.level_drag_angle = handles.map(|(origin, _, _)| {
                        (mp[1] - origin[axis as usize][1]).atan2(mp[0] - origin[axis as usize][0])
                    });
                    viewport_settings.level_drag = gizmo_target.and_then(|(_, _, entity)| entity);
                    viewport_settings.selected_object = false;
                } else if inside && s.level_part_count() > 0 {
                    // A loaded level comes first: the nearest non-terrain part
                    // under the cursor. A click that hits no part clears it.
                    *selected_level_part = s.pick_level_part(ndc);
                    if selected_level_part.is_some() {
                        viewport_settings.selected_object = false;
                    }
                    // Pressing on an object starts a drag of its whole entity.
                    viewport_settings.level_drag = selected_level_part
                        .and_then(|index| s.level_parts().get(index))
                        .and_then(|part| part.entity_id);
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

    // Dragging a placed object moves it (along the grabbed axis or freely on
    // the ground) or turns it around the grabbed ring. The change is written
    // back to the Map editor entity.
    if let Some(entity_id) = viewport_settings.level_drag {
        if ui.is_mouse_down(dear_imgui_rs::MouseButton::Left) {
            let delta = ui.mouse_drag_delta(dear_imgui_rs::MouseButton::Left);
            ui.reset_mouse_drag_delta(dear_imgui_rs::MouseButton::Left);
            if let Some(s) = scene {
                let at = s
                    .level_parts()
                    .iter()
                    .find(|part| part.entity_id == Some(entity_id))
                    .map(|part| part.position)
                    .unwrap_or_else(|| s.camera_target());
                match viewport_settings.level_drag_axis {
                    Some(axis) if viewport_settings.active_tool == 3 => {
                        // Rotation: the mouse angle around the gizmo centre,
                        // read from the button state so it starts at once.
                        let center = ndc_to_screen(s.world_to_ndc(at), view_pos, view_size);
                        let mouse = ui.mouse_pos();
                        let current = (mouse[1] - center[1]).atan2(mouse[0] - center[0]);
                        if let Some(previous) = viewport_settings.level_drag_angle {
                            let mut turn = current - previous;
                            while turn > std::f32::consts::PI {
                                turn -= std::f32::consts::TAU;
                            }
                            while turn < -std::f32::consts::PI {
                                turn += std::f32::consts::TAU;
                            }
                            if turn.abs() > 1e-4 {
                                // A ring seen from the front turns the other
                                // way on screen than one seen from behind.
                                let dir = GIZMO_AXES[axis as usize];
                                let (_, forward) = s.view_ray([0.0, 0.0]);
                                let facing =
                                    dir[0] * forward.x + dir[1] * forward.y + dir[2] * forward.z;
                                let sign = if facing < 0.0 { -1.0 } else { 1.0 };
                                on_rotate_level_part(entity_id, axis, turn * sign);
                            }
                        }
                        viewport_settings.level_drag_angle = Some(current);
                    }
                    Some(axis) => {
                        if delta != [0.0, 0.0] {
                            let dir = GIZMO_AXES[axis as usize];
                            let origin = ndc_to_screen(s.world_to_ndc(at), view_pos, view_size);
                            let tip = ndc_to_screen(
                                s.world_to_ndc([at[0] + dir[0], at[1] + dir[1], at[2] + dir[2]]),
                                view_pos,
                                view_size,
                            );
                            let screen = [tip[0] - origin[0], tip[1] - origin[1]];
                            let length = (screen[0] * screen[0] + screen[1] * screen[1]).sqrt();
                            if length > 1e-3 {
                                // Pixels of the mouse delta along the axis,
                                // over the axis' pixels per world unit.
                                let pixels = (delta[0] * screen[0] + delta[1] * screen[1]) / length;
                                let amount = pixels / length.max(10.0);
                                on_move_level_part(
                                    entity_id,
                                    [dir[0] * amount, dir[1] * amount, dir[2] * amount],
                                );
                            }
                        }
                    }
                    None => {
                        if delta != [0.0, 0.0] {
                            let scale = s.world_units_per_pixel(at);
                            let (_, forward) = s.view_ray([0.0, 0.0]);
                            let flat_forward =
                                glam::Vec3::new(forward.x, 0.0, forward.z).normalize_or_zero();
                            let right = flat_forward.cross(glam::Vec3::Y);
                            let world = right * delta[0] * scale - flat_forward * delta[1] * scale;
                            on_move_level_part(entity_id, [world.x, 0.0, world.z]);
                        }
                    }
                }
            }
        } else {
            viewport_settings.level_drag = None;
            viewport_settings.level_drag_axis = None;
            viewport_settings.level_drag_angle = None;
        }
    }

    // Transform gizmo of the selected part, drawn over the viewport in the
    // style of Blender's axis handles: arrows (move), rings (rotate) and
    // squares (scale).
    if let (Some((origin, tip, size)), Some(s), Some((_, at, _))) = (handles, scene, gizmo_target) {
        let dl = ui.get_window_draw_list();
        let tool = viewport_settings.active_tool;
        let grabbed = viewport_settings.level_drag_axis;
        for axis in 0..3 {
            let active = hovered_axis == Some(axis as u8) || grabbed == Some(axis as u8);
            let color = if active {
                [1.0, 1.0, 0.6, 1.0]
            } else {
                GIZMO_COLORS[axis]
            };
            let thickness = if active { 4.0f32 } else { 2.5f32 };
            if tool == 3 {
                // Rotation ring in the plane perpendicular to the axis.
                let points = ring_points(s, at, axis, size * 0.8, view_pos, view_size);
                for pair in points.windows(2) {
                    dl.add_line(pair[0], pair[1], color)
                        .thickness(thickness.max(2.0))
                        .build();
                }
                continue;
            }
            dl.add_line(origin[axis], tip[axis], color)
                .thickness(thickness)
                .build();
            let direction = [
                tip[axis][0] - origin[axis][0],
                tip[axis][1] - origin[axis][1],
            ];
            let length = (direction[0] * direction[0] + direction[1] * direction[1])
                .sqrt()
                .max(1e-3);
            let unit = [direction[0] / length, direction[1] / length];
            let perpendicular = [-unit[1], unit[0]];
            if tool == 4 {
                // Scale: a small square at the tip.
                let half = 4.0;
                let corners = [
                    [
                        tip[axis][0] - (perpendicular[0] + unit[0]) * half,
                        tip[axis][1] - (perpendicular[1] + unit[1]) * half,
                    ],
                    [
                        tip[axis][0] + (perpendicular[0] - unit[0]) * half,
                        tip[axis][1] + (perpendicular[1] - unit[1]) * half,
                    ],
                    [
                        tip[axis][0] + (perpendicular[0] + unit[0]) * half,
                        tip[axis][1] + (perpendicular[1] + unit[1]) * half,
                    ],
                    [
                        tip[axis][0] - (perpendicular[0] - unit[0]) * half,
                        tip[axis][1] - (perpendicular[1] - unit[1]) * half,
                    ],
                ];
                for corner in 0..4 {
                    dl.add_line(corners[corner], corners[(corner + 1) % 4], color)
                        .build();
                }
            } else {
                // Move: an arrow head at the tip.
                let back = [tip[axis][0] - unit[0] * 10.0, tip[axis][1] - unit[1] * 10.0];
                dl.add_line(
                    tip[axis],
                    [
                        back[0] + perpendicular[0] * 4.0,
                        back[1] + perpendicular[1] * 4.0,
                    ],
                    color,
                )
                .thickness(2.5)
                .build();
                dl.add_line(
                    tip[axis],
                    [
                        back[0] - perpendicular[0] * 4.0,
                        back[1] - perpendicular[1] * 4.0,
                    ],
                    color,
                )
                .thickness(2.5)
                .build();
            }
        }
        if let Some(axis) = grabbed {
            let mode = match tool {
                3 => "ROT",
                4 => "SCL",
                _ => "MOV",
            };
            let label = format!("{mode} {}", ["X", "Y", "Z"][axis as usize]);
            let anchor = origin[axis as usize];
            dl.add_text(
                [anchor[0] + 14.0, anchor[1] - 14.0],
                [1.0, 1.0, 0.6, 1.0],
                &label,
            );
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

/// World axes of the gizmo handles, in the viewport's Y-up space.
const GIZMO_AXES: [[f32; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
/// Axis colours (X red, Y green, Z blue), like Blender.
const GIZMO_COLORS: [[f32; 4]; 3] = [
    [0.95, 0.25, 0.25, 1.0],
    [0.35, 0.9, 0.35, 1.0],
    [0.35, 0.5, 1.0, 1.0],
];

/// Viewport NDC to screen pixels of the view rectangle.
fn ndc_to_screen(ndc: [f32; 2], view_pos: [f32; 2], view_size: [f32; 2]) -> [f32; 2] {
    [
        view_pos[0] + (ndc[0] * 0.5 + 0.5) * view_size[0],
        view_pos[1] + (0.5 - ndc[1] * 0.5) * view_size[1],
    ]
}

/// Screen-space origin and tip of the three axis handles, plus the world size
/// of the gizmo (it keeps a constant pixel length).
fn gizmo_handles(
    scene: &scene::SceneRenderer,
    at: [f32; 3],
    view_pos: [f32; 2],
    view_size: [f32; 2],
) -> ([[f32; 2]; 3], [[f32; 2]; 3], f32) {
    let size = scene.world_units_per_pixel(at) * 80.0;
    let origin_screen = ndc_to_screen(scene.world_to_ndc(at), view_pos, view_size);
    let mut origin = [[0.0; 2]; 3];
    let mut tip = [[0.0; 2]; 3];
    for axis in 0..3 {
        let dir = GIZMO_AXES[axis];
        let end = [
            at[0] + dir[0] * size,
            at[1] + dir[1] * size,
            at[2] + dir[2] * size,
        ];
        origin[axis] = origin_screen;
        tip[axis] = ndc_to_screen(scene.world_to_ndc(end), view_pos, view_size);
    }
    (origin, tip, size)
}

/// Shortest distance from a point to a segment, in pixels.
fn distance_to_segment(point: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let ab = [b[0] - a[0], b[1] - a[1]];
    let ap = [point[0] - a[0], point[1] - a[1]];
    let len2 = ab[0] * ab[0] + ab[1] * ab[1];
    let t = if len2 > 1e-6 {
        ((ap[0] * ab[0] + ap[1] * ab[1]) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let closest = [a[0] + ab[0] * t, a[1] + ab[1] * t];
    ((point[0] - closest[0]).powi(2) + (point[1] - closest[1]).powi(2)).sqrt()
}

/// Screen-space points of one rotation ring (32 segments), shared by the
/// gizmo draw and its hit test.
fn ring_points(
    scene: &scene::SceneRenderer,
    at: [f32; 3],
    axis: usize,
    radius: f32,
    view_pos: [f32; 2],
    view_size: [f32; 2],
) -> Vec<[f32; 2]> {
    let (u, v) = match axis {
        0 => ([0.0, 1.0, 0.0], [0.0, 0.0, 1.0]),
        1 => ([1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
        _ => ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
    };
    (0..=32)
        .map(|step| {
            let angle = step as f32 / 32.0 * std::f32::consts::TAU;
            let (c, s) = (angle.cos(), angle.sin());
            let point = [
                at[0] + (u[0] * c + v[0] * s) * radius,
                at[1] + (u[1] * c + v[1] * s) * radius,
                at[2] + (u[2] * c + v[2] * s) * radius,
            ];
            ndc_to_screen(scene.world_to_ndc(point), view_pos, view_size)
        })
        .collect()
}
