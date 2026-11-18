use anyhow::{Context, Result, bail};

use super::parse::extract_all_emitters_recursive;
use super::roles::get_vfx_component_role;
use super::types::*;
use crate::engine::assets::parse_typed_container;
use crate::engine::format::read_length_prefixed_string;

pub fn export_vfx_to_json(chunk_data: &[u8]) -> Result<String> {
    if chunk_data.len() < 5 {
        bail!("Chunk data too short to be a valid VFX Container.");
    }

    let (type_id, elements) =
        parse_typed_container(chunk_data).context("Failed to parse VFX root typed container")?;

    let mut group_path = None;
    let mut vfx_name = None;
    let mut trigger_flags = None;
    let mut enabled = None;
    let mut emitters = Vec::new();
    let mut unmapped_components = Vec::new();

    for (id, chunk) in &elements {
        match *id {
            20 => group_path = read_length_prefixed_string(chunk),
            21 => vfx_name = read_length_prefixed_string(chunk),
            22 => {
                let mask =
                    u32::from_le_bytes(chunk[0..4.min(chunk.len())].try_into().unwrap_or_default());
                trigger_flags = Some(format!("0x{:08X}", mask));
            }
            23 => {
                if !chunk.is_empty() {
                    enabled = Some(chunk[0] != 0);
                }
            }
            1 => {
                emitters = extract_all_emitters_recursive(chunk);
            }
            19 => {}
            _ => {
                unmapped_components.push(VfxComponentBlockJson {
                    id: *id,
                    role: get_vfx_component_role(*id).to_string(),
                    hex: hex::encode_upper(chunk),
                });
            }
        }
    }

    let metadata = VfxEngineMetadataJson {
        type_id: format!("0x{:08X}", type_id),
        unmapped_components,
    };

    let vfx_json = VfxGraphJson {
        _engine_metadata: metadata,
        group_path,
        vfx_name,
        trigger_flags,
        enabled,
        emitters,
    };

    serde_json::to_string_pretty(&vfx_json).map_err(|e| anyhow::anyhow!(e))
}
