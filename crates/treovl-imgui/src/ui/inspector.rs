//! Inspector: texture preview, 3D Object Entity Editor, generic properties.
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use dear_imgui_rs::Ui;

use super::*;
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_inspector(
    ui: &Ui,
    resources: &[ResourceEntry],
    selected: Option<usize>,
    project: Option<&PathBuf>,
    on_load_mesh: &dyn Fn(),
    _scene: Option<&scene::SceneRenderer>,
    vp: &mut ViewportSettings,
    actions: &Rc<RefCell<Vec<GuiAction>>>,
    tex_preview: &mut TexturePreview,
    entities: &[SceneEntity],
    active_entity: Option<usize>,
    catalog: &i18n::Catalog,
) {
    ui.text_colored(theme::accent::GOLD, catalog.tr("ui.imgui.scene_entities"));
    ui.child_window("##scene_entities")
        .size([0.0, 70.0])
        .border(true)
        .build(ui, || {
            for (i, e) in entities.iter().enumerate() {
                ui.text(format!("[{}] {} ({})", i, e.name, e.kind));
            }
            if entities.is_empty() {
                ui.text("Use Add > Mesh / Light / Camera");
            }
            if let Some(i) = active_entity {
                ui.text(format!("Active: {i}"));
            }
        });
    ui.separator();

    let Some(idx) = selected else {
        ui.text("No resource selected");
        return;
    };
    let Some(r) = resources.get(idx) else {
        return;
    };
    let kind = r.kind_name.to_lowercase();

    ui.text(&r.display_name);
    ui.separator();
    ui.text(format!("Kind: {}", r.kind_name));
    ui.text(format!("Size: {}", r.size));
    if r.is_modified {
        ui.text_colored(theme::accent::GOLD, "[MODIFIED]");
    }
    ui.text_wrapped(format!("Chunk: {}", r.path));
    if kind.contains("mesh") && ui.button("Load into Viewport") {
        on_load_mesh();
    }
    ui.separator();

    // Texture inspector: actions + live preview + resolution/format.
    if kind.contains("texture") || r.display_name.to_lowercase().ends_with(".dds") {
        draw_texture_inspector(ui, r, actions, tex_preview);
        return;
    }

    // 3D Object Entity Editor panels.
    if kind.contains("mesh") {
        draw_object_editor(ui, r, resources, project, vp, actions, catalog);
        return;
    }

    if !r.edit_path.is_empty() {
        let full = project.map(|p| p.join(&r.edit_path)).unwrap_or_default();
        ui.text_wrapped(format!("Edit: {}", full.display()));
        if let Ok(text) = std::fs::read_to_string(&full) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) {
                let mut rows = Vec::new();
                collect_props(&v, "", &mut rows);
                ui.text(format!("Properties: {}", rows.len()));
                ui.separator();
                ui.child_window("Props")
                    .size([0.0, 260.0])
                    .border(true)
                    .build(ui, || {
                        for row in rows.iter().take(300) {
                            ui.text(format!("{}: {}", row.key, row.value));
                        }
                    });
            } else {
                ui.text_wrapped(text.chars().take(500).collect::<String>());
            }
        }
    } else {
        ui.text("No editable asset (binary-only leaf)");
    }
}

