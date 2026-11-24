//! Viewport menus, overlays, tool shelf and popup panels.
use dear_imgui_rs::Ui;

use super::*;
pub(crate) fn draw_view_menu(ui: &Ui, on_view: &mut Option<u8>, on_frame: &mut bool) {
    ui.text("View");
    ui.separator();
    if ui.menu_item("Perspective") {
        *on_view = Some(0);
    }
    if ui.menu_item("Front (Numpad 1)") {
        *on_view = Some(1);
    }
    if ui.menu_item("Top (Numpad 7)") {
        *on_view = Some(2);
    }
    if ui.menu_item("Right (Numpad 3)") {
        *on_view = Some(3);
    }
    ui.separator();
    if ui.menu_item("Frame Selected") {
        *on_frame = true;
    }
}

/// Select menu: all / none / invert selection.
pub(crate) fn draw_select_menu(ui: &Ui, selected: &mut Option<usize>, count: usize) {
    ui.text("Select");
    ui.separator();
    if ui.menu_item("All") {
        *selected = Some(0);
    }
    if ui.menu_item("None") {
        *selected = None;
    }
    if ui.menu_item("Invert") {
        *selected = match *selected {
            Some(i) if i + 1 < count => Some(i + 1),
            _ => Some(0),
        };
    }
    ui.text_disabled(format!("{} items", count));
}

/// Add menu: default objects into the scene.
pub(crate) fn draw_add_menu(ui: &Ui, on_add: &mut Option<u8>) {
    ui.text("Add");
    ui.separator();
    if ui.menu_item("Mesh > Cube") {
        *on_add = Some(0);
    }
    if ui.menu_item("Light") {
        *on_add = Some(1);
    }
    if ui.menu_item("Camera") {
        *on_add = Some(2);
    }
}

/// Object menu: transform / duplicate / delete actions.
pub(crate) fn draw_object_menu(
    ui: &Ui,
    on_reset: &mut bool,
    on_dup: &mut bool,
    on_del: &mut bool,
    selected: Option<usize>,
) {
    ui.text("Object");
    ui.separator();
    if ui.menu_item("Reset Transform") {
        *on_reset = true;
    }
    if ui.menu_item("Duplicate") {
        *on_dup = true;
    }
    if ui.menu_item("Delete") {
        *on_del = true;
    }
    ui.separator();
    ui.text_disabled(if selected.is_some() {
        "1 selected"
    } else {
        "No selection"
    });
}

/// ASCII toggle button ΓÇö avoids the missing-glyph check mark of the Inter font.
pub(crate) fn ascii_toggle(ui: &Ui, label: &str, value: &mut bool) {
    let text = if *value {
        format!("[x] {label}")
    } else {
        format!("[ ] {label}")
    };
    if ui.button(text) {
        *value = !*value;
    }
}

/// Blender-style Viewport Overlays popup (full settings).
pub(crate) fn draw_overlays_popup(ui: &Ui, v: &mut ViewportSettings) {
    ui.text("Viewport Overlays");
    ui.separator();
    ui.text("Guides");
    ui.separator();
    ascii_toggle(ui, "Floor", &mut v.show_floor);
    ui.same_line();
    ascii_toggle(ui, "Axes", &mut v.show_axes);
    ascii_toggle(ui, "Grid", &mut v.show_grid);
    ui.text("Grid scale");
    ui.same_line();
    ui.input_int("##gridsub", &mut v.grid_subdiv);
    ui.separator();
    ui.text("Text");
    ui.separator();
    ascii_toggle(ui, "Stats", &mut v.show_stats);
    ui.same_line();
    ascii_toggle(ui, "Bones", &mut v.show_bones);
    ui.separator();
    ui.text("Geometry");
    ui.separator();
    ascii_toggle(ui, "Wireframe", &mut v.wireframe);
}

/// Blender-style Viewport Shading popup (studio lights, color, x-ray).
pub(crate) fn draw_shading_popup(ui: &Ui, v: &mut ViewportSettings) {
    ui.text("Viewport Shading");
    ui.separator();
    ui.text("Color");
    ui.separator();
    let modes = ["Theme", "Object", "Random"];
    for (i, m) in modes.iter().enumerate() {
        if i > 0 {
            ui.same_line();
        }
        if ui.button_with_size(*m, [70.0, 24.0]) {
            v.color_mode = i as u8;
        }
    }
    ui.separator();
    ui.text("Lighting");
    ui.separator();
    let lights = ["Studio", "MatCap", "Flat", "Scene"];
    for (i, m) in lights.iter().enumerate() {
        if i > 0 {
            ui.same_line();
        }
        if ui.button_with_size(*m, [65.0, 24.0]) {
            v.shading = i as u8;
        }
    }
    ui.separator();
    ascii_toggle(ui, "X-Ray", &mut v.xray);
}

/// Blender-style Viewport Gizmos popup.
pub(crate) fn draw_gizmos_popup(ui: &Ui, v: &mut ViewportSettings) {
    ui.text("Viewport Gizmos");
    ui.separator();
    ascii_toggle(ui, "Show gizmos", &mut v.show_gizmos);
    ui.separator();
    ui.text("Object Gizmos");
    ui.separator();
    ascii_toggle(ui, "Move", &mut v.gizmo_move);
    ui.same_line();
    ascii_toggle(ui, "Rotate", &mut v.gizmo_rotate);
    ui.same_line();
    ascii_toggle(ui, "Scale", &mut v.gizmo_scale);
    ui.separator();
    let orientations = ["Global", "Local", "View", "Cursor"];
    ui.text("Orientation");
    ui.same_line();
    if ui.button_with_size(orientations[v.orientation as usize], [72.0, 24.0]) {
        v.orientation = (v.orientation + 1) % orientations.len() as u8;
    }
}

/// Editable transform panel in Inspector: Location, Rotation, Scale.
pub(crate) fn draw_transform_editor(ui: &Ui, sel: Option<&ResourceEntry>, log: &Rc<RefCell<LogBuffer>>) {
    let title = if let Some(r) = sel {
        r.display_name.as_str()
    } else {
        "Default scene"
    };
    bold_text(ui, None, theme::accent::GOLD, title);
    ui.separator();
    const LABELS: [&str; 3] = ["Location", "Rotation", "Scale"];
    for (i, &label) in LABELS.iter().enumerate() {
        ui.text(format!("{label}:"));
        for j in 0..3 {
            let id = format!("##tr_{i}_{j}");
            ui.same_line();
            ui.set_next_item_width(56.0);
            let mut v = match (i, j) {
                (2, _) => 1.0,
                _ => 0.0,
            };
            ui.input_float(&id, &mut v);
        }
    }
    // Apply button: prompts a log entry since actual mesh edits are per-asset.
    if ui.button_with_size("Update Plane", [84.0, 22.0]) {
        log.borrow_mut()
            .push("[+] Transform updated (plane expansion: edit Plane JSON asset)");
    }
}
