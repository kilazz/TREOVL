//! Texture preview and mip inspector.
use super::*;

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

    let stamp = file_stamp(Path::new(&r.path));
    if preview.path != r.path || preview.stamp != stamp {
        preview.path = r.path.clone();
        preview.stamp = stamp;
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

