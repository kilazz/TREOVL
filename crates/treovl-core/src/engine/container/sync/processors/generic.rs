//! Export of typed containers that have no dedicated smart processor.

use anyhow::Result;
use serde_json::json;
use std::fs;

use super::super::cache::{AssetSyncEntry, calculate_crc32};
use super::{AssetProcessor, ProjectWorkspace};
use crate::engine::assets::parse_typed_container;
use crate::engine::assets::sniffer::{AssetKind, SniffedAsset};

pub struct TypedContainerProcessor;

impl AssetProcessor for TypedContainerProcessor {
    fn process(
        &self,
        data: &[u8],
        stem: &str,
        sniffed: &SniffedAsset,
        workspace: &ProjectWorkspace,
    ) -> Result<Option<(String, AssetSyncEntry)>> {
        if sniffed.kind != AssetKind::TypedContainer {
            return Ok(None);
        }
        let first_u32 = if data.len() >= 4 {
            u32::from_le_bytes(data[0..4].try_into().unwrap_or_default())
        } else {
            0
        };
        let looks_typed = first_u32 >= 0x0001_0000 && matches!(first_u32 >> 24, 0 | 4 | 0xA1);
        let (type_id, elements) = if looks_typed {
            parse_typed_container(data)?
        } else {
            let (_, elements) = crate::engine::assets::parse_chunk_elements(data)?;
            (0, elements)
        };
        let out_dir = workspace.assets_dir.join("typed_containers");
        fs::create_dir_all(&out_dir)?;

        let mut entries = Vec::new();
        for (id, bytes) in &elements {
            let text = String::from_utf8_lossy(bytes);
            let is_text =
                !bytes.is_empty() && bytes.iter().all(|b| *b == 0 || (0x20..0x7f).contains(b));
            entries.push(json!({
                "id": id,
                "size": bytes.len(),
                "text": if is_text {
                    Some(text.trim_matches('\0').to_string())
                } else {
                    None
                },
                "hex_prefix": hex::encode(&bytes[..bytes.len().min(32)]),
                "decoded": crate::engine::assets::raw_decode::decode_raw_bytes(bytes),
            }));
        }

        let schema = crate::engine::container::schema::parse_with_schema(type_id, data)
            .or_else(|| crate::engine::container::schema::parse_chunk_elements_as_values(data));
        let doc = json!({
            "format_version": 2,
            "type_id": type_id,
            "type_id_hex": format!("0x{:08X}", type_id),
            "element_count": elements.len(),
            "elements": entries,
            "schema": schema,
        });
        let json_str = serde_json::to_string_pretty(&doc)?;
        let out_name = format!("{}.json", stem);
        let rel = format!("edit/typed_containers/{}", out_name);
        fs::write(out_dir.join(&out_name), json_str.as_bytes())?;

        Ok(Some((
            rel,
            AssetSyncEntry {
                chunk_rel_path: format!("data/{}.bin", stem),
                leaf_path: String::new(),
                asset_kind: AssetKind::TypedContainer,
                source_crc32: calculate_crc32(data),
                is_modified: false,
            },
        )))
    }
}
