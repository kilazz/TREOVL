//! Schema-driven binary parsing.
//!
//! This is the primary representation for parsed chunk data. JSON exporters
//! should be built from `ParsedValue`, not from generic raw-byte guesses.

use serde::Serialize;
use serde_json::Value as JsonValue;
use serde_json::Value;

use crate::engine::assets::{parse_chunk_elements, parse_typed_container};
use crate::engine::format::{
    extract_slices_from_table, parse_raw_container_table, read_length_prefixed_string,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ValueKind {
    String,
    ScalarU32,
    ScalarF32,
    Flags,
    Bytes,
    Array,
    Nested,
    ResourceRef,
    Color,
    Vector,
    Unknown,
}

#[derive(Debug, Clone, Serialize)]
pub struct ParsedValue {
    pub offset: usize,
    pub tag_id: u32,
    pub kind: ValueKind,
    pub raw: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<JsonValue>,
    pub confidence: &'static str,
    #[serde(default)]
    pub large: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<ParsedValue>,
}

impl ParsedValue {
    fn new(offset: usize, tag_id: u32, kind: ValueKind, raw: &[u8]) -> Self {
        Self {
            offset,
            tag_id,
            kind,
            raw: hex::encode_upper(raw),
            value: None,
            confidence: "observed",
            large: false,
            children: Vec::new(),
        }
    }
}

fn classify(data: &[u8]) -> (ValueKind, Option<JsonValue>, Vec<ParsedValue>) {
    if let Some(s) = read_length_prefixed_string(data)
        && s.len() + 4 == data.len()
    {
        return (ValueKind::String, Some(JsonValue::String(s)), Vec::new());
    }
    if data.len() == 4 {
        let u = u32::from_le_bytes(data.try_into().unwrap_or_default());
        let f = f32::from_le_bytes(data.try_into().unwrap_or_default());
        if u == u32::MAX {
            return (
                ValueKind::Flags,
                Some(serde_json::json!({"u32": u, "sentinel": true})),
                Vec::new(),
            );
        }
        if f.is_finite() && f.abs() >= 0.01 && f.abs() < 1e6 {
            return (
                ValueKind::ScalarF32,
                Some(serde_json::json!({"f32": f, "u32": u})),
                Vec::new(),
            );
        }
        return (
            ValueKind::ScalarU32,
            Some(serde_json::json!({"u32": u})),
            Vec::new(),
        );
    }
    (ValueKind::Bytes, None, Vec::new())
}

fn read_nearby_ascii(data: &[u8], center: usize) -> Option<String> {
    let start = center.saturating_sub(6);
    let end = (center + 40).min(data.len());
    if start >= end {
        return None;
    }
    let mut best: Option<(usize, usize)> = None;
    let mut run_start: Option<usize> = None;
    for (j, &c) in data[start..end].iter().enumerate() {
        let i = start + j;
        if (0x20..=0x7E).contains(&c) {
            run_start.get_or_insert(i);
        } else if let Some(s) = run_start.take()
            && i - s >= 2
            && best.is_none_or(|(bs, _)| i - s > bs - s)
        {
            best = Some((s, i));
        }
    }
    if let Some(s) = run_start {
        let len = end - s;
        if len >= 2 && best.is_none_or(|(bs, _)| len > bs - s) {
            best = Some((s, end));
        }
    }
    let (s, e) = best?;
    let full = String::from_utf8_lossy(&data[s..e]).to_string();
    let center_in_run = center.saturating_sub(s);
    let mut acc = 0usize;
    for segment in full.split('@') {
        let seg_end = acc + segment.len();
        if center_in_run >= acc && center_in_run <= seg_end {
            return segment.trim().to_string().into();
        }
        acc = seg_end + 1;
    }
    full.trim().to_string().into()
}

fn parse_ui_screen(data: &[u8]) -> Option<Vec<ParsedValue>> {
    let pattern = [0x04, 0x00, 0x71, 0x00, 0x81];
    let base = data
        .windows(pattern.len())
        .position(|w| w == pattern)
        .filter(|p| *p <= 16)?;
    let count = u32::from_le_bytes(data[base + 5..base + 9].try_into().ok()?) as usize;
    if count == 0 || count > 4096 {
        return None;
    }
    let mut pos = base + 9;
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        if pos + 8 > data.len() {
            return None;
        }
        let id = u16::from_le_bytes(data[pos..pos + 2].try_into().ok()?) as u32;
        pos += 2;
        let flags = u16::from_le_bytes(data[pos..pos + 2].try_into().ok()?) as u32;
        pos += 2;
        if i == 0 {
            pos += 2;
        }
        let offset = u32::from_le_bytes(data[pos..pos + 4].try_into().ok()?) as usize;
        pos += 4;
        let text = read_nearby_ascii(data, base + offset);
        let mut node = ParsedValue::new(
            offset,
            id,
            if text.is_some() {
                ValueKind::String
            } else {
                ValueKind::Unknown
            },
            &[],
        );
        node.value = if let Some(s) = text {
            if flags != 0 {
                Some(serde_json::json!({"value": s, "flags": format!("0x{:X}", flags)}))
            } else {
                Some(serde_json::json!(s))
            }
        } else if flags != 0 {
            Some(serde_json::json!({"flags": format!("0x{:X}", flags)}))
        } else {
            None
        };
        out.push(node);
    }
    Some(out)
}

