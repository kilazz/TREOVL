//! Full NLA track editor: strip stack, weights, blend modes, mute/solo,
//! offsets, time scaling and fade envelopes, all driven by real commands.
use std::cell::RefCell;
use std::rc::Rc;

use dear_imgui_rs::{StyleColor, Ui};

use crate::scene::SceneRenderer;
use crate::state::{GuiAction, NlaBlend};

/// Draw the NLA editor inside the animation area.
pub(crate) fn draw_nla_editor(
    ui: &Ui,
    scene: Option<&SceneRenderer>,
    actions: &Rc<RefCell<Vec<GuiAction>>>,
) {
    let Some(scene) = scene else {
        ui.text_disabled("No scene");
        return;
    };
    let (time, duration, fps) = scene.timeline();
    let duration = duration.max(0.1);
    let tracks = scene.nla_tracks();
    let playing = scene.is_playing();

    // ---- Master transport -------------------------------------------------
    if ui.button_with_size("|<<##nla_home", [32.0, 22.0]) {
        actions.borrow_mut().push(GuiAction::SetTime(0.0));
    }
    ui.same_line();
    if ui.button_with_size("<##nla_prev", [32.0, 22.0]) {
        actions
            .borrow_mut()
            .push(GuiAction::SetTime(time - 1.0 / fps));
    }
    ui.same_line();
    if ui.button_with_size(
        if playing { "||##nla_play" } else { ">##nla_play" },
        [32.0, 22.0],
    ) {
        actions.borrow_mut().push(GuiAction::TogglePlay);
    }
    ui.same_line();
    if ui.button_with_size(">##nla_next", [32.0, 22.0]) {
        actions
            .borrow_mut()
            .push(GuiAction::SetTime(time + 1.0 / fps));
    }
    ui.same_line();
    if ui.button_with_size(">|##nla_end", [32.0, 22.0]) {
        actions.borrow_mut().push(GuiAction::SetTime(duration));
    }
    ui.same_line();
    let counter = if let Some((ft, fd, ff)) = scene.face_timeline() {
        format!(
            "B {}/{} | F {}/{}",
            (time * fps).round() as i32,
            (duration * fps).round() as i32,
            (ft * ff).round() as i32,
            (fd * ff).round() as i32
        )
    } else {
        format!("Frame {}/{}", (time * fps).round() as i32, (duration * fps).round() as i32)
    };
    ui.text(counter);
    ui.separator();

    let area_start = ui.cursor_screen_pos();
    let width = ui.content_region_avail_width().max(120.0);
    let px_per_sec = width / duration;

    // ---- Time ruler -------------------------------------------------------
    {
        let dl = ui.get_foreground_draw_list();
        let ruler_y = area_start[1] + 8.0;
        for tick in 0..=4 {
            let t = duration * tick as f32 / 4.0;
            let x = area_start[0] + t * px_per_sec;
            dl.add_line([x, ruler_y], [x, ruler_y + 6.0], [0.45, 0.48, 0.55, 1.0])
                .thickness(1.0)
                .build();
            dl.add_text(
                [x + 2.0, ruler_y - 12.0],
                [0.65, 0.68, 0.75, 1.0],
                format!("{t:.1}s"),
            );
        }
    }
    ui.dummy([width, 18.0]);

    // ---- Track stack ------------------------------------------------------
    for (i, track) in tracks.iter().enumerate() {
        let id = track.id;
        let mut blend_index = match track.blend {
            NlaBlend::Replace => 0,
            NlaBlend::Add => 1,
        };

        // Color chip + name.
        ui.text_colored(track.color, &track.name);
        ui.same_line();

        // Mute / Solo.
        let m_color = if track.muted {
            [0.85, 0.25, 0.25, 1.0]
        } else {
            [0.35, 0.35, 0.38, 1.0]
        };
        let _mc = ui.push_style_color(StyleColor::Button, m_color);
        if ui.small_button(format!("M##nla_m_{id}")) {
            actions.borrow_mut().push(GuiAction::NlaToggleMute(i));
        }
        drop(_mc);
        ui.same_line();
        let s_color = if track.solo {
            [0.95, 0.75, 0.20, 1.0]
        } else {
            [0.35, 0.35, 0.38, 1.0]
        };
        let _sc = ui.push_style_color(StyleColor::Button, s_color);
        if ui.small_button(format!("S##nla_s_{id}")) {
            actions.borrow_mut().push(GuiAction::NlaToggleSolo(i));
        }
        drop(_sc);
        ui.same_line();

        // Blend mode.
        ui.set_next_item_width(86.0);
        let blends = ["Replace", "Add"];
        if ui.combo(format!("##nla_blend_{id}"), &mut blend_index, &blends, |b| {
            std::borrow::Cow::Borrowed(*b)
        }) {
            let blend = if blend_index == 0 {
                NlaBlend::Replace
            } else {
                NlaBlend::Add
            };
            actions
                .borrow_mut()
                .push(GuiAction::NlaSetBlend { track: i, blend });
        }
        ui.same_line();

        // Influence, speed, fades.
        ui.text("W");
        ui.same_line();
        ui.set_next_item_width(70.0);
        let mut weight = track.weight;
        if ui.slider(format!("##nla_w_{id}"), 0.0, 1.0, &mut weight)
            && (weight - track.weight).abs() > 1e-3
        {
            actions
                .borrow_mut()
                .push(GuiAction::NlaSetWeight { track: i, weight });
        }
        ui.same_line();
        ui.text("Spd");
        ui.same_line();
        ui.set_next_item_width(60.0);
        let mut scale = track.time_scale;
        if ui.slider(format!("##nla_spd_{id}"), 0.1, 4.0, &mut scale)
            && (scale - track.time_scale).abs() > 1e-3
        {
            actions
                .borrow_mut()
                .push(GuiAction::NlaSetScale { track: i, scale });
        }
        ui.same_line();
        ui.text("Fade");
        ui.same_line();
        ui.set_next_item_width(60.0);
        let mut fade_in = track.fade_in;
        if ui.slider(format!("##nla_fi_{id}"), 0.0, 2.0, &mut fade_in)
            && (fade_in - track.fade_in).abs() > 1e-3
        {
            actions.borrow_mut().push(GuiAction::NlaSetFade {
                track: i,
                fade_in,
                fade_out: track.fade_out,
            });
        }
        ui.same_line();
        ui.set_next_item_width(60.0);
        let mut fade_out = track.fade_out;
        if ui.slider(format!("##nla_fo_{id}"), 0.0, 2.0, &mut fade_out)
            && (fade_out - track.fade_out).abs() > 1e-3
        {
            actions.borrow_mut().push(GuiAction::NlaSetFade {
                track: i,
                fade_in: track.fade_in,
                fade_out,
            });
        }
        ui.same_line();
        if ui.small_button(format!("Load##nla_{id}")) {
            actions
                .borrow_mut()
                .push(GuiAction::NlaLoadClip { track: i });
        }
        if i >= 2 {
            ui.same_line();
            if ui.small_button(format!("X##nla_del_{id}")) {
                actions.borrow_mut().push(GuiAction::NlaRemoveTrack(i));
            }
        }

        // Strip row.
        let before = ui.cursor_pos();
        let strip_screen = ui.cursor_screen_pos();
        ui.dummy([width, 18.0]);
        let strip_x = strip_screen[0] + track.offset * px_per_sec;
        let strip_w = (track.strip_length() * px_per_sec).max(4.0);
        let dl = ui.get_foreground_draw_list();
        let dim = if track.muted { 0.35 } else { 1.0 };
        let col = [
            track.color[0] * dim,
            track.color[1] * dim,
            track.color[2] * dim,
            1.0,
        ];
        if track.clip.is_some() {
            dl.add_rect(
                [strip_x, strip_screen[1] + 2.0],
                [strip_x + strip_w, strip_screen[1] + 16.0],
                col,
            )
            .filled(true)
            .build();
            let label = track
                .clip
                .as_ref()
                .map(|c| c.name.as_str())
                .unwrap_or("empty");
            dl.add_text([strip_x + 4.0, strip_screen[1] + 3.0], [0.05, 0.05, 0.07, 1.0], label);
        }
        // Drag the strip to re-time it.
        ui.set_cursor_pos(before);
        ui.invisible_button(format!("##nla_strip_{id}"), [width, 18.0]);
        if ui.is_item_active() && ui.is_mouse_dragging(dear_imgui_rs::MouseButton::Left) {
            let dx = ui.mouse_drag_delta(dear_imgui_rs::MouseButton::Left)[0];
            if dx.abs() > 0.5 {
                let offset = (track.offset + dx / px_per_sec).max(0.0);
                actions
                    .borrow_mut()
                    .push(GuiAction::NlaSetOffset { track: i, offset });
            }
        }
        ui.set_cursor_pos([before[0], before[1] + 18.0]);
    }

    // Playhead across the whole stack + footer controls.
    let area_end = ui.cursor_screen_pos();
    let play_x = area_start[0] + time.min(duration) * px_per_sec;
    ui.get_foreground_draw_list()
        .add_line([play_x, area_start[1]], [play_x, area_end[1]], [1.0, 0.85, 0.3, 0.95])
        .thickness(1.5)
        .build();

    ui.separator();
    ui.text(format!("Master: {time:.2}s / {duration:.2}s @ {fps:.1} fps"));
    ui.same_line();
    if ui.small_button("Add Track") {
        actions.borrow_mut().push(GuiAction::NlaAddTrack);
    }
}
