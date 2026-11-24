//! Blender-style slide-out panel on the right edge of the viewport.
use dear_imgui_rs::{Condition, Ui, WindowFlags};

use super::*;

pub(crate) fn draw_toolbox(
    ui: &Ui,
    active_toolbox_tab: &mut usize,
    actions: &Rc<RefCell<Vec<GuiAction>>>,
    catalog: &i18n::Catalog,
) {
    ui.text(catalog.tr("ui.imgui.toolbox"));
    ui.same_line();
    const TABS: [(&str, u32); 5] = [
        ("Localization", 0x3e6a90),
        ("Lighting & Env", 0xd28e1b),
        ("3D & Maps", 0x23a55a),
        ("Collision & Fonts", 0x5865f2),
        ("Textures & Audio", 0xb57a16),
    ];
    const TAB_ICONS: [&str; 5] = [
        icons::LOCALIZATION,
        icons::LIGHTING,
        icons::MAPS_3D,
        icons::COLLISION,
        icons::TEXTURES,
    ];
    for (i, (label, col)) in TABS.iter().enumerate() {
        if i > 0 {
            ui.same_line();
        }
        let active = *active_toolbox_tab == i;
        let color = if active {
            [
                ((col >> 16) & 0xff) as f32 / 255.0,
                ((col >> 8) & 0xff) as f32 / 255.0,
                (col & 0xff) as f32 / 255.0,
                1.0,
            ]
        } else {
            [
                0x20 as f32 / 255.0,
                0x21 as f32 / 255.0,
                0x24 as f32 / 255.0,
                1.0,
            ]
        };
        if accent_button(ui, &format!("{} {}", TAB_ICONS[i], label), color) {
            *active_toolbox_tab = i;
        }
    }
    ui.separator();

    const ACTIONS: [[(&str, u32); 7]; 5] = [
        [
            ("8LD -> XML", 0xd28e1b),
            ("8LD -> XML (Batch)", 0xd28e1b),
            ("XML -> 8LD", 0x23a55a),
            ("XML -> 8LD (Batch)", 0x23a55a),
            ("VPK -> JSON", 0x3e6a90),
            ("JSON -> VPK", 0x1c8849),
            ("", 0),
        ],
        [
            ("DTA -> JSON", 0xd28e1b),
            ("JSON -> DTA", 0x23a55a),
            ("ENV -> JSON", 0x3e6a90),
            ("JSON -> ENV", 0x1c8849),
            ("Load HDRI...", 0x9b59b6),
            ("", 0),
            ("", 0),
        ],
        [
            ("Unpack (PRP / OMP)...", 0x3e6a90),
            ("Pack Project", 0x23a55a),
            ("Pack Map (.omp)", 0xd28e1b),
            ("Mesh -> GLB", 0x5865f2),
            ("Mesh -> OBJ", 0x5865f2),
            ("Inject 3D", 0x9b59b6),
            ("Terrain 3D", 0x7f8c8d),
        ],
        [
            ("Collision -> 3D GLB", 0xd28e1b),
            ("Inject GLB into Collision", 0x23a55a),
            ("Font CLB -> JSON", 0x3e6a90),
            ("JSON -> Font CLB", 0x1c8849),
            ("", 0),
            ("", 0),
            ("", 0),
        ],
        [
            ("Texture -> DDS/TGA", 0xd28e1b),
            ("Inject DDS into Texture", 0x23a55a),
            ("Audio -> WAV", 0x3e6a90),
            ("Inject WAV into Audio", 0x1c8849),
            ("", 0),
            ("", 0),
            ("", 0),
        ],
    ];
    for (i, (label, col)) in ACTIONS[*active_toolbox_tab].iter().enumerate() {
        if label.is_empty() {
            continue;
        }
        if i > 0 {
            ui.same_line();
        }
        let c = [
            ((col >> 16) & 0xff) as f32 / 255.0,
            ((col >> 8) & 0xff) as f32 / 255.0,
            (col & 0xff) as f32 / 255.0,
            1.0,
        ];
        if accent_button(ui, label, c) {
            actions.borrow_mut().push(GuiAction::Convert {
                tab: *active_toolbox_tab,
                idx: i,
            });
        }
    }
}