/// Patches `socket_offsets` blobs inside a raw element **in place**.
///
/// Each socket is a typed container `0x0046105A` with:
/// - tag 30: 3×f32 translation
/// - tag 34: 4×f32 quaternion
/// - tag 35: length-prefixed socket name (equal-length replacements only)
pub fn patch_socket_offsets(
    raw: &[u8],
    sockets: &JsonValue,
    endian: crate::engine::format::Endian,
) -> Option<Vec<u8>> {
    let list = sockets.as_array()?;
    if list.is_empty() {
        return None;
    }
    let magic = [0x5A, 0x10, 0x46, 0x00];
    let mut starts = Vec::new();
    let mut pos = 0usize;
    while pos + 4 <= raw.len() {
        if let Some(rel) = raw[pos..].windows(4).position(|w| w == magic) {
            let start = pos + rel;
            if parse_typed_container(&raw[start..]).is_ok_and(|(id, _)| id == 0x0046_105A) {
                starts.push(start);
            }
            pos = start + 4;
        } else {
            break;
        }
    }
    if starts.is_empty() {
        return None;
    }
    let mut out = raw.to_vec();
    for (idx, start) in starts.iter().enumerate() {
        let Some(socket) = list.get(idx) else { break };
        let blob = &raw[*start..];
        let Ok((type_id, _)) = parse_typed_container(blob) else {
            continue;
        };
        if type_id != 0x0046_105A {
            continue;
        }
        let Ok(table) = parse_raw_container_table(blob, 4, false) else {
            continue;
        };
        let slices = extract_slices_from_table(blob, &table);
        for ((tag, _, slice), entry) in slices.iter().zip(table.entries.iter()) {
            let abs_start = *start + table.data_start + entry.offset;
            let abs_end = abs_start + slice.len();
            if abs_end > out.len() {
                continue;
            }
            match *tag {
                30 => {
                    if let Some(arr) = socket.get("translation").and_then(JsonValue::as_array)
                        && arr.len() == 3
                        && slice.len() >= 12
                    {
                        let mut bytes = Vec::with_capacity(12);
                        for v in arr.iter().take(3) {
                            let _ = endian.write_f32(&mut bytes, v.as_f64().unwrap_or(0.0) as f32);
                        }
                        out[abs_start..abs_start + 12].copy_from_slice(&bytes);
                    }
                }
                34 => {
                    if let Some(arr) = socket.get("rotation_quat").and_then(JsonValue::as_array)
                        && arr.len() == 4
                        && slice.len() >= 16
                    {
                        let mut bytes = Vec::with_capacity(16);
                        for v in arr.iter().take(4) {
                            let _ = endian.write_f32(&mut bytes, v.as_f64().unwrap_or(0.0) as f32);
                        }
                        out[abs_start..abs_start + 16].copy_from_slice(&bytes);
                    }
                }
                35 => {
                    if let Some(name) = socket.get("socket_name").and_then(JsonValue::as_str) {
                        let new_bytes = endian.write_length_prefixed_string(name);
                        if new_bytes.len() == slice.len() {
                            out[abs_start..abs_end].copy_from_slice(&new_bytes);
                        }
                    }
                }
                _ => {}
            }
        }
    }
    Some(out)
}

