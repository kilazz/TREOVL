//! Inspectors for the formats that are edited as JSON (or as plain text).

use super::{InspectorContext, show_json, show_plain};
use crate::engine::assets::sniffer::AssetKind;

/// Inspects a format whose payload is a JSON document.
pub(super) fn inspect_data(ctx: &InspectorContext, kind: AssetKind) {
    match kind {
        AssetKind::Material => {
            let json = crate::engine::assets::material::export_material_to_json(ctx.bytes)
                .unwrap_or_default();
            show_json(ctx, kind, json);
        }
        AssetKind::Lua => {
            let disasm =
                crate::engine::assets::lua::disassemble_lua_bytecode(ctx.bytes).unwrap_or_default();
            show_json(ctx, kind, disasm);
        }
        AssetKind::UI => {
            let json = crate::engine::assets::ui::export_ui_to_json(ctx.bytes).unwrap_or_default();
            show_json(ctx, kind, json);
        }
        AssetKind::TerrainPalette => {
            let json =
                crate::engine::assets::terrain_palette::export_terrain_palette_to_json(ctx.bytes)
                    .unwrap_or_default();
            show_json(ctx, kind, json);
        }
        AssetKind::Collision => {
            let json = crate::engine::assets::collision::export_collision_to_json(ctx.bytes, "")
                .unwrap_or_default();
            show_json(ctx, kind, json);
        }
        AssetKind::Environment => {
            let json = crate::engine::assets::environment::export_environment_to_json(ctx.bytes)
                .unwrap_or_default();
            show_json(ctx, kind, json);
        }
        AssetKind::M8ldMap => {
            let (_seed, xml_str) =
                crate::engine::assets::m8ld::decompile_8ld_to_xml(ctx.bytes).unwrap_or_else(|_| {
                    (
                        0x91,
                        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<Language id=\"English\">\n</Language>"
                            .into(),
                    )
                });
            show_json(ctx, kind, xml_str);
        }
        AssetKind::UiSprite => {
            let json = crate::engine::assets::ui_sprite::export_ui_sprite_collection(ctx.bytes)
                .unwrap_or_else(|e| format!("Error parsing Sprite Collection: {}", e));
            show_json(ctx, kind, json);
        }
        AssetKind::Dta => {
            let stem = ctx.path.file_stem().unwrap_or_default().to_string_lossy();
            let json = crate::engine::assets::dta::export_dta_to_json(ctx.bytes, &stem)
                .unwrap_or_else(|e| format!("Error decoding Lighting Set: {}", e));
            show_json(ctx, kind, json);
        }
        AssetKind::VoicePackage => {
            let json = crate::engine::assets::vpk::export_vpk_to_json(ctx.bytes)
                .unwrap_or_else(|e| format!("Error decoding Voice Package: {}", e));
            show_json(ctx, kind, json);
        }
        AssetKind::FaceFx => {
            let stem = ctx.path.file_stem().unwrap_or_default().to_string_lossy();
            let json = crate::engine::assets::facefx::export_facefx_to_json(ctx.bytes, &stem)
                .unwrap_or_else(|e| format!("Error decoding FaceFX rig: {}", e));

            // The rig list starts with the actor, then the bones of the face rig and
            // finally the phonemes of the lip sync.
            let names = crate::engine::assets::facefx::parse_face_rig_names(ctx.bytes);
            if !names.is_empty() {
                let bones = names.len().saturating_sub(1);
                ctx.logger.log(&format!(
                    "[*] FaceFX rig '{}': {} bones, {} phonemes",
                    names.first().map(String::as_str).unwrap_or("?"),
                    bones,
                    names.len().saturating_sub(bones + 1)
                ));
            }
            show_json(ctx, kind, json);
        }
        _ => show_plain(ctx, AssetKind::Generic),
    }
}
