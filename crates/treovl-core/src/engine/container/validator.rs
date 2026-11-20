//! Structural validation of Triumph Engine typed containers.
//!
//! The validator is deliberately independent of the asset-specific JSON
//! exporters. Its purpose is to answer one question: did we actually
//! understand the container layout, or did we silently lose bytes?

use serde::Serialize;

use crate::engine::assets::{parse_chunk_elements, parse_typed_container};
use crate::engine::format::{
    Endian, extract_slices_from_table, parse_raw_container_table, read_length_prefixed_string,
    serialize_container_payload_with_endian,
};

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warning,
}

#[derive(Debug, Clone, Serialize)]
pub struct ValidationIssue {
    pub severity: Severity,
    pub code: &'static str,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub offset: Option<usize>,
}

#[derive(Debug, Clone, Serialize)]
pub struct UnknownTag {
    pub id: u32,
    pub offset: usize,
    pub size: usize,
    pub bytes_hex: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ValidationReport {
    pub type_id_hex: String,
    pub file_len: usize,
    pub data_start: usize,
    pub element_count: usize,
    pub covered_len: usize,
    pub trailing_len: usize,
    pub roundtrip_ok: bool,
    pub first_diff_offset: Option<usize>,
    pub issues: Vec<ValidationIssue>,
    pub unknown_tags: Vec<UnknownTag>,
}

fn known_tag(id: u32) -> bool {
    matches!(id,
        1 | 19 | 20 | 21 | 22 | 23 | 25 | 28 | 29 | 30 | 31 | 32 | 33 | 36 | 37 | 38 | 39
        | 41 | 42 | 43 | 44 | 45 | 46 | 47 | 48 | 49 | 50 | 52 | 53 | 54 | 56 | 70 | 71
        | 74 | 75 | 77 | 78 | 80..=93 | 98 | 100 | 102..=115 | 128 | 146 | 201..=203
        | 250..=254 | 300..=301
    )
}

fn known_tag_in(context: &str, id: u32) -> bool {
    if matches!(id, 0 | 0xFF) {
        return true; // padding / terminator, not a real tag
    }
    match context {
        "bone_tlv" => matches!(id, 0x14..=0x19),
        "array_entry" => id == 7,
        "nested" => known_tag(id) || matches!(id, 0x14..=0x19),
        _ => known_tag(id),
    }
}

pub fn validate_container(data: &[u8]) -> Option<ValidationReport> {
    if data.len() < 5 {
        return None;
    }
    let type_id = u32::from_le_bytes(data[0..4].try_into().ok()?);
    if type_id < 0x0001_0000 || !matches!(type_id >> 24, 0 | 4) {
        return None;
    }
    let table = parse_raw_container_table(data, 4, false).ok()?;
    let slices = extract_slices_from_table(data, &table);

    let mut issues = Vec::new();
    let mut previous_offset = None;
    for entry in &table.entries {
        if let Some(prev) = previous_offset
            && entry.offset < prev
        {
            issues.push(ValidationIssue {
                severity: Severity::Error,
                code: "non_monotonic_offsets",
                message: format!(
                    "tag 0x{:X} offset {} goes backwards after {}",
                    entry.id, entry.offset, prev
                ),
                offset: Some(entry.offset),
            });
        }
        previous_offset = Some(entry.offset);
    }

    let covered = table.data_start + slices.iter().map(|(_, _, s)| s.len()).sum::<usize>();
    let trailing = data.len().saturating_sub(covered);
    if trailing > 0 {
        issues.push(ValidationIssue {
            severity: Severity::Error,
            code: "trailing_bytes",
            message: format!("{} bytes are not covered by any element", trailing),
            offset: Some(covered),
        });
    }

    let mut rebuilt = Vec::with_capacity(data.len());
    rebuilt.extend_from_slice(&type_id.to_le_bytes());
    rebuilt.extend(serialize_container_payload_with_endian(
        slices
            .iter()
            .map(|(id, large, slice)| (*id, *large, *slice)),
        table.endian,
    ));
    let roundtrip_ok = rebuilt == data;
    let first_diff = if roundtrip_ok {
        None
    } else {
        rebuilt
            .iter()
            .zip(data.iter())
            .position(|(a, b)| a != b)
            .or(Some(rebuilt.len().min(data.len())))
    };
    if !roundtrip_ok {
        issues.push(ValidationIssue {
            severity: Severity::Error,
            code: "roundtrip_mismatch",
            message: format!(
                "serialize(parse(original)) differs from the original ({} vs {} bytes)",
                rebuilt.len(),
                data.len()
            ),
            offset: first_diff,
        });
    }

    for (id, _, slice) in &slices {
        if slice.len() != 16 {
            continue;
        }
        let vals: Vec<f32> = slice
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| f32::from_le_bytes(c[..4].try_into().unwrap_or_default()))
            .collect();
        let norm_sq: f32 = vals.iter().map(|v| v * v).sum();
        if norm_sq > 0.25 && norm_sq < 4.0 && (norm_sq - 1.0).abs() > 0.01 {
            issues.push(ValidationIssue {
                severity: Severity::Warning,
                code: "quaternion_norm",
                message: format!(
                    "tag 0x{:X} looks like a quaternion but |q| = {:.4}",
                    id,
                    norm_sq.sqrt()
                ),
                offset: None,
            });
        }
    }