/// Patches a length-prefixed string inside a nested container **in place**.
/// Rebuilding the whole nested table changes table layout and breaks lossless
/// roundtrip, so only equal-length replacements are applied.
pub fn patch_nested_string(
    raw: &[u8],
    sub_tag: u32,
    text: &str,
    endian: crate::engine::format::Endian,
) -> Option<Vec<u8>> {
    let table = parse_raw_container_table(raw, 0, false).ok()?;
    let slices = extract_slices_from_table(raw, &table);
    for ((id, _, slice), entry) in slices.iter().zip(table.entries.iter()) {
        if *id != sub_tag {
            continue;
        }
        let old = read_length_prefixed_string(slice)?;
        let new_bytes = endian.write_length_prefixed_string(text);
        if new_bytes.len() != slice.len() {
            return None;
        }
        let start = table.data_start + entry.offset;
        let end = start + slice.len();
        if end > raw.len() {
            return None;
        }
        let mut out = raw.to_vec();
        out[start..end].copy_from_slice(&new_bytes);
        let _ = old;
        return Some(out);
    }
    None
}

/// Extracts raw elements from a v2 JSON document so an importer can rebuild
/// the container byte-for-byte.
pub fn elements_from_json(value: &JsonValue) -> Option<Vec<(u32, bool, Vec<u8>)>> {
    let children = value.get("schema")?.get("children")?.as_array()?;
    let mut out = Vec::with_capacity(children.len());
    for child in children {
        let id = child.get("tag_id")?.as_u64()? as u32;
        let large = child.get("large").and_then(Value::as_bool).unwrap_or(false);
        let raw = child.get("raw")?.as_str()?;
        out.push((id, large, hex::decode(raw).ok()?));
    }
    Some(out)
}

/// Parses a single raw block using the schema value model.
pub fn parse_single_value(data: &[u8]) -> ParsedValue {
    if let Ok((_, elements)) = parse_chunk_elements(data) {
        let mut root = ParsedValue::new(0, 0, ValueKind::Nested, data);
        for (tag, raw) in elements {
            let (kind, value, children) = classify(&raw);
            root.children.push(ParsedValue {
                offset: 0,
                tag_id: tag,
                kind,
                raw: hex::encode_upper(&raw),
                value,
                confidence: "observed",
                large: false,
                children,
            });
        }
        if !root.children.is_empty() {
            return root;
        }
    }
    let (kind, value, children) = classify(data);
    ParsedValue {
        offset: 0,
        tag_id: 0,
        kind,
        raw: hex::encode_upper(data),
        value,
        confidence: "observed",
        large: false,
        children,
    }
}

/// Parses a typed container according to its type id.
pub fn parse_with_schema(type_id: u32, data: &[u8]) -> Option<ParsedValue> {
    if data.len() < 4 {
        return None;
    }
    let outer_type = u32::from_le_bytes(data[0..4].try_into().ok()?);
    if outer_type != type_id {
        return None;
    }
    let table = parse_raw_container_table(data, 4, false).ok()?;
    let slices = extract_slices_from_table(data, &table);
    let mut root = ParsedValue::new(0, 0, ValueKind::Nested, &[]);
    for ((tag, large, raw), entry) in slices.iter().zip(table.entries.iter()) {
        let (kind, value, mut children) = classify(raw);
        if type_id == 0x0071_0023
            && *tag == 1
            && let Some(ui) = parse_ui_screen(raw)
        {
            children = ui;
        }
        root.children.push(ParsedValue {
            offset: entry.offset,
            tag_id: *tag,
            kind,
            raw: hex::encode_upper(raw),
            value,
            confidence: "observed",
            large: *large,
            children,
        });
    }
    Some(root)
}

/// Parses a chunk-elements container into the same tree shape.
pub fn parse_chunk_elements_as_values(data: &[u8]) -> Option<ParsedValue> {
    let (_, elements) = parse_chunk_elements(data).ok()?;
    let mut root = ParsedValue::new(0, 0, ValueKind::Nested, &[]);
    for (tag, raw) in elements {
        let (kind, value, children) = classify(&raw);
        root.children.push(ParsedValue {
            offset: 0,
            tag_id: tag,
            kind,
            raw: hex::encode_upper(&raw),
            value,
            confidence: "observed",
            large: false,
            children,
        });
    }
    Some(root)
}
