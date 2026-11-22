use anyhow::Result;
use std::fs;

use super::super::cache::{AssetSyncEntry, build_asset_filename, calculate_crc32};
use super::{AssetProcessor, ProjectWorkspace};
use crate::engine::assets::character::export_character;
use crate::engine::assets::object::export_object;
use crate::engine::assets::sniffer::{AssetKind, SniffedAsset};

pub struct CharacterProcessor;
impl AssetProcessor for CharacterProcessor {
    fn process(
        &self,
        data: &[u8],
        stem: &str,
        sniffed: &SniffedAsset,
        workspace: &ProjectWorkspace,
    ) -> Result<Option<(String, AssetSyncEntry)>> {
        if sniffed.kind != AssetKind::Character {
            return Ok(None);
        }

        let char_dir = workspace.assets_dir.join("characters");
        fs::create_dir_all(&char_dir)?;

        // The character container carries the FaceFX master bone list as
        // sub-element 115. Persist it so dumped FaceFX clips can use the real
        // face-rig rest transforms instead of zeros for bones that are absent
        // from the body rig.
        let face_bones = {
            let sub = crate::engine::assets::parse_typed_container(data)
                .ok()
                .and_then(|(_, elems)| {
                    elems
                        .into_iter()
                        .find(|(id, _)| *id == 115)
                        .map(|(_, bytes)| bytes)
                });
            // The master bone list is usually embedded directly in the
            // character chunk (element 115 is only a size marker there).
            let direct = crate::engine::assets::media::face_rest::parse_face_rig_bones(data);
            if !direct.is_empty() {
                direct
            } else {
                sub.as_deref()
                    .map(crate::engine::assets::media::face_rest::parse_face_rig_bones)
                    .unwrap_or_default()
            }
        };
        if !face_bones.is_empty() {
            let face_dir = workspace.assets_dir.join("facefx");
            let _ = fs::create_dir_all(&face_dir);
            let path = face_dir.join(format!("{stem}.facebones.json"));
            let _ = fs::write(path, serde_json::to_string_pretty(&face_bones)?);
        }

        let mut extracted = export_character(data, stem)?;

        if let Some(ref lua_source) = extracted.embedded_lua_source {
            let scripts_dir = workspace.assets_dir.join("scripts");
            fs::create_dir_all(&scripts_dir)?;
            let file_base = format!("{}_logic", stem);
            let lua_path = scripts_dir.join(format!("{}.lua", file_base));
            let _ = fs::write(&lua_path, lua_source.as_bytes());

            if !extracted.embedded_lua_bytecode.is_empty() {
                let luac_path = scripts_dir.join(format!("{}.luac", file_base));
                let _ = fs::write(luac_path, &extracted.embedded_lua_bytecode);
            }
            extracted.character.lua_script_file = Some(format!("edit/scripts/{}.lua", file_base));
        }

        if !extracted.embedded_facefx.is_empty() {
            let face_dir = workspace.assets_dir.join("facefx");
            fs::create_dir_all(&face_dir)?;
            for (i, fxe_bytes) in extracted.embedded_facefx.iter().enumerate() {
                let fxe_name = if i == 0 {
                    format!("{}_face.fxe", stem)
                } else {
                    format!("{}_face_{}.fxe", stem, i)
                };
                let fxe_path = face_dir.join(&fxe_name);
                let _ = fs::write(fxe_path, fxe_bytes);
                extracted
                    .character
                    .embedded_facefx_files
                    .push(format!("edit/facefx/{}", fxe_name));
                if i == 0 {
                    extracted.character.embedded_facefx_file =
                        Some(format!("edit/facefx/{}", fxe_name));
                }
            }
        }

        let json_str = crate::engine::assets::codec::enrich_with_schema(
            &crate::engine::assets::codec::enrich_type_name(&serde_json::to_string_pretty(
                &extracted.character,
            )?),
            data,
        );
        let out_name = build_asset_filename(&sniffed.display_name, stem, "json");
        fs::write(char_dir.join(&out_name), json_str.as_bytes())?;

        Ok(Some((
            format!("edit/characters/{}", out_name),
            AssetSyncEntry {
                chunk_rel_path: format!("data/{}.bin", stem),
                leaf_path: String::new(),
                asset_kind: AssetKind::Character,
                source_crc32: calculate_crc32(json_str.as_bytes()),
                is_modified: false,
            },
        )))
    }
}

