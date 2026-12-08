#![allow(dead_code)]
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

/// Compact colored toggle: green when ON, dark when OFF.
pub(crate) fn styled_toggle(ui: &Ui, label: &str, value: &mut bool) {
    let bg = if *value {
        [0.20, 0.62, 0.34, 1.0]
    } else {
        [0.17, 0.18, 0.21, 1.0]
    };
    let hover = if *value {
        [0.27, 0.72, 0.42, 1.0]
    } else {
        [0.24, 0.26, 0.30, 1.0]
    };
    let text_col = if *value {
        [0.04, 0.12, 0.05, 1.0]
    } else {
        [0.70, 0.72, 0.77, 1.0]
    };
    let _b = ui.push_style_color(dear_imgui_rs::StyleColor::Button, bg);
    let _h = ui.push_style_color(dear_imgui_rs::StyleColor::ButtonHovered, hover);
    let _a = ui.push_style_color(dear_imgui_rs::StyleColor::ButtonActive, bg);
    let _t = ui.push_style_color(dear_imgui_rs::StyleColor::Text, text_col);
    let mark = if *value { 'x' } else { ' ' };
    let text = format!("[{mark}] {label}");
    let w = (ui.calc_text_size(&text)[0] + 12.0).max(76.0);
    if ui.button_with_size(text, [w, 22.0]) {
        *value = !*value;
    }
}

