use anyhow::Result;
use std::fs;

use super::super::cache::{AssetSyncEntry, build_asset_filename, calculate_crc32};
use super::{AssetProcessor, ProjectWorkspace};
use crate::engine::assets::animation::{
    export_animation_to_glb, export_animation_to_json, export_skeleton_to_glb,
    parse_object_bone_container,
};
use crate::engine::assets::sniffer::{AssetKind, SniffedAsset};
use crate::engine::format::magic;

pub struct TextureProcessor;
impl AssetProcessor for TextureProcessor {
    fn process(
        &self,
        data: &[u8],
        stem: &str,
        sniffed: &SniffedAsset,
        workspace: &ProjectWorkspace,
    ) -> Result<Option<(String, AssetSyncEntry)>> {
        if sniffed.kind != AssetKind::Texture {
            return Ok(None);
        }

        let tex_dir = workspace.assets_dir.join("textures");
        fs::create_dir_all(&tex_dir)?;

        let dds_or_tga = crate::engine::assets::texture::export_to_dds(data)?;
        let ext = if data.starts_with(magic::TEX_INTERFACE) {
            "tga"
        } else {
            "dds"
        };
        let out_name = build_asset_filename(&sniffed.display_name, stem, ext);

        fs::write(tex_dir.join(&out_name), &dds_or_tga)?;
        Ok(Some((
            format!("edit/textures/{}", out_name),
            AssetSyncEntry {
                chunk_rel_path: format!("data/{}.bin", stem),
                leaf_path: String::new(),
                asset_kind: AssetKind::Texture,
                source_crc32: calculate_crc32(&dds_or_tga),
                is_modified: false,
            },
        )))
    }
}

pub struct AudioProcessor;
impl AssetProcessor for AudioProcessor {
    fn process(
        &self,
        data: &[u8],
        stem: &str,
        sniffed: &SniffedAsset,
        workspace: &ProjectWorkspace,
    ) -> Result<Option<(String, AssetSyncEntry)>> {
        if sniffed.kind != AssetKind::Audio {
            return Ok(None);
        }

        let aud_dir = workspace.assets_dir.join("audio");
        fs::create_dir_all(&aud_dir)?;

        let wav_bytes = crate::engine::assets::audio::export_wav(data)?;
        let out_name = build_asset_filename(&sniffed.display_name, stem, "wav");

        fs::write(aud_dir.join(&out_name), &wav_bytes)?;
        Ok(Some((
            format!("edit/audio/{}", out_name),
            AssetSyncEntry {
                chunk_rel_path: format!("data/{}.bin", stem),
                leaf_path: String::new(),
                asset_kind: AssetKind::Audio,
                source_crc32: calculate_crc32(&wav_bytes),
                is_modified: false,
            },
        )))
    }
}

pub struct MaterialProcessor;
impl AssetProcessor for MaterialProcessor {
    fn process(
        &self,
        data: &[u8],
        stem: &str,
        sniffed: &SniffedAsset,
        workspace: &ProjectWorkspace,
    ) -> Result<Option<(String, AssetSyncEntry)>> {
        if sniffed.kind != AssetKind::Material {
            return Ok(None);
        }

        let mat_dir = workspace.assets_dir.join("materials");
        fs::create_dir_all(&mat_dir)?;

        let json_str =
            crate::engine::assets::codec::export_asset_to_json(AssetKind::Material, data, stem)
                .ok_or_else(|| anyhow::anyhow!("export failed"))?;
        let out_name = build_asset_filename(&sniffed.display_name, stem, "json");

        fs::write(mat_dir.join(&out_name), json_str.as_bytes())?;
        Ok(Some((
            format!("edit/materials/{}", out_name),
            AssetSyncEntry {
                chunk_rel_path: format!("data/{}.bin", stem),
                leaf_path: String::new(),
                asset_kind: AssetKind::Material,
                source_crc32: calculate_crc32(json_str.as_bytes()),
                is_modified: false,
            },
        )))
    }
}

