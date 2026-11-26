//!Quest archive (`.spf`) parser.
//!
//!`System_Quests.spf` is a flat archive of quest definitions. The file starts
//!with an 18 byte preamble followed by `(id, offset)` index pairs. Every indexed
//!offset is relative to the first record and points at a typed container with
//!type id `0x0046005C`. A few leading records are not indexed, so record
//!boundaries are recovered by scanning for that type id and validating the
//!container table that follows it.
//!
//!Quest containers use a stable set of element ids:
//!
//!| id | meaning |
//!|----|---------|
//!| 1  | quest category / domain value (`u32`) |
//!| 2  | quest name (length prefixed string) |
//!| 43 | localization key for the description |
//!| 44 | localization key for the done text |
//!| 45 | world section / stage (`u32` wrapped in tag 20) |
//!| 48 | Lua script container (elements 21/22/23) |
//!| 52 | localization key for the done event |
//!
//!The script container is the same chunk container format used everywhere else
//!in the engine: element 21 holds source lines, 22 the bytecode length and 23
//!the Lua 5.0 bytecode itself.

use std::collections::BTreeMap;

use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};
use treovl_base::format::{extract_slices_from_table, parse_raw_container_table};
use treovl_base::{build_chunk_from_elements, build_typed_container};

use super::lua::extract_lua_bytecode;

/// Type id of every quest record container.
pub const SPF_TYPE_ID: u32 = 0x0046_005C;
/// Bytes before the `(id, offset)` index.
pub const SPF_INDEX_OFFSET: usize = 0x12;
/// Offset of the u32 index count inside the preamble.
pub const SPF_COUNT_OFFSET: usize = 0x0A;
/// Tag 20 prefix used by the localized-string and numeric fields.
const TAG20: [u8; 3] = [0x01, 0x14, 0x00];

const ELEMENT_CATEGORY: u32 = 1;
const ELEMENT_NAME: u32 = 2;
const ELEMENT_DESCRIPTION: u32 = 43;
const ELEMENT_DONE: u32 = 44;
const ELEMENT_STAGE: u32 = 45;
const ELEMENT_DONE_EVENT: u32 = 52;

/// One Lua script embedded in a quest (usually element 48).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpfScript {
    /// Human readable source lines kept alongside the bytecode by the engine.
    pub source_lines: Vec<String>,
    /// Hex encoded Lua 5.0 bytecode, convenient for JSON inspection.
    pub bytecode_hex: String,
    /// Raw bytecode, skipped by serde so exports stay readable.
    #[serde(skip)]
    pub bytecode: Vec<u8>,
}

/// Bytecode is skipped by serde, so JSON roundtrips compare the hex form.
impl PartialEq for SpfScript {
    fn eq(&self, other: &Self) -> bool {
        self.source_lines == other.source_lines && self.bytecode_hex == other.bytecode_hex
    }
}

/// A single quest record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpfQuest {
    /// Sequential record index, also used as the quest id.
    pub id: u32,
    /// Id from the archive index, when this record is indexed.
    pub index_id: Option<u32>,
    /// Absolute file offset of the record container.
    pub offset: usize,
    /// Quest category / domain value from element 1.
    pub category: u32,
    /// Internal quest name (element 2).
    pub name: String,
    /// Localization key for the description (element 43).
    pub description: String,
    /// Localization key for the done text (element 44).
    pub done: String,
    /// World section / stage from element 45.
    pub stage: u32,
    /// Localization key for the done event (element 52).
    pub done_event: String,
    /// Embedded scripts keyed by their container element id.
    pub scripts: BTreeMap<u32, SpfScript>,
    /// Remaining element payloads kept verbatim so edits can preserve them.
    pub raw_elements: BTreeMap<u32, Vec<u8>>,
    /// Original element order, needed to rebuild a container byte for byte.
    #[serde(default)]
    pub element_order: Vec<u32>,
}

/// Parsed quest archive.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpfArchive {
    pub quests: Vec<SpfQuest>,
    #[serde(skip)]
    preamble: Vec<u8>,
    #[serde(skip)]
    index: Vec<(u32, u32)>,
    /// Record slot addressed by each index entry.
    #[serde(skip)]
    index_slots: Vec<usize>,
    #[serde(skip)]
    records: Vec<Vec<u8>>,
}

fn read_u32(data: &[u8], pos: usize) -> Result<u32> {
    let bytes = data
        .get(pos..pos + 4)
        .ok_or_else(|| anyhow::anyhow!("SPF value at {pos} is truncated"))?;
    Ok(u32::from_le_bytes(
        bytes
            .try_into()
            .map_err(|_| anyhow::anyhow!("SPF value at {pos} is truncated"))?,
    ))
}