pub(crate) fn draw_texture_inspector(
    ui: &Ui,
    r: &ResourceEntry,
    actions: &Rc<RefCell<Vec<GuiAction>>>,
    preview: &mut TexturePreview,
) {
    use treovl_core::engine::assets::texture::parse_texture_chunk;
    use treovl_core::utils::dds_decoder::{TextureFormat, decode_to_rgba};

    fn mip_size(w: u32, h: u32, fmt: TextureFormat) -> usize {
        let blocks = w.max(1).div_ceil(4) as usize * h.max(1).div_ceil(4) as usize;
        match fmt {
            TextureFormat::DXT1 => blocks * 8,
            TextureFormat::DXT3 | TextureFormat::DXT5 => blocks * 16,
            TextureFormat::UncompressedRGB => w as usize * h as usize * 3,
            TextureFormat::UncompressedRGBA => w as usize * h as usize * 4,
        }
    }

    if preview.path != r.path {
        preview.path = r.path.clone();
        preview.pending = None;
        preview.id = None;
        preview.face = 0;
        preview.mip = 0;
        preview.dirty = true;
        if let Ok(bytes) = std::fs::read(&r.path)
            && let Ok(tex) = parse_texture_chunk(&bytes)
        {
            preview.width = tex.width;
            preview.height = tex.height;
            preview.format = format!("{:?}", tex.format);
            preview.mip_count = tex.mip_count.max(1);
            preview.is_cubemap = tex.is_cubemap;
            preview.fmt = Some(tex.format);
            preview.pixels = tex.pixel_data.clone();
        }
    }
    if preview.dirty
        && let Some(fmt) = preview.fmt
    {
        let mips = preview.mip_count as usize;
        preview.face = preview.face.min(if preview.is_cubemap { 5 } else { 0 });
        preview.mip = preview.mip.min(mips - 1);
        let face_size: usize = (0..mips)
            .map(|k| mip_size(preview.width >> k, preview.height >> k, fmt))
            .sum();
        let mut offset = preview.face * face_size;
        for k in 0..preview.mip {
            offset += mip_size(preview.width >> k, preview.height >> k, fmt);
        }
        let mw = preview.width >> preview.mip;
        let mh = preview.height >> preview.mip;
        let size = mip_size(mw, mh, fmt);
        if offset + size <= preview.pixels.len() {
            let rgba = decode_to_rgba(mw, mh, fmt, &preview.pixels[offset..offset + size]);
            preview.pending = Some((rgba, mw, mh));
            preview.id = None;
        }
        preview.dirty = false;
    }

    if accent_button(
        ui,
        "Validate Chunk",
        [
            0xd2 as f32 / 255.0,
            0x8e as f32 / 255.0,
            0x1b as f32 / 255.0,
            1.0,
        ],
    ) {
        actions.borrow_mut().push(GuiAction::ValidateChunk);
    }
    ui.same_line();
    if accent_button(
        ui,
        "Dump Tag Tree",
        [
            0x3e as f32 / 255.0,
            0x6a as f32 / 255.0,
            0x90 as f32 / 255.0,
            1.0,
        ],
    ) {
        actions.borrow_mut().push(GuiAction::DumpTagTree);
    }
    if accent_button(
        ui,
        "Export to Image",
        [
            0x3e as f32 / 255.0,
            0x6a as f32 / 255.0,
            0x90 as f32 / 255.0,
            1.0,
        ],
    ) {
        actions.borrow_mut().push(GuiAction::ExportImage);
    }
    ui.same_line();
    if accent_button(
        ui,
        "Replace from Image",
        [
            0x23 as f32 / 255.0,
            0xa5 as f32 / 255.0,
            0x5a as f32 / 255.0,
            1.0,
        ],
    ) {
        actions.borrow_mut().push(GuiAction::ReplaceImage);
    }
    ui.text(format!(
        "Resolution: {}x{} | Format: {} | Mips: {}",
        preview.width, preview.height, preview.format, preview.mip_count
    ));
    let faces: Vec<String> = if preview.is_cubemap {
        ["+X", "-X", "+Y", "-Y", "+Z", "-Z"]
            .iter()
            .map(|s| s.to_string())
            .collect()
    } else {
        vec!["2D".to_string()]
    };
    let before = (preview.face, preview.mip);
    ui.combo("Face", &mut preview.face, &faces, |s| {
        std::borrow::Cow::Borrowed(s)
    });
    let mips: Vec<String> = (0..preview.mip_count)
        .map(|k| format!("{} ({}x{})", k, preview.width >> k, preview.height >> k))
        .collect();
    ui.combo("Mip", &mut preview.mip, &mips, |s| {
        std::borrow::Cow::Borrowed(s)
    });
    if before != (preview.face, preview.mip) {
        preview.dirty = true;
    }
    if accent_button(
        ui,
        "Reset to Vanilla",
        [
            0xa5 as f32 / 255.0,
            0x32 as f32 / 255.0,
            0x32 as f32 / 255.0,
            1.0,
        ],
    ) {
        actions.borrow_mut().push(GuiAction::ResetVanilla);
    }
    ui.separator();
    if let Some(id) = preview.id {
        let max_w = ui.content_region_avail()[0].max(64.0);
        let scale = (max_w / preview.width.max(1) as f32).min(1.0);
        ui.image(
            id.texture_id(),
            [
                (preview.width as f32 * scale).max(1.0),
                (preview.height as f32 * scale).max(1.0),
            ],
        );
    } else {
        ui.text("Preview unavailable");
    }
}

