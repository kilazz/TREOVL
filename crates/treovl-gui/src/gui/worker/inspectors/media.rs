//! Inspectors for the media formats: textures and audio.

use slint::{Image, Rgba8Pixel, SharedPixelBuffer};

use super::{InspectorContext, show_plain};
use treovl_core::engine::assets::sniffer::AssetKind;
use treovl_core::utils::dds_decoder;

pub(super) fn inspect_texture(ctx: &InspectorContext) {
    let mut tex_buf = None;
    let mut tex_desc = String::from("Invalid or corrupted texture");
    let mut ok = false;

    if let Ok(tex) = treovl_core::engine::assets::texture::parse_texture_chunk(ctx.bytes) {
        let rgba = dds_decoder::decode_to_rgba(tex.width, tex.height, tex.format, &tex.pixel_data);
        let mut buf = SharedPixelBuffer::<Rgba8Pixel>::new(tex.width, tex.height);
        let dest = buf.make_mut_bytes();
        let copy_len = dest.len().min(rgba.len());
        dest[..copy_len].copy_from_slice(&rgba[..copy_len]);
        tex_buf = Some(buf);
        tex_desc = format!(
            "Resolution: {}x{} | Format: {:?}",
            tex.width, tex.height, tex.format
        );
        ok = true;
    }

    let ui_h = ctx.ui_handle.clone();
    let p_str = ctx.path_str.to_string();
    let filtered_index = ctx.filtered_index;
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(ui) = ui_h.upgrade() {
            ui.set_selected_index(filtered_index);
            ui.set_active_file_path(p_str.into());
            ui.set_active_kind_id(AssetKind::Texture.to_ui_kind_id());
            if let Some(buf) = tex_buf {
                ui.set_tex_preview(Image::from_rgba8(buf));
            }
            ui.set_tex_info(tex_desc.into());
            ui.set_has_texture(ok);
            ui.set_has_animations(false);
            ui.set_has_rigs(false);
        }
    });
}

pub(super) fn inspect_audio(ctx: &InspectorContext) {
    show_plain(ctx, AssetKind::Audio);
}