    let mut unknown_tags = Vec::new();
    for (id, _, slice) in &slices {
        if !known_tag(*id) {
            unknown_tags.push(UnknownTag {
                id: *id,
                offset: 0,
                size: slice.len(),
                bytes_hex: hex::encode(&slice[..slice.len().min(16)]),
            });
        }
    }
    if !unknown_tags.is_empty() {
        issues.push(ValidationIssue {
            severity: Severity::Warning,
            code: "unknown_tags",
            message: format!("{} tag(s) are not in the known schema", unknown_tags.len()),
            offset: None,
        });
    }

    if table.endian == Endian::Big {
        issues.push(ValidationIssue {
            severity: Severity::Warning,
            code: "big_endian_container",
            message: "container uses big endian offsets".to_string(),
            offset: None,
        });
    }

    Some(ValidationReport {
        type_id_hex: format!("{:08X}", type_id),
        file_len: data.len(),
        data_start: table.data_start,
        element_count: slices.len(),
        covered_len: covered,
        trailing_len: trailing,
        roundtrip_ok,
        first_diff_offset: first_diff,
        issues,
        unknown_tags,
    })
}

pub fn format_report(report: &ValidationReport, label: &str) -> String {
    let mut out = format!(
        "{}: type=0x{} len={} elements={} covered={} trailing={} roundtrip={}",
        label,
        report.type_id_hex,
        report.file_len,
        report.element_count,
        report.covered_len,
        report.trailing_len,
        if report.roundtrip_ok { "OK" } else { "FAIL" }
    );
    if let Some(off) = report.first_diff_offset {
        out.push_str(&format!(" first_diff=0x{:X}", off));
    }
    for issue in &report.issues {
        out.push_str(&format!(
            "
  [{}] {}: {}",
            match issue.severity {
                Severity::Error => "ERROR",
                Severity::Warning => "WARN",
            },
            issue.code,
            issue.message
        ));
    }
    out
}

