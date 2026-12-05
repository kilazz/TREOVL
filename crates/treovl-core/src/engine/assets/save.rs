//! Overlord I save slots (`slotN.osg.tzf`).
//!
//! The file is a little-endian inflated length followed by a zlib stream. The
//! stream starts with big-endian version 1 and `OSG\0`, then a record whose
//! fields are the game state. Field 20 -> field 20 holds the meta table the
//! scripts read with `GetMetaInt`/`SetMetaInt`. Format notes from TowerHeart
//! (MIT), with the endianness of names/values corrected against shipped slots.

use anyhow::{Result, bail};
use flate2::read::ZlibDecoder;
use std::io::Read;

use crate::engine::assets::{parse_chunk_elements, parse_typed_container};
use crate::engine::format::read_length_prefixed_string;

/// One meta value, in the order the save slot stores it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveMetaValue {
    pub name: String,
    pub value: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForgeUpgrade {
    pub name: String,
    pub level: i32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SaveSlot {
    pub meta: Vec<SaveMetaValue>,
    /// Forge upgrades from field 57 of the record: records (87,0,46,0)
    /// holding a name (field 10) and a level (field 11).
    pub forge_upgrades: Vec<ForgeUpgrade>,
}

impl SaveSlot {
    pub fn meta_ints(&self) -> std::collections::BTreeMap<String, i32> {
        self.meta
            .iter()
            .map(|entry| (entry.name.clone(), entry.value))
            .collect()
    }
}

/// Meta ints a stage is laid with: the optional slot's meta table, then the
/// `name=value` pairs over it (TowerHeart `save::metaIntsOf`). An empty slot
/// path means no file is read; pairs always override slot values.
pub fn meta_ints_of(
    slot: Option<&std::path::Path>,
    pairs: &str,
) -> Result<crate::engine::assets::world::map::stage::MetaInts> {
    use crate::engine::assets::world::map::stage::parse_meta_ints;
    let mut out = match slot {
        Some(path) => read_slot_file(path)?.meta_ints(),
        None => Default::default(),
    };
    let given = parse_meta_ints(pairs).map_err(anyhow::Error::msg)?;
    out.extend(given);
    Ok(out)
}

const MAX_SLOT_BYTES: u32 = 1 << 20;

/// Values inside slot lists are little-endian; only the leading version word
/// is stored big-endian (verified against shipped slots).
fn u32_at(data: &[u8], at: usize) -> Result<u32> {
    let bytes: [u8; 4] = data
        .get(at..at + 4)
        .and_then(|slice| slice.try_into().ok())
        .ok_or_else(|| anyhow::anyhow!("truncated value in save slot"))?;
    Ok(u32::from_le_bytes(bytes))
}

fn field(fields: &[(u32, Vec<u8>)], id: u32) -> Result<&[u8]> {
    fields
        .iter()
        .find(|(found, _)| *found == id)
        .map(|(_, data)| data.as_slice())
        .ok_or_else(|| anyhow::anyhow!("save slot is missing field {id}"))
}

fn read_names(data: &[u8]) -> Result<Vec<String>> {
    let count = u32_at(data, 0)? as usize;
    let mut at = 4usize;
    let mut names = Vec::with_capacity(count.min(4096));
    for i in 0..count {
        let length = u32_at(data, at)? as usize;
        at += 4;
        let bytes = data
            .get(at..at + length)
            .ok_or_else(|| anyhow::anyhow!("meta name {i} runs past its field"))?;
        names.push(String::from_utf8_lossy(bytes).into_owned());
        at += length;
    }
    Ok(names)
}

fn read_values(data: &[u8]) -> Result<Vec<i32>> {
    let values = parse_chunk_elements(data)?.1;
    let count = u32_at(field(&values, 22)?, 0)? as usize;
    let array = field(&values, 23)?;
    if array.len() / 4 < count {
        bail!("save slot keeps fewer meta values than it counts");
    }
    (0..count)
        .map(|i| Ok(u32_at(array, i * 4)? as i32))
        .collect()
}

/// Parse the raw bytes of a `slotN.osg.tzf` file.
pub fn parse_save_slot(bytes: &[u8]) -> Result<SaveSlot> {
    if bytes.len() < 4 {
        bail!("a save slot starts with the length of its inflated bytes");
    }
    let expected = u32::from_le_bytes(bytes[..4].try_into()?) as usize;
    if expected as u32 > MAX_SLOT_BYTES {
        bail!("the slot states {expected} bytes, more than a slot holds");
    }
    let mut inflated = Vec::with_capacity(expected);
    ZlibDecoder::new(&bytes[4..])
        .take(expected as u64 + 1)
        .read_to_end(&mut inflated)?;
    if inflated.len() != expected {
        bail!(
            "the slot inflates to {} bytes, expected {expected}",
            inflated.len()
        );
    }
    parse_save_table(&inflated)
}

/// Parse the inflated `OSG` record of a slot.
pub fn parse_save_table(inflated: &[u8]) -> Result<SaveSlot> {
    let version = u32::from_be_bytes(
        inflated
            .get(..4)
            .and_then(|slice| slice.try_into().ok())
            .ok_or_else(|| anyhow::anyhow!("truncated save slot header"))?,
    );
    if inflated.len() < 12 || version != 1 || &inflated[4..8] != b"OSG\0" {
        bail!("the slot does not start with version 1 and OSG");
    }
    let (_, record) = parse_typed_container(&inflated[8..])?;
    let game = parse_chunk_elements(field(&record, 20)?)?.1;
    let table = parse_chunk_elements(field(&game, 20)?)?.1;
    let names = read_names(field(&table, 20)?)?;
    let values = read_values(field(&table, 22)?)?;
    if names.len() != values.len() {
        bail!(
            "the slot keeps {} meta names and {} values",
            names.len(),
            values.len()
        );
    }
    // Field 57 of the record: forge upgrades (records (87,0,46,0) {10 name, 11 level}).
    let forge_upgrades = field(&record, 57)
        .ok()
        .and_then(|raw| parse_chunk_elements(raw).ok())
        .map(|(_, entries)| {
            entries
                .into_iter()
                .filter_map(|(_, data)| {
                    let (_, fields) = parse_typed_container(&data).ok()?;
                    let name = field(&fields, 10)
                        .ok()
                        .and_then(read_length_prefixed_string)?;
                    let level = field(&fields, 11)
                        .ok()
                        .and_then(|b| b.get(..4))
                        .and_then(|b| b.try_into().ok())
                        .map(i32::from_le_bytes)
                        .unwrap_or(0);
                    Some(ForgeUpgrade { name, level })
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(SaveSlot {
        meta: names
            .into_iter()
            .zip(values)
            .map(|(name, value)| SaveMetaValue { name, value })
            .collect(),
        forge_upgrades,
    })
}

/// Read a slot file from disk. The file is never written.
pub fn read_slot_file(path: &std::path::Path) -> Result<SaveSlot> {
    let bytes = std::fs::read(path)?;
    parse_save_slot(&bytes).map_err(|error| anyhow::anyhow!("{}: {error}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meta_ints_of_applies_pairs_without_a_slot() {
        let ints = meta_ints_of(None, "A=1,B=-2").unwrap();
        assert_eq!(ints.get("A"), Some(&1));
        assert_eq!(ints.get("B"), Some(&-2));
        assert!(meta_ints_of(None, "A=not-a-number").is_err());
    }

    #[test]
    fn rejects_a_slot_with_a_bad_length() {
        let mut bytes = vec![0xFF, 0xFF, 0xFF, 0x7F];
        bytes.extend_from_slice(&[0u8; 16]);
        assert!(parse_save_slot(&bytes).is_err());
    }

    #[test]
    #[ignore = "set TREOVL_TEST_SAVE to a slotN.osg.tzf file"]
    fn shipped_slot_is_parsed() {
        let path = std::env::var_os("TREOVL_TEST_SAVE").expect("TREOVL_TEST_SAVE is not set");
        let slot = read_slot_file(std::path::Path::new(&path)).unwrap();
        assert!(!slot.meta.is_empty());
    }
}