/// Blender-style Viewport Overlays popup (full settings).
/// Blender-style object toolbar: small toggles in a row above the 3D view.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_object_toolbar(
    ui: &Ui,
    vp: &mut ViewportSettings,
    actions: &Rc<RefCell<Vec<GuiAction>>>,
    hdri: Option<&str>,
    on_view: &dyn Fn(u8),
    on_frame: &dyn Fn(),
    on_add: &dyn Fn(u8),
    on_reset_transform: &dyn Fn(),
    on_dup: &dyn Fn(),
    on_del: &dyn Fn(),
    on_load_anim: &dyn Fn(),
    on_load_texture: &dyn Fn(),
) {
    // ---- OBJECT: the old viewport-header actions, now in the CE toolbar --
    ui.text_colored(theme::accent::GOLD, "OBJ");
    ui.same_line();
    for (label, view) in [("Persp", 0u8), ("Front", 1), ("Top", 2), ("Side", 3)] {
        if wide_button(ui, label) {
            on_view(view);
        }
        ui.same_line();
    }
    if wide_button(ui, "Frame") {
        on_frame();
    }
    ui.same_line();
    if wide_button(ui, "Add Cube") {
        on_add(0);
    }
    ui.same_line();
    if wide_button(ui, "Dup") {
        on_dup();
    }
    ui.same_line();
    if wide_button(ui, "Del") {
        on_del();
    }
    ui.same_line();
    if wide_button(ui, "Reset") {
        on_reset_transform();
    }
    ui.same_line();
    if wide_button(ui, "Anim...") {
        on_load_anim();
    }
    ui.same_line();
    if wide_button(ui, "Texture...") {
        on_load_texture();
    }
    ui.separator();

    // ---- VIEW: overlays and camera -------------------------------------
    ui.text_colored(theme::accent::GOLD, "VIEW");
    ui.same_line();
    let was_wireframe = vp.wireframe;
    let was_surface_wire = vp.surface_wire;
    let flags = &mut vp.flags;
    let view_toggles: [(&str, &mut bool); 9] = [
        ("Grid", &mut flags.show_grid),
        ("Axes", &mut flags.show_axes),
        ("Gizmo", &mut flags.show_gizmos),
        ("Stats", &mut flags.show_stats),
        ("XRay", &mut flags.xray),
        ("Wire", &mut flags.wireframe),
        ("SurfW", &mut flags.surface_wire),
        ("Names", &mut flags.names),
        ("NLA", &mut flags.nla),
    ];
    for (label, value) in view_toggles {
        styled_toggle(ui, label, value);
        ui.same_line();
    }
    // Wireframe and surface-wire are different display modes; enabling one
    // clears the other so leaving Wire always restores clean shading.
    if flags.wireframe != was_wireframe && flags.wireframe {
        flags.surface_wire = false;
    }
    if flags.surface_wire != was_surface_wire && flags.surface_wire {
        flags.wireframe = false;
    }
    ui.same_line();
    if wide_button(ui, "Clean View") {
        flags.show_grid = false;
        flags.show_axes = false;
        flags.show_gizmos = false;
        flags.show_stats = false;
        flags.xray = false;
        flags.wireframe = false;
        flags.surface_wire = false;
        flags.names = false;
        flags.vertex_labels = false;
        vp.ssr_strength = 0.0;
    }
    ui.same_line();
    // Frustum culling on/off: with it off every part is drawn, which tells a
    // culling problem from a data one.
    styled_toggle(ui, "Cull", &mut vp.cull_level);
    ui.text("FOV");
    ui.same_line();
    ui.set_next_item_width(70.0);
    ui.slider("##fov", 20.0, 120.0, &mut vp.fov);
    ui.same_line();
    ui.text("Text");
    ui.same_line();
    ui.set_next_item_width(60.0);
    let font_scale = vp.font_scale;
    if ui.slider("##text_scale", 0.9, 1.5, &mut vp.font_scale)
        && (vp.font_scale - font_scale).abs() > 1e-3
    {
        actions
            .borrow_mut()
            .push(GuiAction::SetFontScale(vp.font_scale));
    }
    ui.separator();

    // ---- SKIN: skeleton, weights and animation mixing -------------------
    ui.text_colored(theme::accent::GOLD, "SKIN");
    ui.same_line();
    let skin_toggles: [(&str, &mut bool); 7] = [
        ("Skin", &mut flags.skinning),
        ("Root", &mut flags.root_motion),
        ("Mesh", &mut flags.show_mesh),
        ("Skel", &mut flags.show_skeleton),
        ("VL", &mut flags.vertex_labels),
        ("SkinDbg", &mut flags.skin_debug),
        ("SmoothW", &mut flags.smooth_weights),
    ];
    for (label, value) in skin_toggles {
        styled_toggle(ui, label, value);
        ui.same_line();
    }
    ui.text("bone");
    ui.same_line();
    ui.set_next_item_width(46.0);
    ui.input_int("##skindbg_bone", &mut vp.skin_debug_bone);
    ui.separator();

    // ---- LIGHT: shadows, AO and exposure --------------------------------
    ui.text_colored(theme::accent::GOLD, "LIGHT");
    ui.same_line();
    // Shading presets are exposed directly in the toolbar (the old popup was
    // defined but never opened), so switching to Flat is always one click.
    ui.text("Shade");
    ui.same_line();
    let shading_modes = ["Studio", "MatCap", "Flat", "Scene"];
    for (i, mode) in shading_modes.iter().enumerate() {
        if i > 0 {
            ui.same_line();
        }
        let label = if vp.shading == i as u8 {
            format!("[{mode}]")
        } else {
            (*mode).to_owned()
        };
        if wide_button(ui, label) {
            vp.shading = i as u8;
        }
    }
    ui.same_line();
    ui.text("Buf");
    ui.same_line();
    ui.set_next_item_width(120.0);
    let debug_labels = [
        "Off",
        "WorldNormal",
        "MappedNormal",
        "Tangent",
        "Depth",
        "AO",
        "Shadow",
        "SSR Hit",
        "SSR Color",
        "Gloss",
        "Source",
        "SSR Source",
        "BentNormal",
        "SoilMask",
        "SolidBlack",
        "SolidWhite",
        "MaskBlend",
        "Albedo",
        "LightingOnly",
        "TileIndex",
    ];
    let mut debug_index = vp.debug_view as usize;
    if ui.combo("##debug_view", &mut debug_index, &debug_labels, |s| {
        std::borrow::Cow::Borrowed(*s)
    }) {
        vp.debug_view = debug_index as u8;
    }
    ui.same_line();
    styled_toggle(ui, "Shadows", &mut vp.shadows);
    ui.same_line();
    styled_toggle(ui, "AO", &mut vp.ao);
    ui.same_line();
    ui.text("Bright");
    ui.same_line();
    ui.set_next_item_width(70.0);
    ui.slider("##bright", 0.0, 1.5, &mut vp.brightness);
    ui.same_line();
    ui.text("SSR");
    ui.same_line();
    ui.set_next_item_width(60.0);
    ui.slider("##ssr", 0.0, 1.0, &mut vp.ssr_strength);
    ui.same_line();
    ui.text("Far");
    ui.same_line();
    ui.set_next_item_width(90.0);
    ui.slider("##far_plane", 100.0, 200_000.0, &mut vp.far_plane);
    ui.same_line();
    ui.text("Speed");
    ui.same_line();
    ui.set_next_item_width(70.0);
    ui.slider("##camera_speed", 0.05, 50.0, &mut vp.camera_speed);
    ui.same_line();
    ui.set_next_item_width(120.0);
    let sets = ["Ground", "Underground", "Town", "Sky"];
    ui.combo("##lightset", &mut vp.light_set, &sets, |s| {
        std::borrow::Cow::Borrowed(*s)
    });
    ui.same_line();
    if wide_button(ui, "HDRI...")
        && let Some(path) = crate::dialogs::pick_file("Radiance HDR", &["hdr"])
    {
        actions.borrow_mut().push(GuiAction::LoadHdri(path));
    }
    ui.same_line();
    if wide_button(ui, "Cube...")
        && let Some(path) = crate::dialogs::pick_file("Cubemap (HDR cross / DDS)", &["hdr", "dds"])
    {
        actions.borrow_mut().push(GuiAction::LoadCubemap(path));
    }
    ui.same_line();
    if wide_button(ui, "Demo##demo_hdri") {
        actions.borrow_mut().push(GuiAction::LoadDemoHdri);
    }
    if let Some(name) = hdri {
        ui.text_colored(theme::accent::MINT, format!("HDRI: {name}"));
        ui.same_line();
        if wide_button(ui, "X##clear_hdri") {
            actions.borrow_mut().push(GuiAction::ClearHdri);
        }
    } else {
        ui.text_disabled("HDRI: none");
    }
    // ---- MARK: bottom row, short labels; only these checkboxes hide markers
    ui.separator();
    ui.text_colored(theme::accent::GOLD, "MARK");
    ui.same_line();
    for category in crate::actions::level_ops::marker_categories() {
        let mut hidden = vp.hidden_marker_categories.contains(category);
        let label = crate::actions::level_ops::marker_short_label(category);
        styled_toggle(ui, &label, &mut hidden);
        ui.same_line();
        if hidden {
            vp.hidden_marker_categories.insert(category.clone());
        } else {
            vp.hidden_marker_categories.remove(category);
        }
    }
    // ---- GRP: object group (layer) visibility of the loaded level ----------
    ui.separator();
    ui.text_colored(theme::accent::GOLD, "GRP");
    ui.same_line();
    styled_toggle(ui, "STAT", &mut vp.show_stats);
    ui.same_line();
    if wide_button(ui, "Layers...") {
        ui.open_popup("Level Groups");
    }
    if let Some(_popup) = ui.begin_popup("Level Groups") {
        if vp.level_groups.is_empty() {
            ui.text_disabled("no level loaded");
        } else {
            if ui.button("Show All") {
                vp.hidden_groups.clear();
            }
            ui.same_line();
            if ui.button("Hide All") {
                vp.hidden_groups = vp.level_groups.iter().cloned().collect();
            }
            ui.separator();
            for name in vp.level_groups.clone() {
                let mut hidden = vp.hidden_groups.contains(&name);
                if ui.checkbox(format!("{name}##grp"), &mut hidden) {
                    if hidden {
                        vp.hidden_groups.insert(name.clone());
                    } else {
                        vp.hidden_groups.remove(&name);
                    }
                }
            }
        }
    }
    // ---- LIGHTMAP: live UV/tiling controls for the on-disk OMP map --------
    ui.separator();
    ui.text_colored(theme::accent::GOLD, "LM/MSK");
    ui.same_line();
    let lm_slider = |label: &str, min: f32, max: f32, value: &mut f32| {
        ui.text(label);
        ui.same_line();
        ui.set_next_item_width(58.0);
        ui.slider(format!("##lm_{label}"), min, max, value);
        ui.same_line();
        // Exact numeric entry next to the slider; ImGui sliders also allow
        // typing on double-click, but this makes it explicit.
        ui.set_next_item_width(56.0);
        ui.input_float(format!("##lm_in_{label}"), value);
        ui.same_line();
    };
    lm_slider("SclU", -4.0, 4.0, &mut vp.lightmap_scale[0]);
    lm_slider("SclV", -4.0, 4.0, &mut vp.lightmap_scale[1]);
    lm_slider("OffU", -1.0, 1.0, &mut vp.lightmap_offset[0]);
    lm_slider("OffV", -1.0, 1.0, &mut vp.lightmap_offset[1]);
    lm_slider("Rot", -180.0, 180.0, &mut vp.lightmap_tuning[0]);
    lm_slider("Int", 0.0, 3.0, &mut vp.lightmap_tuning[1]);
    lm_slider("Amb", 0.0, 1.0, &mut vp.lightmap_tuning[2]);
    let mut flip_v = vp.lightmap_tuning[3] % 2.0 >= 0.5;
    styled_toggle(ui, "FlipV", &mut flip_v);
    vp.lightmap_tuning[3] =
        (if flip_v { 1.0 } else { 0.0 }) + (if vp.lightmap_invert { 2.0 } else { 0.0 });
    ui.same_line();
    styled_toggle(ui, "Inv", &mut vp.lightmap_invert);
    // Debug painting: cover the viewport with a solid colour to tell whether
    // bright spots come from geometry, textures or lighting.
    ui.same_line();
    let mut solid_black = vp.debug_view == 14;
    styled_toggle(ui, "Blk", &mut solid_black);
    ui.same_line();
    let mut solid_white = vp.debug_view == 15;
    styled_toggle(ui, "Wht", &mut solid_white);
    if solid_black {
        vp.debug_view = 14;
    } else if solid_white {
        vp.debug_view = 15;
    } else if vp.debug_view == 14 || vp.debug_view == 15 {
        vp.debug_view = 0;
    }
    // ---- MSK: SoilMask / MaskBlend transform, separate from LM ------------
    ui.separator();
    ui.text_colored(theme::accent::GOLD, "MSK");
    ui.same_line();
    let dbg_slider = |label: &str, min: f32, max: f32, value: &mut f32| {
        ui.text(label);
        ui.same_line();
        ui.set_next_item_width(56.0);
        ui.slider(format!("##dbg_{label}"), min, max, value);
        ui.same_line();
    };
    dbg_slider("ScU", -4.0, 4.0, &mut vp.mask_debug[0]);
    dbg_slider("ScV", -4.0, 4.0, &mut vp.mask_debug[1]);
    dbg_slider("OfU", -1.0, 1.0, &mut vp.mask_debug[2]);
    dbg_slider("OfV", -1.0, 1.0, &mut vp.mask_debug[3]);
    dbg_slider("Rot", -180.0, 180.0, &mut vp.mask_debug[4]);
    let mut msk_flip = vp.mask_debug[5] % 2.0 >= 0.5;
    styled_toggle(ui, "Flip", &mut msk_flip);
    ui.same_line();
    let mut msk_inv = vp.mask_debug[5] >= 2.0;
    styled_toggle(ui, "Inv", &mut msk_inv);
    vp.mask_debug[5] = (if msk_flip { 1.0 } else { 0.0 }) + (if msk_inv { 2.0 } else { 0.0 });
    // ---- TIDX: per-channel scale/offset, each with exact numeric input ----
    ui.separator();
    let tidx_slider = |label: &str, min: f32, max: f32, value: &mut f32| {
        ui.text(label);
        ui.same_line();
        ui.set_next_item_width(52.0);
        ui.slider(format!("##tidx_{label}"), min, max, value);
        ui.same_line();
        ui.set_next_item_width(52.0);
        ui.input_float(format!("##tidx_in_{label}"), value);
        ui.same_line();
    };
    for (channel, scale, offset) in [("R", 0usize, 3usize), ("G", 1, 4), ("B", 2, 5)] {
        ui.text_colored(theme::accent::GOLD, channel);
        ui.same_line();
        tidx_slider(&format!("{channel}Sc"), 0.0, 4.0, &mut vp.tile_debug[scale]);
        tidx_slider(
            &format!("{channel}Of"),
            -1.0,
            1.0,
            &mut vp.tile_debug[offset],
        );
    }
}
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
    ui.same_line();
    // Turning culling off shows every level part: a quick way to tell a
    // frustum problem from a data one.
    ascii_toggle(ui, "Cull", &mut v.cull_level);
    ui.same_line();
    // Experimental: opaque textured geometry through the ID + material
    // resolve path instead of the forward mesh pipeline.
    ascii_toggle(ui, "VBuf", &mut v.visibility_buffer);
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
pub(crate) fn draw_transform_editor(
    ui: &Ui,
    sel: Option<&ResourceEntry>,
    transform: &mut [[f32; 3]; 3],
    on_update: &dyn Fn(),
) {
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
        for (j, value) in transform[i].iter_mut().enumerate() {
            let id = format!("##tr_{i}_{j}");
            ui.same_line();
            ui.set_next_item_width(56.0);
            ui.input_float(&id, value);
        }
    }
    if ui.button_with_size("Update Plane", [84.0, 22.0]) {
        on_update();
    }
}