pub struct MeshProcessor;
impl AssetProcessor for MeshProcessor {
    fn process(
        &self,
        data: &[u8],
        stem: &str,
        sniffed: &SniffedAsset,
        workspace: &ProjectWorkspace,
    ) -> Result<Option<(String, AssetSyncEntry)>> {
        if sniffed.kind != AssetKind::Mesh {
            return Ok(None);
        }

        let mesh_dir = workspace.assets_dir.join("meshes");
        fs::create_dir_all(&mesh_dir)?;

        let (glb_bytes, stats) = crate::engine::assets::mesh::export_mesh_to_glb(data)?;
        let out_name = build_asset_filename(&sniffed.display_name, stem, "glb");

        fs::write(mesh_dir.join(&out_name), &glb_bytes)?;

        if stats.is_skinned
            && let Ok(bones) = parse_object_bone_container(data)
            && !bones.is_empty()
            && let Ok(rig_glb) = export_skeleton_to_glb(&bones, &sniffed.display_name)
        {
            let rig_name = build_asset_filename(&sniffed.display_name, stem, "rig.glb");
            let _ = fs::write(mesh_dir.join(&rig_name), rig_glb);
        }

        Ok(Some((
            format!("edit/meshes/{}", out_name),
            AssetSyncEntry {
                chunk_rel_path: format!("data/{}.bin", stem),
                leaf_path: String::new(),
                asset_kind: AssetKind::Mesh,
                source_crc32: calculate_crc32(&glb_bytes),
                is_modified: false,
            },
        )))
    }
}

pub struct AnimationProcessor;
impl AssetProcessor for AnimationProcessor {
    fn process(
        &self,
        data: &[u8],
        stem: &str,
        sniffed: &SniffedAsset,
        workspace: &ProjectWorkspace,
    ) -> Result<Option<(String, AssetSyncEntry)>> {
        if sniffed.kind != AssetKind::Animation {
            return Ok(None);
        }

        let anim_dir = workspace.assets_dir.join("animations");
        fs::create_dir_all(&anim_dir)?;

        let glb_bytes = export_animation_to_glb(data)?;
        let glb_name = build_asset_filename(&sniffed.display_name, stem, "glb");
        let _ = fs::write(anim_dir.join(&glb_name), &glb_bytes);

        // The JSON is the editable representation: the sync cache must point
        // at it, otherwise keyframe edits would never reach the importer. The
        // GLB stays as a read-only preview.
        let json_str = export_animation_to_json(data).ok();
        let (rel_path, source) = if let Some(ref js) = json_str {
            let json_name = build_asset_filename(&sniffed.display_name, stem, "json");
            fs::write(anim_dir.join(&json_name), js.as_bytes())?;
            (
                format!("edit/animations/{}", json_name),
                js.as_bytes().to_vec(),
            )
        } else {
            (format!("edit/animations/{}", glb_name), glb_bytes)
        };
        let source_crc32 = calculate_crc32(&source);

        Ok(Some((
            rel_path,
            AssetSyncEntry {
                chunk_rel_path: format!("data/{}.bin", stem),
                leaf_path: String::new(),
                asset_kind: AssetKind::Animation,
                source_crc32,
                is_modified: false,
            },
        )))
    }
}

pub struct FontProcessor;
impl AssetProcessor for FontProcessor {
    fn process(
        &self,
        data: &[u8],
        stem: &str,
        sniffed: &SniffedAsset,
        workspace: &ProjectWorkspace,
    ) -> Result<Option<(String, AssetSyncEntry)>> {
        if sniffed.kind != AssetKind::Font && !data.starts_with(b"\x72\x00\x41\x00") {
            return Ok(None);
        }

        let font_dir = workspace.assets_dir.join("fonts");
        fs::create_dir_all(&font_dir)?;

        let json_str =
            crate::engine::assets::codec::export_asset_to_json(AssetKind::Font, data, stem)
                .ok_or_else(|| anyhow::anyhow!("export failed"))?;
        let out_name = build_asset_filename(&sniffed.display_name, stem, "json");

        fs::write(font_dir.join(&out_name), json_str.as_bytes())?;

        Ok(Some((
            format!("edit/fonts/{}", out_name),
            AssetSyncEntry {
                chunk_rel_path: format!("data/{}.bin", stem),
                leaf_path: String::new(),
                asset_kind: AssetKind::Font,
                source_crc32: calculate_crc32(json_str.as_bytes()),
                is_modified: false,
            },
        )))
    }
}