pub(crate) fn draw_object_editor(
    ui: &Ui,
    r: &ResourceEntry,
    resources: &[ResourceEntry],
    project: Option<&PathBuf>,
    vp: &mut ViewportSettings,
    actions: &Rc<RefCell<Vec<GuiAction>>>,
    catalog: &i18n::Catalog,
) {
    use treovl_core::engine::assets::mesh::extract_mesh_geometry;
    use treovl_core::engine::project::clips::discover_facefx_animations;

    // Object toolbar (mirrors the original Slint toggles).
    let toggles: [(&str, &mut bool); 9] = [
        ("Skin", &mut vp.skinning),
        ("Root", &mut vp.root_motion),
        ("Mesh", &mut vp.show_mesh),
        ("Skel", &mut vp.show_skeleton),
        ("X-Ray", &mut vp.xray),
        ("Names", &mut vp.names),
        ("Wire", &mut vp.wireframe),
        ("VL", &mut vp.vertex_labels),
        ("SurfW", &mut vp.surface_wire),
    ];
    for (i, (label, value)) in toggles.into_iter().enumerate() {
        if i % 5 != 0 {
            ui.same_line();
        }
        let suffix = if *value { ":ON" } else { ":OFF" };
        if ui.small_button(format!("{label}{suffix}")) {
            *value = !*value;
        }
    }
    if ui.small_button(if vp.skin_debug {
        "SkinDbg:ON"
    } else {
        "SkinDbg:OFF"
    }) {
        vp.skin_debug = !vp.skin_debug;
    }
    ui.same_line();
    ui.text("bone");
    ui.same_line();
    ui.input_int("##skindbg_bone", &mut vp.skin_debug_bone);
    ui.same_line();
    if ui.small_button(if vp.smooth_weights {
        "SmoothW:ON"
    } else {
        "SmoothW:OFF"
    }) {
        vp.smooth_weights = !vp.smooth_weights;
    }
    ui.same_line();
    if ui.small_button(if vp.together {
        "Together:ON"
    } else {
        "Together:OFF"
    }) {
        vp.together = !vp.together;
    }
    ui.separator();
    ui.text("FOV");
    ui.same_line();
    ui.slider("##fov", 20.0, 120.0, &mut vp.fov);
    ui.text("Bright");
    ui.same_line();
    ui.slider("##bright", 0.0, 1.5, &mut vp.brightness);
    let sets = ["Ground (Default)", "Underground", "Town", "Sky", "Custom"];
    ui.combo("Lighting set", &mut vp.light_set, &sets, |s| {
        std::borrow::Cow::Borrowed(*s)
    });
    ui.separator();

    // Geometry stats from the real chunk bytes.
    if let Ok(bytes) = std::fs::read(&r.path)
        && let Ok(mesh) = extract_mesh_geometry(&bytes)
    {
        let bounds = treovl_core::engine::project::mesh::mesh_bounds(&mesh.positions);
        ui.text_colored(theme::accent::GOLD, catalog.tr("ui.imgui.geometry_stats"));
        ui.text(format!("Vertices: {}", mesh.positions.len()));
        ui.text(format!("Triangles: {}", mesh.indices.len() / 3));
        ui.text(format!("Submeshes: {}", mesh.aux_blocks.len().max(1)));
        ui.text(format!("Skinned: {}", mesh.is_skinned));
        if let Some((min, max)) = bounds {
            ui.text(format!(
                "Bounds: [{:.2},{:.2},{:.2}] .. [{:.2},{:.2},{:.2}]",
                min.x, min.y, min.z, max.x, max.y, max.z
            ));
        }
        ui.text(format!("Bones: {}", mesh.bones.len()));
        ui.text(format!("Palette: {} names", mesh.palette_names.len()));

        // Bone weight palette (average weight per joint).
        if !mesh.weights.is_empty() {
            let mut sums: std::collections::HashMap<usize, f32> = std::collections::HashMap::new();
            for (i, w) in mesh.weights.iter().enumerate() {
                let Some(js) = mesh.joints.get(i) else {
                    break;
                };
                let components = [w.x, w.y, w.z, w.w];
                for k in 0..4 {
                    let joint = js[k] as usize;
                    *sums.entry(joint).or_default() += components[k];
                }
            }
            let mut bones: Vec<(usize, f32)> = sums.into_iter().collect();
            bones.sort_by(|a, b| b.1.total_cmp(&a.1));
            if !bones.is_empty() {
                ui.text_colored(theme::accent::GOLD, catalog.tr("ui.imgui.all_bones"));
                ui.child_window("##bone_palette")
                    .size([0.0, 120.0])
                    .border(true)
                    .build(ui, || {
                        let max = bones[0].1.max(1e-5);
                        for (joint, weight) in bones.iter().take(40) {
                            let name = mesh
                                .palette_names
                                .get(*joint)
                                .cloned()
                                .unwrap_or_else(|| format!("joint_{joint}"));
                            let cells = ((weight / max) * 16.0).round() as usize;
                            let bar = format!("{}{}", "#".repeat(cells), "-".repeat(16 - cells));
                            ui.text(format!("{name}: [{bar}]"));
                        }
                    });
            }
        }
    }

    // Body animations: prefer clips whose name matches this mesh's stem,
    // otherwise show all project clips so the panel is never empty.
    let stem = r
        .display_name
        .split('.')
        .next()
        .unwrap_or(&r.display_name)
        .to_lowercase();
    let all_anims: Vec<&ResourceEntry> = resources
        .iter()
        .filter(|e| {
            let k = e.kind_name.to_lowercase();
            k.contains("animation") || k.contains("clip")
        })
        .collect();
    let matched: Vec<&ResourceEntry> = all_anims
        .iter()
        .copied()
        .filter(|e| e.display_name.to_lowercase().contains(&stem))
        .collect();
    let anims = if matched.is_empty() {
        all_anims
    } else {
        matched
    };
    ui.text_colored(
        theme::accent::GOLD,
        format!("{} ({})", catalog.tr("ui.imgui.body_anims"), anims.len()),
    );
    ui.child_window("##body_anims")
        .size([0.0, 110.0])
        .border(true)
        .build(ui, || {
            for (i, a) in anims.iter().take(40).enumerate() {
                if ui
                    .selectable_config(&format!("{}: {}", i, a.display_name))
                    .selected(vp.body_anim == i)
                    .build()
                {
                    vp.body_anim = i;
                    actions
                        .borrow_mut()
                        .push(GuiAction::LoadAnim(PathBuf::from(&a.path)));
                }
            }
        });

    // FaceFX animations discovered for this mesh.
    let facefx = project
        .map(|p| discover_facefx_animations(&r.display_name, &stem, Some(p)))
        .unwrap_or_default();
    ui.text_colored(
        theme::accent::GOLD,
        format!("{} ({})", catalog.tr("ui.imgui.facefx_anims"), facefx.len()),
    );
    ui.child_window("##facefx_anims")
        .size([0.0, 110.0])
        .border(true)
        .build(ui, || {
            for (i, clip) in facefx.iter().take(40).enumerate() {
                if ui
                    .selectable_config(&format!(
                        "{}: {} ({:.2}s)",
                        i, clip.name, clip.duration_seconds
                    ))
                    .selected(vp.facefx_anim == i)
                    .build()
                {
                    let json = serde_json::to_string(clip).unwrap_or_default();
                    actions.borrow_mut().push(GuiAction::LoadFaceFx {
                        index: i,
                        name: clip.name.clone(),
                        json,
                    });
                }
            }
        });
}