fn decode_string(payload: &[u8], pos: usize) -> Result<(String, usize)> {
    let len = read_u32(payload, pos)? as usize;
    if len > 4096 {
        bail!("SPF string length {len} is too large");
    }
    let bytes = payload
        .get(pos + 4..pos + 4 + len)
        .ok_or_else(|| anyhow::anyhow!("SPF string at {pos} is truncated"))?;
    let text = String::from_utf8_lossy(bytes)
        .trim_end_matches('\0')
        .trim()
        .to_string();
    Ok((text, pos + 4 + len))
}

fn decode_tag20_string(payload: &[u8]) -> Result<String> {
    if payload.len() < 3 || payload[..3] != TAG20 {
        return Ok(String::new());
    }
    let (value, consumed) = decode_string(payload, 3)?;
    if consumed != payload.len() {
        bail!("Unexpected trailing bytes in SPF tag 20 string");
    }
    Ok(value)
}

fn decode_tag20_u32(payload: &[u8]) -> Result<u32> {
    if payload.len() != 7 || payload[..3] != TAG20 {
        return Ok(0);
    }
    read_u32(payload, 3)
}

/// Parse a script container (element 21/22/23) when the payload looks like one.
fn decode_script(payload: &[u8]) -> Option<SpfScript> {
    if payload.len() <= 4 {
        return None;
    }
    let (_, elements) = treovl_base::parse_chunk_elements(payload).ok()?;
    let source = elements.iter().find(|(id, _)| *id == 21)?.1.as_slice();
    let count = read_u32(source, 0).ok()? as usize;
    if count > 4096 {
        return None;
    }
    let mut pos = 4;
    let mut source_lines = Vec::with_capacity(count);
    for _ in 0..count {
        let (line, next) = decode_string(source, pos).ok()?;
        source_lines.push(line);
        pos = next;
    }

    let bytecode = elements
        .iter()
        .find(|(id, _)| *id == 23)
        .map(|(_, data)| data.clone())
        .or_else(|| extract_lua_bytecode(payload).ok())
        .unwrap_or_default();

    Some(SpfScript {
        source_lines,
        bytecode_hex: hex::encode(&bytecode),
        bytecode,
    })
}

fn container_elements(data: &[u8], start: usize, end: usize) -> Result<Vec<(u32, &[u8])>> {
    let slice = data
        .get(start..end)
        .ok_or_else(|| anyhow::anyhow!("SPF record bounds are invalid"))?;
    let table = parse_raw_container_table(slice, 4, false)?;
    Ok(extract_slices_from_table(slice, &table)
        .into_iter()
        .map(|(id, _, bytes)| (id, bytes))
        .collect())
}

fn record_starts(data: &[u8], first: usize) -> Result<Vec<usize>> {
    let mut starts = Vec::new();
    let mut pos = first;
    while pos + 4 <= data.len() {
        if read_u32(data, pos)? == SPF_TYPE_ID {
            let valid = container_elements(data, pos, data.len()).is_ok_and(|elements| {
                elements
                    .iter()
                    .find(|(id, _)| *id == ELEMENT_NAME)
                    .and_then(|(_, payload)| decode_string(payload, 0).ok())
                    .is_some()
            });
            if valid {
                starts.push(pos);
            }
        }
        pos += 1;
    }
    if starts.is_empty() {
        bail!("No quest containers found in SPF archive");
    }
    Ok(starts)
}

