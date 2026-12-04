//! Writing a pack back from its top level items.
//!
//! A pack is a 176 byte `PrpHeader`, one chunk container of items and a 16 byte
//! footer (`DEADBEEF FEEDDEAF`, a CRC over everything before it and a second
//! hash). Reading keeps the three parts apart, so an edited item can be written
//! back by joining them again: the header carries the payload size and the CRC
//! covers header plus payload, so both are recomputed and the second hash is
//! copied from the baseline.

use anyhow::{Result, bail};
use treovl_base::build_chunk_from_elements;

use crate::engine::container::footer::{
    FOOTER_SIZE, MAGIC_FOOTER_1, MAGIC_FOOTER_2, calculate_triumph_crc32, check_footer,
};
use crate::engine::container::header::{HEADER_SIZE, PrpHeader};

pub use crate::engine::assets::logic::text_tables::pack_items;

/// Rebuild a pack from its top level items, keeping its header and footer.
pub fn rebuild_pack(baseline: &[u8], items: &[(u32, Vec<u8>)]) -> Result<Vec<u8>> {
    if baseline.len() < HEADER_SIZE + FOOTER_SIZE {
        bail!("a pack is shorter than its header and footer");
    }
    let header = PrpHeader::read(baseline)?;
    let footer = check_footer(baseline);
    let endian = footer
        .as_ref()
        .map_or(header.endian, |footer| footer.endian);
    let payload = build_chunk_from_elements(false, items);
    let mut out = header.write(payload.len() as u32)?;
    out.extend_from_slice(&payload);
    let crc = calculate_triumph_crc32(&out);
    let hash2 = footer.map_or(u32::MAX, |footer| footer.hash2);
    let _ = endian.write_u32(&mut out, MAGIC_FOOTER_1);
    let _ = endian.write_u32(&mut out, MAGIC_FOOTER_2);
    let _ = endian.write_u32(&mut out, crc);
    let _ = endian.write_u32(&mut out, hash2);
    Ok(out)
}

/// Replace one top level item and rebuild the pack around it.
pub fn replace_pack_item(baseline: &[u8], item: u32, payload: &[u8]) -> Result<Vec<u8>> {
    let mut items = pack_items(baseline)?;
    let Some(entry) = items.iter_mut().find(|(id, _)| *id == item) else {
        bail!("the pack has no item {item}");
    };
    entry.1 = payload.to_vec();
    rebuild_pack(baseline, &items)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::{Path, PathBuf};

    fn shipped_packs() -> Vec<PathBuf> {
        fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
            let Ok(entries) = std::fs::read_dir(dir) else {
                return;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    walk(&path, out);
                } else if path
                    .extension()
                    .and_then(|ext| ext.to_str())
                    .is_some_and(|ext| {
                        ext.eq_ignore_ascii_case("prp") || ext.eq_ignore_ascii_case("psp")
                    })
                {
                    out.push(path);
                }
            }
        }
        let mut packs = Vec::new();
        walk(
            &treovl_base::data::test_game_root().join("Resources"),
            &mut packs,
        );
        packs
    }

    #[test]
    #[ignore = "requires the shipped game packs"]
    fn shipped_packs_rebuild_byte_exact() {
        let mut checked = 0;
        for path in shipped_packs() {
            let data = std::fs::read(&path).unwrap();
            let items = pack_items(&data).unwrap();
            let rebuilt = rebuild_pack(&data, &items).unwrap();
            assert_eq!(rebuilt, data, "pack no-op {}", path.display());
            let Some((id, payload)) = items.first().cloned() else {
                continue;
            };
            let replaced = replace_pack_item(&data, id, &payload).unwrap();
            assert_eq!(replaced, data, "item {id} no-op {}", path.display());
            checked += 1;
        }
        println!("packs rebuilt byte-exact: {checked}");
        assert!(checked > 0);
    }
}
