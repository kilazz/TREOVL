//! Inspectors for the formats that are edited as JSON (or as plain text).

use super::{InspectorContext, show_json, show_plain};
use treovl_core::engine::assets::codec::AssetCodec;
use treovl_core::engine::assets::sniffer::AssetKind;

/// Inspects a format whose payload is a JSON document.
pub(super) fn inspect_data(ctx: &InspectorContext, kind: AssetKind) {
    match kind {
        AssetKind::Lua => {
            let disasm = treovl_core::engine::assets::lua::disassemble_lua_bytecode(ctx.bytes)
                .unwrap_or_default();
            show_json(ctx, kind, disasm);
        }
        AssetKind::M8ldMap => {
            let (_seed, xml_str) =
                treovl_core::engine::assets::m8ld::decompile_8ld_to_xml(ctx.bytes).unwrap_or_else(|_| {
                    (
                        0x91,
                        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<Language id=\"English\">\n</Language>"
                            .into(),
                    )
                });
            show_json(ctx, kind, xml_str);
        }
        AssetKind::UiSprite => {
            let json =
                treovl_core::engine::assets::ui_sprite::export_ui_sprite_collection(ctx.bytes)
                    .unwrap_or_else(|e| format!("Error parsing Sprite Collection: {}", e));
            show_json(ctx, kind, json);
        }
        AssetKind::Dta => {
            let stem = ctx.path.file_stem().unwrap_or_default().to_string_lossy();
            let json = treovl_core::engine::assets::dta::export_dta_to_json(ctx.bytes, &stem)
                .unwrap_or_else(|e| format!("Error decoding Lighting Set: {}", e));
            let json = treovl_core::engine::assets::codec::enrich_with_schema(&json, ctx.bytes);
            show_json(ctx, kind, json);
        }
        AssetKind::VoicePackage => {
            let json = treovl_core::engine::assets::vpk::export_vpk_to_json(ctx.bytes)
                .unwrap_or_else(|e| format!("Error decoding Voice Package: {}", e));
            let json = treovl_core::engine::assets::codec::enrich_with_schema(&json, ctx.bytes);
            show_json(ctx, kind, json);
        }
        AssetKind::TypedContainer => {
            let json = String::from_utf8_lossy(ctx.bytes).into_owned();
            show_json(ctx, kind, json);
        }
        AssetKind::FaceFx => {
            let stem = ctx.path.file_stem().unwrap_or_default().to_string_lossy();
            let json = treovl_core::engine::assets::facefx::export_facefx_to_json(ctx.bytes, &stem)
                .unwrap_or_else(|e| format!("Error decoding FaceFX rig: {}", e));
            let json = treovl_core::engine::assets::codec::enrich_with_schema(&json, ctx.bytes);

            // The archive carries the version, the name of the tool that wrote it and
            // the name of the project.
            if let Ok(header) =
                treovl_core::engine::assets::media::facefx_archive::parse_facefx_header(ctx.bytes)
            {
                ctx.logger.log(&format!(
                    "[*] FaceFX archive: version {}, '{}', project '{}'",
                    header.version, header.app, header.project
                ));
            }

            // The rig list starts with the actor, then the bones of the face rig and
            // finally the phonemes of the lip sync.
            let names = treovl_core::engine::assets::media::facefx_archive::parse_facefx_rig_names(
                ctx.bytes,
            );
            if !names.is_empty() {
                ctx.logger.log(&format!(
                    "[*] FaceFX rig '{}': {} entries",
                    names.first().map(String::as_str).unwrap_or("?"),
                    names.len().saturating_sub(1)
                ));
            }

            // An animation set holds the clips of the lip sync and the curves they
            // drive.
            if let Ok(set) =
                treovl_core::engine::assets::media::facefx_archive::parse_facefx_animation_set_names(
                    ctx.bytes,
                )
            {
                ctx.logger.log(&format!(
                    "[*] FaceFX animation set '{}' of '{}': {} clips, {} curves",
                    set.group_name,
                    set.actor_name,
                    set.clip_names.len(),
                    set.curve_names.len()
                ));
            }

            show_json(ctx, kind, json);
        }
        _ => {
            let stem = ctx.path.file_stem().unwrap_or_default().to_string_lossy();
            if let Some(json) = kind.export_json(ctx.bytes, &stem).ok().flatten() {
                show_json(ctx, kind, json);
            } else {
                show_plain(ctx, AssetKind::Generic);
            }
        }
    }
}