/// Parse a complete `.spf` archive.
pub fn parse_spf(data: &[u8]) -> Result<SpfArchive> {
    if data.len() < SPF_INDEX_OFFSET + 8 {
        bail!("SPF archive is too short");
    }

    let index_count = read_u32(data, SPF_COUNT_OFFSET)? as usize;
    if index_count == 0 || index_count > 4096 {
        bail!("Invalid SPF index count {index_count}");
    }
    let index_end = SPF_INDEX_OFFSET
        .checked_add(index_count * 8)
        .ok_or_else(|| anyhow::anyhow!("SPF index size overflow"))?;
    if index_end > data.len() {
        bail!("SPF index exceeds file size");
    }

    let mut index = Vec::with_capacity(index_count);
    for chunk in data[SPF_INDEX_OFFSET..index_end].as_chunks::<8>().0 {
        index.push((
            u32::from_le_bytes(chunk[..4].try_into()?),
            u32::from_le_bytes(chunk[4..].try_into()?),
        ));
    }

    let index_by_offset: BTreeMap<usize, u32> = index
        .iter()
        .map(|(id, offset)| (index_end + *offset as usize, *id))
        .collect();

    let starts = record_starts(data, index_end)?;
    let mut quests = Vec::with_capacity(starts.len());
    let mut records = Vec::with_capacity(starts.len());

    for (i, &start) in starts.iter().enumerate() {
        let end = starts.get(i + 1).copied().unwrap_or(data.len());
        let elements = container_elements(data, start, end)?;
        let mut map = BTreeMap::new();
        for (id, bytes) in &elements {
            map.insert(*id, *bytes);
        }

        let category = map
            .get(&ELEMENT_CATEGORY)
            .and_then(|p| read_u32(p, 0).ok())
            .unwrap_or(0);
        let name = map
            .get(&ELEMENT_NAME)
            .and_then(|p| decode_string(p, 0).ok())
            .map(|(s, _)| s)
            .unwrap_or_default();
        let description = map
            .get(&ELEMENT_DESCRIPTION)
            .and_then(|p| decode_tag20_string(p).ok())
            .unwrap_or_default();
        let done = map
            .get(&ELEMENT_DONE)
            .and_then(|p| decode_tag20_string(p).ok())
            .unwrap_or_default();
        let stage = map
            .get(&ELEMENT_STAGE)
            .and_then(|p| decode_tag20_u32(p).ok())
            .unwrap_or(0);
        let done_event = map
            .get(&ELEMENT_DONE_EVENT)
            .and_then(|p| decode_tag20_string(p).ok())
            .unwrap_or_default();

        let mut scripts = BTreeMap::new();
        let mut raw_elements = BTreeMap::new();
        let mut element_order = Vec::with_capacity(elements.len());
        for (id, payload) in &elements {
            element_order.push(*id);
            if let Some(script) = decode_script(payload) {
                scripts.insert(*id, script);
            } else {
                raw_elements.insert(*id, payload.to_vec());
            }
        }

        let index_id = index_by_offset.get(&start).copied();
        quests.push(SpfQuest {
            id: i as u32,
            index_id,
            offset: start,
            category,
            name,
            description,
            done,
            stage,
            done_event,
            scripts,
            raw_elements,
            element_order,
        });
        records.push(data[start..end].to_vec());
    }

    let index_slots = index
            .iter()
            .map(|(_, offset)| {
                starts
                    .iter()
                    .position(|start| *start == index_end + *offset as usize)
                    .unwrap_or(usize::MAX)
            })
            .collect();

    Ok(SpfArchive {
        quests,
        preamble: data[..SPF_INDEX_OFFSET].to_vec(),
        index,
        index_slots,
        records,
    })
}

impl SpfArchive {
    /// Reassemble the archive byte for byte. Editing is done by replacing a
    /// record before calling this method.
    pub fn rebuild(&self) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&self.preamble);
        for (id, offset) in &self.index {
            out.extend_from_slice(&id.to_le_bytes());
            out.extend_from_slice(&offset.to_le_bytes());
        }
        for record in &self.records {
            out.extend_from_slice(record);
        }
        out
    }

    /// Number of indexed entries in the preamble.
    pub fn index_len(&self) -> usize {
        self.index.len()
    }
}

/// Serialize the archive to human readable JSON.
pub fn export_spf_to_json(data: &[u8]) -> Result<String> {
    let archive = parse_spf(data)?;
    serde_json::to_string_pretty(&archive).map_err(|e| anyhow::anyhow!(e))
}

fn encode_string(value: &str) -> Vec<u8> {
    let mut out = (value.len() as u32).to_le_bytes().to_vec();
    out.extend_from_slice(value.as_bytes());
    out
}

fn encode_tag20_string(value: &str) -> Vec<u8> {
    let mut out = TAG20.to_vec();
    out.extend_from_slice(&encode_string(value));
    out
}

fn encode_tag20_u32(value: u32) -> Vec<u8> {
    let mut out = TAG20.to_vec();
    out.extend_from_slice(&value.to_le_bytes());
    out
}

fn encode_script(script: &SpfScript) -> Result<Vec<u8>> {
    let bytecode = if script.bytecode.is_empty() {
        hex::decode(&script.bytecode_hex)?
    } else {
        script.bytecode.clone()
    };
    let mut source = (script.source_lines.len() as u32).to_le_bytes().to_vec();
    for line in &script.source_lines {
        source.extend_from_slice(&encode_string(line));
    }
    Ok(build_chunk_from_elements(
        false,
        &[
            (21, source),
            (22, (bytecode.len() as u32).to_le_bytes().to_vec()),
            (23, bytecode),
        ],
    ))
}