pub struct AttachmentProcessor;
impl AssetProcessor for AttachmentProcessor {
    fn process(
        &self,
        data: &[u8],
        stem: &str,
        sniffed: &SniffedAsset,
        workspace: &ProjectWorkspace,
    ) -> Result<Option<(String, AssetSyncEntry)>> {
        if sniffed.kind != AssetKind::Attachment {
            return Ok(None);
        }

        let attach_dir = workspace.assets_dir.join("attachments");
        fs::create_dir_all(&attach_dir)?;

        let json_str =
            crate::engine::assets::codec::export_asset_to_json(AssetKind::Attachment, data, stem)
                .ok_or_else(|| anyhow::anyhow!("export failed"))?;
        let out_name = build_asset_filename(&sniffed.display_name, stem, "json");
        fs::write(attach_dir.join(&out_name), json_str.as_bytes())?;

        Ok(Some((
            format!("edit/attachments/{}", out_name),
            AssetSyncEntry {
                chunk_rel_path: format!("data/{}.bin", stem),
                leaf_path: String::new(),
                asset_kind: AssetKind::Attachment,
                source_crc32: calculate_crc32(json_str.as_bytes()),
                is_modified: false,
            },
        )))
    }
}

pub struct ProjectileProcessor;
impl AssetProcessor for ProjectileProcessor {
    fn process(
        &self,
        data: &[u8],
        stem: &str,
        sniffed: &SniffedAsset,
        workspace: &ProjectWorkspace,
    ) -> Result<Option<(String, AssetSyncEntry)>> {
        if sniffed.kind != AssetKind::Projectile {
            return Ok(None);
        }

        let proj_dir = workspace.assets_dir.join("projectiles");
        fs::create_dir_all(&proj_dir)?;

        let json_str =
            crate::engine::assets::codec::export_asset_to_json(AssetKind::Projectile, data, stem)
                .ok_or_else(|| anyhow::anyhow!("export failed"))?;
        let out_name = build_asset_filename(&sniffed.display_name, stem, "json");
        fs::write(proj_dir.join(&out_name), json_str.as_bytes())?;

        Ok(Some((
            format!("edit/projectiles/{}", out_name),
            AssetSyncEntry {
                chunk_rel_path: format!("data/{}.bin", stem),
                leaf_path: String::new(),
                asset_kind: AssetKind::Projectile,
                source_crc32: calculate_crc32(json_str.as_bytes()),
                is_modified: false,
            },
        )))
    }
}

pub struct ObjectProcessor;
impl AssetProcessor for ObjectProcessor {
    fn process(
        &self,
        data: &[u8],
        stem: &str,
        sniffed: &SniffedAsset,
        workspace: &ProjectWorkspace,
    ) -> Result<Option<(String, AssetSyncEntry)>> {
        if sniffed.kind != AssetKind::Object {
            return Ok(None);
        }

        let obj_dir = workspace.assets_dir.join("objects");
        fs::create_dir_all(&obj_dir)?;

        let extracted = export_object(data)?;

        if !extracted.bones.is_empty() {
            let rig_name = extracted
                .entity
                .entity_name
                .clone()
                .unwrap_or_else(|| "Unknown_Rig".to_string());
            if let Ok(glb_bytes) = crate::engine::assets::object::export_skeleton_from_json(
                &extracted.bones,
                &rig_name,
            ) {
                let glb_path = obj_dir.join(format!("{}_MASTER_RIG.glb", rig_name));
                let _ = fs::write(glb_path, glb_bytes);
            }
        }

        // Route through the shared helper so the JSON keeps the skeleton that
        // `export_object` stored separately (see `object_json_with_bones`).
        let entity = crate::engine::assets::object::export::object_json_with_bones(extracted);
        let json_str = crate::engine::assets::codec::enrich_with_schema(
            &crate::engine::assets::codec::enrich_type_name(&serde_json::to_string_pretty(
                &entity,
            )?),
            data,
        );
        let out_name = build_asset_filename(&sniffed.display_name, stem, "json");

        fs::write(obj_dir.join(&out_name), json_str.as_bytes())?;
        Ok(Some((
            format!("edit/objects/{}", out_name),
            AssetSyncEntry {
                chunk_rel_path: format!("data/{}.bin", stem),
                leaf_path: String::new(),
                asset_kind: AssetKind::Object,
                source_crc32: calculate_crc32(json_str.as_bytes()),
                is_modified: false,
            },
        )))
    }
}