/// Draws a Blender-style N-panel over the right edge of the 3D viewport.
pub(crate) fn draw_n_panel(
    ui: &Ui,
    vp: &mut ViewportSettings,
    actions: &Rc<RefCell<Vec<GuiAction>>>,
    catalog: &i18n::Catalog,
    active_toolbox_tab: &mut usize,
) {
    let [vx, vy] = vp.view_screen_pos;
    let x = vx + vp.view_size[0] - 320.0;
    ui.window("##n_panel")
        .position([x, vy], Condition::Always)
        .size([320.0, vp.view_size[1].max(200.0)], Condition::Always)
        .flags(
            WindowFlags::NO_TITLE_BAR
                | WindowFlags::NO_COLLAPSE
                | WindowFlags::NO_RESIZE
                | WindowFlags::NO_MOVE
                | WindowFlags::NO_SCROLLBAR,
        )
        .build(|| {
            ui.child_window("##n_body")
                .size([290.0, 0.0])
                .build(ui, || {
                    if ui.small_button("N <##close_n") {
                        vp.show_n_panel = false;
                    }
                    ui.separator();
                    match vp.n_tab {
                        // Item: object/display settings.
                        0 => {
                            ui.text_disabled("Item");
                            ui.separator();
                            draw_object_toolbar(ui, vp, actions);
                        }
                        // Tool: conversion toolbox.
                        1 => {
                            ui.text_disabled("Tool");
                            ui.separator();
                            draw_toolbox(ui, active_toolbox_tab, actions, catalog);
                        }
                        // View: viewport controls.
                        _ => {
                            ui.text_disabled("View");
                            ui.separator();
                            if ui.small_button("V##np_v") {
                                ui.open_popup("##np_view_menu");
                            }
                            if let Some(_p) = ui.begin_popup("##np_view_menu") {
                                let mut view = None;
                                let mut frame = false;
                                draw_view_menu(ui, &mut view, &mut frame);
                                if let Some(v) = view {
                                    actions.borrow_mut().push(GuiAction::View(v));
                                }
                                if frame {
                                    actions.borrow_mut().push(GuiAction::FrameSelected);
                                }
                            }
                            ui.same_line();
                            for (label, v) in [("A", 1u8), ("O", 2), ("F", 0)] {
                                if ui.small_button(format!("{label}##np_{label}")) {
                                    if label == "F" {
                                        actions.borrow_mut().push(GuiAction::FrameSelected);
                                    } else {
                                        actions.borrow_mut().push(GuiAction::View(v));
                                    }
                                }
                                ui.same_line();
                            }
                            ui.text_disabled("User Perspective");
                            ui.separator();
                            if ui.button_with_size("Ov", [50.0, 24.0]) {
                                ui.open_popup("##np_overlays");
                            }
                            if let Some(_p) = ui.begin_popup("##np_overlays") {
                                draw_overlays_popup(ui, vp);
                            }
                            ui.same_line();
                            if ui.button_with_size("Sh", [50.0, 24.0]) {
                                ui.open_popup("##np_shading");
                            }
                            if let Some(_p) = ui.begin_popup("##np_shading") {
                                draw_shading_popup(ui, vp);
                            }
                        }
                    }
                });

            // Blender-style vertical tab strip on the panel edge.
            ui.same_line();
            ui.child_window("##n_tabs")
                .size([28.0, 0.0])
                .build(ui, || {
                    for (i, label) in ["I", "T", "V"].iter().enumerate() {
                        let active = vp.n_tab == i as u8;
                        let col = if active {
                            [
                                0xd2 as f32 / 255.0,
                                0x8e as f32 / 255.0,
                                0x1b as f32 / 255.0,
                                1.0,
                            ]
                        } else {
                            [0x2b as f32 / 255.0, 0x2d as f32 / 255.0, 0x31 as f32 / 255.0, 1.0]
                        };
                        if accent_button(ui, &format!("{label}##ntab{i}"), col) {
                            vp.n_tab = i as u8;
                        }
                    }
                });
        });
}