/// Rebuild one quest container from its editable fields. Unknown elements are
/// carried over verbatim and their original order is preserved.
pub fn rebuild_quest_record(quest: &SpfQuest) -> Result<Vec<u8>> {
    let order = if quest.element_order.is_empty() {
        let mut ids: Vec<u32> = quest
            .raw_elements
            .keys()
            .copied()
            .chain(quest.scripts.keys().copied())
            .collect();
        ids.sort_unstable();
        ids
    } else {
        quest.element_order.clone()
    };

    let mut elements = Vec::with_capacity(order.len());
    for id in order {
        let payload = match id {
            ELEMENT_CATEGORY => quest.category.to_le_bytes().to_vec(),
            ELEMENT_NAME => encode_string(&quest.name),
            ELEMENT_DESCRIPTION => encode_tag20_string(&quest.description),
            ELEMENT_DONE => encode_tag20_string(&quest.done),
            ELEMENT_STAGE => encode_tag20_u32(quest.stage),
            ELEMENT_DONE_EVENT => encode_tag20_string(&quest.done_event),
            _ => {
                if let Some(script) = quest.scripts.get(&id) {
                    encode_script(script)?
                } else if let Some(raw) = quest.raw_elements.get(&id) {
                    raw.clone()
                } else {
                    continue;
                }
            }
        };
        elements.push((id, payload));
    }
    Ok(build_typed_container(SPF_TYPE_ID, &elements))
}