#[derive(Debug, Clone, Serialize)]
pub struct TagNode {
    pub offset: usize,
    pub tag_id: u32,
    pub type_kind: String,
    pub size: usize,
    pub consumed: usize,
    pub context: String,
    pub raw_hex: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parsed_value: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
    pub status: String,
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub children: Vec<TagNode>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TagTreeSummary {
    pub coverage_bytes: usize,
    pub file_bytes: usize,
    pub coverage_percent: f32,
    pub tags_total: usize,
    pub tags_ok: usize,
    pub tags_mismatch: usize,
    pub tags_unknown: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct TagTree {
    pub type_id_hex: String,
    pub file_len: usize,
    pub summary: TagTreeSummary,
    pub unknown_tags: Vec<UnknownTag>,
    pub root: Vec<TagNode>,
}

fn bytes_hint(slice: &[u8]) -> Option<String> {
    if slice.len() >= 8 && slice.len().is_multiple_of(4) {
        let floats = slice
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|c| {
                let f = f32::from_le_bytes(c[..4].try_into().unwrap_or_default());
                f.is_finite() && f.abs() > 1e-6 && f.abs() < 1e6
            })
            .count();
        if floats * 4 >= slice.len() / 2 {
            return Some(format!("looks like {}×f32", slice.len() / 4));
        }
    }
    if slice.len() >= 4 {
        let count = u32::from_le_bytes(slice[0..4].try_into().unwrap_or_default()) as usize;
        if count > 0 && count < 100000 && 4 + count * 4 <= slice.len() {
            return Some("maybe [u32 count][payload]".to_string());
        }
    }
    None
}

fn parse_index_table(slice: &[u8]) -> Option<(usize, Vec<(u32, u32)>)> {
    let mut best: Option<(usize, Vec<(u32, u32)>)> = None;
    for start in 0..64usize.min(slice.len()) {
        let mut pos = start;
        let mut entries = Vec::new();
        let mut previous_offset = 0u32;
        let mut expected_index: Option<u32> = None;
        while pos + 8 <= slice.len() {
            let offset = u32::from_le_bytes(slice[pos..pos + 4].try_into().unwrap_or_default());
            let index = u32::from_le_bytes(slice[pos + 4..pos + 8].try_into().unwrap_or_default());
            let expected = *expected_index.get_or_insert(index);
            if offset <= previous_offset && !entries.is_empty() {
                break;
            }
            if index != expected {
                break;
            }
            entries.push((offset, index));
            previous_offset = offset;
            expected_index = Some(expected + 1);
            pos += 8;
        }
        if entries.len() >= 4 && best.as_ref().is_none_or(|b| entries.len() > b.1.len()) {
            best = Some((pos, entries));
        }
    }
    best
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
        let printable = (0x20..=0x7E).contains(&c);
        if printable {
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
        let seg_start = acc;
        let seg_end = acc + segment.len();
        if center_in_run >= seg_start && center_in_run <= seg_end {
            return segment.trim().to_string().into();
        }
        acc = seg_end + 1;
    }
    full.trim().to_string().into()
}

fn parse_ui_screen_table(data: &[u8]) -> Option<Vec<TagNode>> {
    let pattern = [0x04, 0x00, 0x71, 0x00, 0x81];
    let base = data
        .windows(pattern.len())
        .position(|w| w == pattern)
        .filter(|p| *p <= 8)?;
    if data.len() < base + 9 {
        return None;
    }
    let count = u32::from_le_bytes(data[base + 5..base + 9].try_into().ok()?) as usize;
    if count == 0 || count > 4096 {
        return None;
    }
    let mut pos = base + 9;
    let mut entries = Vec::with_capacity(count);
    for i in 0..count {
        if pos + 8 > data.len() {
            return None;
        }
        let id = u16::from_le_bytes(data[pos..pos + 2].try_into().ok()?) as u32;
        pos += 2;
        let flags = u16::from_le_bytes(data[pos..pos + 2].try_into().ok()?) as u32;
        pos += 2;
        if i == 0 {
            let _zero = u16::from_le_bytes(data[pos..pos + 2].try_into().ok()?);
            pos += 2;
        }
        let offset = u32::from_le_bytes(data[pos..pos + 4].try_into().ok()?) as usize;
        pos += 4;
        entries.push((id, flags, offset));
    }
    let mut out = Vec::with_capacity(entries.len());
    for (id, flags, offset) in entries {
        let center = base + offset;
        let text = read_nearby_ascii(data, center);
        out.push(TagNode {
            offset,
            tag_id: id,
            context: "ui_screen_entry".to_string(),
            type_kind: if text.is_some() {
                "string".to_string()
            } else {
                "bytes".to_string()
            },
            size: 0,
            consumed: 0,
            raw_hex: String::new(),
            parsed_value: text,
            hint: if flags != 0 {
                Some(format!("flags=0x{:X}", flags))
            } else {
                None
            },
            status: "OK".to_string(),
            children: Vec::new(),
        });
    }
    Some(out)
}
fn classify_leaf(slice: &[u8]) -> (String, Option<String>, Option<String>, Vec<TagNode>) {
    if let Some(s) = read_length_prefixed_string(slice)
        && s.len() + 4 == slice.len()
    {
        return ("string".to_string(), Some(s), None, Vec::new());
    }
    if slice.len() == 4 {
        let u = u32::from_le_bytes(slice.try_into().unwrap_or_default());
        let f = f32::from_le_bytes(slice.try_into().unwrap_or_default());
        let text = if u == u32::MAX {
            format!("u32={} flags=0xFFFFFFFF sentinel=true", u)
        } else {
            format!("u32={} f32={} as_id={}", u, f, u)
        };
        return ("scalar4".to_string(), Some(text), None, Vec::new());
    }
    ("bytes".to_string(), None, bytes_hint(slice), Vec::new())
}

fn parse_small_tlv(data: &[u8]) -> Option<Vec<TagNode>> {
    if data.is_empty() {
        return None;
    }
    let count = data[0] as usize;
    if count == 0 || count > 16 || 1 + count * 2 > data.len() {
        return None;
    }
    let data_start = 1 + count * 2;
    let mut entries = Vec::new();
    let mut previous_offset = 0usize;
    for i in 0..count {
        let tag = data[1 + i * 2] as u32;
        let offset = data[2 + i * 2] as usize;
        if offset < previous_offset {
            return None;
        }
        previous_offset = offset;
        let end = if i + 1 < count {
            data[2 + (i + 1) * 2] as usize
        } else {
            data.len() - data_start
        };
        let max_end = data.len() - data_start;
        let available_end = end.min(max_end);
        if offset >= max_end || available_end <= offset {
            continue;
        }
        entries.push((tag, offset, end, available_end));
    }
    let mut out = Vec::new();
    for (tag, start, end, available_end) in entries {
        let expected_size = end.saturating_sub(start);
        let consumed = available_end.saturating_sub(start);
        let slice = &data[data_start + start..data_start + available_end];
        let (type_kind, parsed_value, hint, children) = classify_leaf(slice);
        out.push(TagNode {
            offset: start,
            tag_id: tag,
            context: "bone_tlv".to_string(),
            type_kind,
            size: expected_size,
            consumed,
            raw_hex: hex::encode_upper(slice),
            parsed_value,
            hint,
            status: if consumed != expected_size {
                "MISMATCH"
            } else {
                "OK"
            }
            .to_string(),
            children,
        });
    }
    Some(out)
}

fn parse_array_children(slice: &[u8]) -> (usize, Vec<(u32, u32)>, Vec<TagNode>) {
    let Some((table_end, entries)) = parse_index_table(slice) else {
        return (0, Vec::new(), Vec::new());
    };
    let mut base = table_end + 4;
    if base > slice.len() {
        return (entries.len(), entries, Vec::new());
    }
    let mut starts = Vec::with_capacity(entries.len() + 1);
    starts.push(base);
    for (offset, _) in entries.iter().skip(1) {
        base = base.saturating_add(*offset as usize);
        if base >= slice.len() {
            break;
        }
        starts.push(base);
    }
    let mut children = Vec::new();
    for i in 0..starts.len() {
        let pos = starts[i];
        if pos + 4 > slice.len() {
            break;
        }
        let tag = u16::from_le_bytes(slice[pos..pos + 2].try_into().unwrap_or_default()) as u32;
        let declared =
            u16::from_le_bytes(slice[pos + 2..pos + 4].try_into().unwrap_or_default()) as usize;
        let end = if i + 1 < starts.len() {
            starts[i + 1]
        } else {
            slice.len()
        };
        if end <= pos + 4 {
            break;
        }
        let data = &slice[pos + 4..end];
        let (type_kind, parsed_value, hint, grand) = if let Some(small) = parse_small_tlv(data) {
            ("nested".to_string(), None, None, small)
        } else {
            classify_leaf(data)
        };
        children.push(TagNode {
            offset: pos,
            tag_id: tag,
            context: "array_entry".to_string(),
            type_kind,
            size: declared.max(end - pos),
            consumed: end - pos,
            raw_hex: hex::encode_upper(&slice[pos..pos + 4]),
            parsed_value,
            hint,
            status: "OK".to_string(),
            children: grand,
        });
    }
    (entries.len(), entries, children)
}
fn classify_bytes(slice: &[u8]) -> (String, Option<String>, Option<String>, Vec<TagNode>) {
    if let Some(entries) = parse_ui_screen_table(slice) {
        return (
            "ui_screen".to_string(),
            Some(format!("entries={}", entries.len())),
            None,
            entries,
        );
    }
    if let Some(s) = read_length_prefixed_string(slice)
        && s.len() + 4 == slice.len()
    {
        return ("string".to_string(), Some(s), None, Vec::new());
    }

    let nested = if let Ok((_, elems)) = parse_typed_container(slice) {
        Some(elems)
    } else if let Ok((_, elems)) = parse_chunk_elements(slice) {
        Some(elems)
    } else {
        None
    };
    // A short payload whose "container" parses to nothing but empty elements is a
    // scalar that happened to look like a TOC (e.g. `01 00 40 15` = u32 0x15400001:
    // control=1 claims one small entry, but the declared offset is out of range).
    // Without this guard the same scalar is classified `nested` or `scalar4` depending
    // only on its low byte, which shows up as a false cross-chunk signature conflict.
    let empty_toc = slice.len() <= 8
        && nested
            .as_ref()
            .is_some_and(|elems| elems.iter().all(|(_, d)| d.is_empty()));
    if let Some(elems) = nested
        && !empty_toc
    {
        // A single element covering the whole payload is an opaque array, not
        // a real nested container. Do not recurse into it or emit a 41 KB blob.
        if slice.len() > 256 && elems.len() == 1 && elems[0].1.len() + 3 >= slice.len() {
            let (count, entries, children) = parse_array_children(&elems[0].1);
            return (
                "array".to_string(),
                Some(format!("entries={}", count)),
                Some(format!(
                    "index_range={:?}..={:?}",
                    entries.first().map(|e| e.1),
                    entries.last().map(|e| e.1)
                )),
                children,
            );
        }
        let children: Vec<TagNode> = elems
            .iter()
            .map(|(id, data)| {
                let (type_kind, parsed_value, hint, children) = classify_bytes(data);
                TagNode {
                    offset: 0,
                    tag_id: *id,
                    context: "nested".to_string(),
                    type_kind,
                    size: data.len(),
                    consumed: data.len(),
                    raw_hex: hex::encode_upper(data),
                    parsed_value,
                    hint,
                    status: "OK".to_string(),
                    children,
                }
            })
            .collect();
        return ("nested".to_string(), None, None, children);
    }

    if slice.len() == 4 {
        let u = u32::from_le_bytes(slice.try_into().unwrap_or_default());
        let f = f32::from_le_bytes(slice.try_into().unwrap_or_default());
        let sentinel = u == u32::MAX;
        let text = if sentinel {
            format!("u32={} flags=0xFFFFFFFF sentinel=true", u)
        } else if (0.01..=10000.0).contains(&f.abs()) && f.is_finite() {
            format!("u32={} f32={} as_id={}", u, f, u)
        } else {
            format!("u32={} flags=0x{:08X} as_id={}", u, u, u)
        };
        return ("scalar4".to_string(), Some(text), None, Vec::new());
    }

    let hint = bytes_hint(slice);
    ("bytes".to_string(), None, hint, Vec::new())
}

fn node_status(raw: &[u8]) -> String {
    match validate_container(raw) {
        Some(report) if !report.roundtrip_ok => "MISMATCH".to_string(),
        _ => "OK".to_string(),
    }
}

fn build_node(offset: usize, id: u32, slice: &[u8]) -> TagNode {
    let (type_kind, parsed_value, hint, children) = classify_bytes(slice);
    TagNode {
        offset,
        tag_id: id,
        context: "top_level".to_string(),
        type_kind,
        size: slice.len(),
        consumed: slice.len(),
        raw_hex: hex::encode_upper(slice),
        parsed_value,
        hint,
        status: node_status(slice),
        children,
    }
}

pub fn build_tag_tree(data: &[u8]) -> Option<TagTree> {
    if data.len() < 5 {
        return None;
    }
    let type_id = u32::from_le_bytes(data[0..4].try_into().ok()?);
    if type_id < 0x0001_0000 || !matches!(type_id >> 24, 0 | 4) {
        return None;
    }
    let table = parse_raw_container_table(data, 4, false).ok()?;
    let slices = extract_slices_from_table(data, &table);
    let mut root = Vec::with_capacity(slices.len());
    let mut covered_elements = 0usize;
    for i in 0..slices.len() {
        let (id, _, slice) = &slices[i];
        let entry = &table.entries[i];
        let actual_size = if i + 1 < slices.len() {
            table.entries[i + 1].offset.saturating_sub(entry.offset)
        } else {
            data.len().saturating_sub(table.data_start + entry.offset)
        };
        let usable = actual_size.min(slice.len());
        let mut node = build_node(entry.offset, *id, &slice[..usable]);
        if actual_size != usable {
            node.status = "MISMATCH".to_string();
            node.size = actual_size;
            node.consumed = usable;
        }
        covered_elements += actual_size;
        root.push(node);
    }

    let covered = table.data_start + covered_elements;
    fn count_nodes(node: &TagNode) -> usize {
        1 + node.children.iter().map(count_nodes).sum::<usize>()
    }
    fn count_mismatch(node: &TagNode) -> usize {
        usize::from(node.status == "MISMATCH")
            + node.children.iter().map(count_mismatch).sum::<usize>()
    }
    fn count_unknown(node: &TagNode) -> usize {
        usize::from(!known_tag_in(&node.context, node.tag_id))
            + node.children.iter().map(count_unknown).sum::<usize>()
    }
    fn collect_unknown(node: &TagNode, out: &mut Vec<UnknownTag>) {
        if !known_tag_in(&node.context, node.tag_id) {
            out.push(UnknownTag {
                id: node.tag_id,
                offset: node.offset,
                size: node.size,
                bytes_hex: node.raw_hex.clone(),
            });
        }
        for child in &node.children {
            collect_unknown(child, out);
        }
    }
    let tags_total = root.iter().map(count_nodes).sum::<usize>();
    let tags_mismatch = root.iter().map(count_mismatch).sum::<usize>();
    let tags_unknown = root.iter().map(count_unknown).sum::<usize>();
    let mut unknown_tags = Vec::new();
    for node in &root {
        collect_unknown(node, &mut unknown_tags);
    }
    Some(TagTree {
        type_id_hex: format!("{:08X}", type_id),
        file_len: data.len(),
        summary: TagTreeSummary {
            coverage_bytes: covered,
            file_bytes: data.len(),
            coverage_percent: if data.is_empty() {
                0.0
            } else {
                covered as f32 * 100.0 / data.len() as f32
            },
            tags_total,
            tags_ok: tags_total - tags_mismatch,
            tags_mismatch,
            tags_unknown,
        },
        unknown_tags,
        root,
    })
}

pub fn tag_tree_dump(tree: &TagTree, limit: Option<usize>) -> String {
    fn dump_node(out: &mut String, node: &TagNode, depth: usize, limit: Option<usize>) {
        out.push_str(&format!(
            "{}[offset=0x{:X}] tag=0x{:X} type={} size={} consumed={} status={}",
            "  ".repeat(depth),
            node.offset,
            node.tag_id,
            node.type_kind,
            node.size,
            node.consumed,
            node.status
        ));
        if let Some(v) = &node.parsed_value {
            out.push_str(&format!(" value={:?}", v));
        }
        if let Some(h) = &node.hint {
            out.push_str(&format!(" hint={:?}", h));
        }
        let raw = if node.type_kind == "array" || node.raw_hex.len() > 128 {
            format!("{}...", &node.raw_hex[..node.raw_hex.len().min(64)])
        } else {
            node.raw_hex.clone()
        };
        out.push_str(&format!(" raw={}", raw));
        out.push('\n');
        let total = node.children.len();
        let show = limit.unwrap_or(total);
        if total <= show {
            for child in &node.children {
                dump_node(out, child, depth + 1, limit);
            }
        } else {
            let head_end = show.min(total);
            let tail_start = total.saturating_sub(show).max(head_end);
            for child in &node.children[..head_end] {
                dump_node(out, child, depth + 1, limit);
            }
            let omitted = tail_start.saturating_sub(head_end);
            if omitted > 0 {
                out.push_str(&format!(
                    "{}  ... {} entries omitted (total {}) ...\n",
                    "  ".repeat(depth),
                    omitted,
                    total
                ));
            }
            for child in &node.children[tail_start..] {
                dump_node(out, child, depth + 1, limit);
            }
        }
    }

    fn unconsumed(node: &TagNode) -> usize {
        let own = if node.status == "MISMATCH" {
            node.size.saturating_sub(node.consumed)
        } else {
            0
        };
        own + node.children.iter().map(unconsumed).sum::<usize>()
    }

    let mut out = format!(
        "# tag_tree type=0x{} len={}\n",
        tree.type_id_hex, tree.file_len
    );
    out.push_str(&format!(
        "# coverage: {}/{} bytes ({:.2}%)\n",
        tree.summary.coverage_bytes, tree.summary.file_bytes, tree.summary.coverage_percent
    ));
    out.push_str(&format!(
        "# tags: total={} ok={} mismatch={} unknown={}\n",
        tree.summary.tags_total,
        tree.summary.tags_ok,
        tree.summary.tags_mismatch,
        tree.summary.tags_unknown
    ));
    let tail = tree.root.iter().map(unconsumed).sum::<usize>();
    out.push_str(&format!(
        "# recursive: {} unconsumed bytes anywhere\n",
        tail
    ));
    if !tree.unknown_tags.is_empty() {
        out.push_str("# unknown_tags:\n");
        for tag in &tree.unknown_tags {
            out.push_str(&format!(
                "#   tag=0x{:X} offset=0x{:X} size={} bytes={}\n",
                tag.id, tag.offset, tag.size, tag.bytes_hex
            ));
        }
    }
    for node in &tree.root {
        dump_node(&mut out, node, 0, limit);
    }
    out
}

#[derive(Debug, Clone, Serialize)]
pub struct SignatureConflict {
    pub type_id_hex: String,
    pub tag_id: u32,
    pub signatures: Vec<(String, String)>,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct CrossFileReport {
    pub files_checked: usize,
    pub conflicts: Vec<SignatureConflict>,
}

pub fn cross_validate(files: &[(String, Vec<u8>)]) -> CrossFileReport {
    use std::collections::HashMap;
    let mut map: HashMap<(u32, u32), HashMap<String, String>> = HashMap::new();
    for (label, data) in files {
        let Some(tree) = build_tag_tree(data) else {
            continue;
        };
        let type_id = u32::from_str_radix(&tree.type_id_hex, 16).unwrap_or(0);
        for node in &tree.root {
            map.entry((type_id, node.tag_id))
                .or_default()
                .insert(node.type_kind.clone(), label.clone());
        }
    }
    let mut conflicts = Vec::new();
    for ((type_id, tag_id), signatures) in map {
        if signatures.len() > 1 {
            conflicts.push(SignatureConflict {
                type_id_hex: format!("{:08X}", type_id),
                tag_id,
                signatures: signatures.into_iter().collect(),
            });
        }
    }
    conflicts.sort_by_key(|c| (c.type_id_hex.clone(), c.tag_id));
    CrossFileReport {
        files_checked: files.len(),
        conflicts,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tag_tree_dump_handles_a_small_node_with_a_bigger_limit() {
        // The CLI uses limit=4 by default; a node with 5 children used to underflow
        // `total - show * 2` and panic while dumping a real character chunk.
        let child = |i: usize| TagNode {
            offset: i * 4,
            tag_id: i as u32,
            type_kind: "scalar4".into(),
            size: 4,
            consumed: 4,
            context: "test".into(),
            raw_hex: "00000000".into(),
            parsed_value: None,
            hint: None,
            status: "OK".into(),
            children: Vec::new(),
        };
        let tree = TagTree {
            type_id_hex: "00464003".into(),
            file_len: 40,
            summary: TagTreeSummary {
                coverage_bytes: 40,
                file_bytes: 40,
                coverage_percent: 100.0,
                tags_total: 11,
                tags_ok: 11,
                tags_mismatch: 0,
                tags_unknown: 0,
            },
            unknown_tags: Vec::new(),
            root: vec![TagNode {
                children: (0..10).map(child).collect(),
                ..child(99)
            }],
        };
        let text = tag_tree_dump(&tree, Some(4));
        assert!(text.contains("2 entries omitted"), "{text}");
        // Both the head and the tail of the child list are still printed.
        assert!(text.contains("tag=0x0"), "{text}");
        assert!(text.contains("tag=0x9"), "{text}");
    }
}
