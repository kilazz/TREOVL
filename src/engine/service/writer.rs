use anyhow::Result;
use std::fs;
use std::path::Path;

use crate::engine::assets::codec::reencode_asset_to_chunk;
use crate::engine::assets::sniffer::AssetKind;
use crate::engine::format::Endian;
fn save_asset_payload(kind: AssetKind, chunk_path: &Path, payload: &[u8]) -> Result<()> {
    let baseline = if chunk_path.exists() {
        fs::read(chunk_path)?
    } else {
        Vec::new()
    };
    let updated = reencode_asset_to_chunk(
        kind,
        &baseline,
        payload,
        Endian::Little,
        chunk_path.parent(),
        None,
    )?;
    fs::write(chunk_path, updated)?;
    Ok(())
}

pub fn save_material(chunk_path: &Path, json_data: &str) -> Result<()> {
    save_asset_payload(AssetKind::Material, chunk_path, json_data.as_bytes())
}

pub fn save_ui(chunk_path: &Path, json_data: &str) -> Result<()> {
    save_asset_payload(AssetKind::UI, chunk_path, json_data.as_bytes())
}

pub fn save_object(chunk_path: &Path, json_data: &str) -> Result<()> {
    save_asset_payload(AssetKind::Object, chunk_path, json_data.as_bytes())
}

pub fn save_character(chunk_path: &Path, json_data: &str) -> Result<()> {
    save_asset_payload(AssetKind::Character, chunk_path, json_data.as_bytes())
}

pub fn save_attachment(chunk_path: &Path, json_data: &str) -> Result<()> {
    save_asset_payload(AssetKind::Attachment, chunk_path, json_data.as_bytes())
}

pub fn save_terrain_palette(chunk_path: &Path, json_data: &str) -> Result<()> {
    save_asset_payload(AssetKind::TerrainPalette, chunk_path, json_data.as_bytes())
}

pub fn save_collision(chunk_path: &Path, json_data: &str) -> Result<()> {
    save_asset_payload(AssetKind::Collision, chunk_path, json_data.as_bytes())
}

pub fn save_font(chunk_path: &Path, json_data: &str) -> Result<()> {
    save_asset_payload(AssetKind::Font, chunk_path, json_data.as_bytes())
}

pub fn save_environment(chunk_path: &Path, json_data: &str) -> Result<()> {
    save_asset_payload(AssetKind::Environment, chunk_path, json_data.as_bytes())
}

pub fn save_m8ld(chunk_path: &Path, xml_or_json_data: &str) -> Result<()> {
    save_asset_payload(AssetKind::M8ldMap, chunk_path, xml_or_json_data.as_bytes())
}

pub fn save_ui_sprite(chunk_path: &Path, json_data: &str) -> Result<()> {
    save_asset_payload(AssetKind::UiSprite, chunk_path, json_data.as_bytes())
}

pub fn save_dta(chunk_path: &Path, json_data: &str) -> Result<()> {
    save_asset_payload(AssetKind::Dta, chunk_path, json_data.as_bytes())
}

pub fn save_vpk(chunk_path: &Path, json_data: &str) -> Result<()> {
    save_asset_payload(AssetKind::VoicePackage, chunk_path, json_data.as_bytes())
}