/// Write an archive back from edited quests. Unchanged records are copied
/// byte for byte; index offsets are recomputed after any size change.
pub fn rebuild_spf_with_quests(baseline: &[u8], quests: &[SpfQuest]) -> Result<Vec<u8>> {
    let archive = parse_spf(baseline)?;
    if archive.quests.len() != quests.len() {
        bail!(
            "Quest count mismatch: archive has {}, JSON has {}",
            archive.quests.len(),
            quests.len()
        );
    }

    let mut records = Vec::with_capacity(quests.len());
    for (edited, original) in quests.iter().zip(&archive.quests) {
        if edited == original {
            records.push(
                archive
                    .records
                    .get(original.id as usize)
                    .ok_or_else(|| anyhow::anyhow!("Missing original SPF record {}", original.id))?
                    .clone(),
            );
        } else {
            records.push(rebuild_quest_record(edited)?);
        }
    }

    let base_offset = SPF_INDEX_OFFSET + archive.index.len() * 8;
    let mut starts = Vec::with_capacity(records.len());
    let mut cursor = base_offset;
    for record in &records {
        starts.push(cursor);
        cursor = cursor
            .checked_add(record.len())
            .ok_or_else(|| anyhow::anyhow!("SPF record size overflow"))?;
    }

    let mut index = archive.index.clone();
    for (slot, (_, offset)) in index.iter_mut().enumerate() {
        let record = archive
            .index_slots
            .get(slot)
            .copied()
            .ok_or_else(|| anyhow::anyhow!("SPF index slot {slot} has no record"))?;
        if record == usize::MAX {
            continue;
        }
        let start = starts
            .get(record)
            .ok_or_else(|| anyhow::anyhow!("SPF index slot {slot} has no record"))?;
        *offset = u32::try_from(start - base_offset)
            .map_err(|_| anyhow::anyhow!("SPF record offset exceeds u32"))?;
    }

    let mut out = Vec::with_capacity(cursor);
    out.extend_from_slice(&archive.preamble);
    for (id, offset) in index {
        out.extend_from_slice(&id.to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
    }
    for record in records {
        out.extend_from_slice(&record);
    }
    Ok(out)
}

/// Apply quest edits from an exported JSON document to the original archive.
pub fn import_spf_from_json(json: &str, baseline: &[u8]) -> Result<Vec<u8>> {
    #[derive(Deserialize)]
    struct EditedArchive {
        quests: Vec<SpfQuest>,
    }
    let edited: EditedArchive =
        serde_json::from_str(json).map_err(|e| anyhow::anyhow!("Invalid SPF JSON: {e}"))?;
    rebuild_spf_with_quests(baseline, &edited.quests)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn string_payload(value: &str) -> Vec<u8> {
        let mut out = (value.len() as u32).to_le_bytes().to_vec();
        out.extend_from_slice(value.as_bytes());
        out
    }

    fn tag20_string(value: &str) -> Vec<u8> {
        let mut out = TAG20.to_vec();
        out.extend_from_slice(&string_payload(value));
        out
    }

    fn tag20_u32(value: u32) -> Vec<u8> {
        let mut out = TAG20.to_vec();
        out.extend_from_slice(&value.to_le_bytes());
        out
    }

    fn build_script() -> Vec<u8> {
        let source = {
            let mut out = 1u32.to_le_bytes().to_vec();
            out.extend_from_slice(&string_payload("-- test line"));
            out
        };
        let bytecode = vec![0x1B, 0x4C, 0x75, 0x61, 0x50, 0x01];
        build_chunk_from_elements(
            false,
            &[
                (21, source),
                (22, (bytecode.len() as u32).to_le_bytes().to_vec()),
                (23, bytecode),
            ],
        )
    }

    fn build_spf() -> Vec<u8> {
        let quest = build_typed_container(
            SPF_TYPE_ID,
            &[
                (ELEMENT_CATEGORY, 3u32.to_le_bytes().to_vec()),
                (ELEMENT_NAME, string_payload("D3_TEST")),
                (ELEMENT_DESCRIPTION, tag20_string("TEST@DESC")),
                (ELEMENT_DONE, tag20_string("TEST@DONE")),
                (ELEMENT_STAGE, tag20_u32(3)),
                (ELEMENT_DONE_EVENT, tag20_string("TEST@DONE_EV")),
                (48, build_script()),
            ],
        );
        let mut preamble = vec![0u8; SPF_INDEX_OFFSET];
        preamble[SPF_COUNT_OFFSET..SPF_COUNT_OFFSET + 4].copy_from_slice(&1u32.to_le_bytes());
        let mut index = Vec::new();
        index.extend_from_slice(&2u32.to_le_bytes());
        index.extend_from_slice(&0u32.to_le_bytes());
        let mut out = preamble;
        out.extend_from_slice(&index);
        out.extend_from_slice(&quest);
        out
    }

    #[test]
    fn parses_spf_and_rebuilds_byte_exact() {
        let data = build_spf();
        let archive = parse_spf(&data).expect("parse synthetic SPF");
        assert_eq!(archive.quests.len(), 1);
        assert_eq!(archive.index_len(), 1);
        let quest = &archive.quests[0];
        assert_eq!(quest.name, "D3_TEST");
        assert_eq!(quest.category, 3);
        assert_eq!(quest.stage, 3);
        assert_eq!(quest.description, "TEST@DESC");
        assert_eq!(quest.done, "TEST@DONE");
        assert_eq!(quest.done_event, "TEST@DONE_EV");
        assert_eq!(quest.index_id, Some(2));
        let script = quest.scripts.get(&48).expect("script element");
        assert_eq!(script.source_lines, vec!["-- test line"]);
        assert_eq!(script.bytecode.len(), 6);
        assert_eq!(archive.rebuild(), data);
    }

    #[test]
    fn rejects_truncated_archive() {
        assert!(parse_spf(&[0u8; 4]).is_err());
    }

    #[test]
    fn unchanged_quests_rebuild_byte_exact() {
        let data = build_spf();
        let archive = parse_spf(&data).expect("parse synthetic SPF");
        let rebuilt = rebuild_spf_with_quests(&data, &archive.quests).expect("rebuild");
        assert_eq!(rebuilt, data);
    }

    #[test]
    fn shipped_archive_roundtrips_when_available() {
        let path = std::path::Path::new("E:/Games/SteamLibrary/steamapps/common/Overlord/Resources")
            .join("System_Quests.spf");
        let Ok(data) = std::fs::read(&path) else {
            return;
        };
        let archive = parse_spf(&data).expect("parse shipped SPF");
        assert_eq!(archive.quests.len(), 82);
        assert_eq!(archive.index_len(), 80);
        let rebuilt = rebuild_spf_with_quests(&data, &archive.quests).expect("rebuild shipped SPF");
        assert_eq!(rebuilt, data);
    }

    #[test]
    fn edits_survive_json_roundtrip() {
        let data = build_spf();
        let archive = parse_spf(&data).expect("parse synthetic SPF");
        let mut json: serde_json::Value =
            serde_json::from_str(&export_spf_to_json(&data).expect("export")).expect("json");
        json["quests"][0]["description"] = serde_json::json!("CHANGED@DESC");
        let bytes = import_spf_from_json(&json.to_string(), &data).expect("import");
        let parsed = parse_spf(&bytes).expect("parse edited SPF");
        assert_eq!(parsed.quests[0].description, "CHANGED@DESC");
        assert_eq!(parsed.quests[0].name, archive.quests[0].name);
        assert_eq!(parsed.quests[0].scripts[&48].bytecode, archive.quests[0].scripts[&48].bytecode);
    }
}
