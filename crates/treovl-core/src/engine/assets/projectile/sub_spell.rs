use anyhow::Result;

use super::types::*;
use crate::engine::assets::{
    build_chunk_from_elements_with_endian, build_typed_container_with_endian,
};
use crate::engine::assets::{parse_chunk_elements, parse_typed_container};
use crate::engine::format::Endian;
pub(super) fn parse_sub_spell_link(chunk: &[u8]) -> Option<SubSpellLinkJson> {
    if chunk.is_empty() || chunk == [1, 1, 0, 0] || chunk == [0] {
        return None;
    }

    if let Ok((_, elements)) = parse_chunk_elements(chunk) {
        for (id, data) in elements {
            if id == 0
                && let Ok((type_id, fields)) = parse_typed_container(&data)
            {
                let mut spell_id = None;
                for (fid, fdata) in fields {
                    if fid == 20 && fdata.len() >= 4 {
                        spell_id = Some(u32::from_le_bytes(
                            fdata[0..4].try_into().unwrap_or_default(),
                        ));
                    }
                }
                return Some(SubSpellLinkJson {
                    type_id_hex: format!("{:08X}", type_id),
                    spell_id,
                    payload_hex: None,
                });
            }
        }
    }

    if chunk.len() >= 4 && !chunk.starts_with(b"\x01\x01\x00") {
        let type_id = u32::from_le_bytes(chunk[0..4].try_into().unwrap_or_default());
        return Some(SubSpellLinkJson {
            type_id_hex: format!("{:08X}", type_id),
            spell_id: None,
            payload_hex: Some(hex::encode_upper(chunk)),
        });
    }

    Some(SubSpellLinkJson {
        type_id_hex: "0046B013".into(),
        spell_id: None,
        payload_hex: Some(hex::encode_upper(chunk)),
    })
}

pub(super) fn rebuild_sub_spell_link(link: &SubSpellLinkJson, endian: Endian) -> Result<Vec<u8>> {
    if let Some(ref h) = link.payload_hex
        && let Ok(b) = hex::decode(h)
    {
        return Ok(b);
    }

    let type_id =
        u32::from_str_radix(link.type_id_hex.trim_start_matches("0x"), 16).unwrap_or(0x0046B013);

    let mut fields = Vec::new();
    if let Some(id) = link.spell_id {
        fields.push((20, endian.u32_to_bytes(id).to_vec()));
    }

    let inner_blob = build_typed_container_with_endian(type_id, &fields, endian);
    let root_sub = vec![(0, inner_blob)];

    Ok(build_chunk_from_elements_with_endian(
        true, &root_sub, endian,
    ))
}
