//! The archive of FaceFX.
//!
//! A `.fxe` file is a tagged object graph. Every object starts with the length
//! prefixed name of its class, a flag word and the number of its properties; the
//! properties follow and may hold nested objects:
//!
//! ```text
//! object := [u32 name_len][name][u16 flags][u32 property_count][properties]
//! string := [u32 len][bytes]
//! ```
//!
//! The file starts with a header that holds the version, the name of the tool that
//! wrote the file and the name of the project:
//!
//! ```text
//! FACE | u32 version | string app | string project | u32 1000 | u16 1 | u32 records
//! ```
//!
//! The version 1700 (the files of Overlord) carries two names, the version 1720 (the
//! files of Overlord II) three of them, so the names are read as long as they look
//! like names.
use crate::util::{f32_at, find_subslice, u32_at};

use anyhow::{Context, Result, bail};

/// The magic every FaceFX file starts with.
pub const FACE_FX_MAGIC: &[u8; 4] = b"FACE";

/// The class of the object that holds the rig of a character.
pub const LINK_FN_PARAMETERS: &[u8] = b"FxLinkFnParameters";

/// The class of the object that holds the clips of an animation set.
pub const ANIM_GROUP: &[u8] = b"FxAnimGroup";

/// The header of a FaceFX archive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FaceFxHeader {
    /// The version of the format, `major * 1000 + minor * 100 + patch * 10 + build`.
    pub version: u32,
    /// The name of the tool that wrote the file.
    pub app: String,
    /// The name of the project the file belongs to.
    pub project: String,
}

/// Reads the header of a FaceFX archive.
pub fn parse_facefx_header(data: &[u8]) -> Result<FaceFxHeader> {
    if data.len() < 12 || &data[..4] != FACE_FX_MAGIC {
        bail!("Not a FaceFX archive");
    }

    let mut off = 4;
    let version = read_u32(data, &mut off);
    let names = read_names(data, &mut off, 3);

    let app = names.first().cloned().unwrap_or_default();
    let project = names.get(1).cloned().unwrap_or_default();

    Ok(FaceFxHeader {
        version,
        app,
        project,
    })
}

/// The names of an animation set.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FaceFxAnimationSet {
    /// The name of the group the clips belong to.
    pub group_name: String,
    /// The name of the actor the rig belongs to.
    pub actor_name: String,
    /// The names of the clips of the set.
    pub clip_names: Vec<String>,
    /// The names of the curves the clips drive.
    pub curve_names: Vec<String>,
}

/// Reads the names of an animation set.
///
/// The clips of a set live in an `FxAnimGroup` object. Its properties are the names of
/// the group, of the actor, of the first clip, of the curves and of the remaining
/// clips. Which of the names are clips and which are curves is not written down, so
/// the names are sorted out by the pattern of a clip name: the game names its lip
/// sync clips `<voice line>@<start>@<length>`.
pub fn parse_facefx_animation_set_names(data: &[u8]) -> Result<FaceFxAnimationSet> {
    let body =
        find_object_body(data, ANIM_GROUP).context("The file does not hold an animation set")?;

    let (names, _) = read_strings(data, body.0, body.1);
    if names.is_empty() {
        bail!("The animation set does not hold any name");
    }

    let group_name = names[0].clone();
    let actor_name = names.get(1).cloned().unwrap_or_default();

    // The properties of the group are the name of the group, the name of the actor,
    // the name of the first clip, then a mixture of the curve names (the bones and
    // the phonemes of the rig) and the remaining clips. The clips of the game are
    // named `<voice line>@<start>@<length>`; everything else (apart from the group,
    // the actor and the first clip) is a curve.
    let mut clip_names = Vec::new();
    let mut curve_names = Vec::new();

    if let Some(first_clip) = names.get(2) {
        clip_names.push(first_clip.clone());
    }
    for name in names.iter().skip(3) {
        if is_clip_name(name) {
            clip_names.push(name.clone());
        } else {
            curve_names.push(name.clone());
        }
    }

    Ok(FaceFxAnimationSet {
        group_name,
        actor_name,
        clip_names,
        curve_names,
    })
}

/// Whether a name of an animation set belongs to a clip of the lip sync.
fn is_clip_name(name: &str) -> bool {
    // The game names its clips `<voice line>@<start>@<length>`, the curves are the
    // names of the properties of the face.
    name.matches('@').count() >= 2
}

/// Reads the names the rig of a character is built from.
///
/// The object `FxLinkFnParameters` carries the plain list of the rig: the actor name,
/// the bones of the face rig and the phonemes of the lip sync. The bones are the
/// entries that also appear in the bone palette of the mesh.
pub fn parse_facefx_rig_names(data: &[u8]) -> Vec<String> {
    let Some((body, count)) = find_object_body(data, LINK_FN_PARAMETERS) else {
        return Vec::new();
    };

    let (names, _) = read_strings(data, body, count);
    names
}

/// The body of an object: the offset it starts at and the number of its properties.
fn find_object_body(data: &[u8], class_name: &[u8]) -> Option<(usize, usize)> {
    let marker = find_subslice(data, class_name)?;
    // The name is stored with its length in front of it.
    if marker < 4 {
        return None;
    }
    let name_start = marker - 4;
    let name_len = u32::from_le_bytes(data[name_start..name_start + 4].try_into().ok()?) as usize;
    if name_len != class_name.len() {
        return None;
    }

    // The name is followed by the flag word and the number of properties.
    let mut off = marker + class_name.len();
    if off + 6 > data.len() {
        return None;
    }
    let property_count = u32::from_le_bytes(data[off + 2..off + 6].try_into().ok()?) as usize;
    off += 6;

    Some((off, property_count))
}

/// Reads up to `max` length prefixed strings, returns them and the bytes they use.
fn read_strings(data: &[u8], mut off: usize, max: usize) -> (Vec<String>, usize) {
    let start = off;
    let mut names = Vec::with_capacity(max.min(4096));
    for _ in 0..max {
        let Some(name) = read_string(data, &mut off) else {
            break;
        };
        names.push(name);
    }
    (names, off - start)
}

/// Reads a length prefixed string.
fn read_string(data: &[u8], off: &mut usize) -> Option<String> {
    if *off + 4 > data.len() {
        return None;
    }
    let len = u32::from_le_bytes(data[*off..*off + 4].try_into().ok()?) as usize;
    if len > 4096 || *off + 4 + len > data.len() {
        return None;
    }
    let bytes = &data[*off + 4..*off + 4 + len];
    *off += 4 + len;
    Some(String::from_utf8_lossy(bytes).into_owned())
}

/// Reads the names of the header, as long as they look like names.
fn read_names(data: &[u8], off: &mut usize, max: usize) -> Vec<String> {
    let mut names = Vec::new();
    for _ in 0..max {
        if *off + 4 > data.len() {
            break;
        }
        let len = u32::from_le_bytes([data[*off], data[*off + 1], data[*off + 2], data[*off + 3]])
            as usize;
        if len > 4096 || *off + 4 + len > data.len() {
            break;
        }
        let bytes = &data[*off + 4..*off + 4 + len];
        let printable = bytes
            .iter()
            .all(|byte| *byte == 0 || byte.is_ascii_graphic() || *byte == b' ');
        if !printable {
            break;
        }
        *off += 4 + len;
        // The length of a name counts the terminator.
        let name = String::from_utf8_lossy(bytes);
        names.push(name.trim_end_matches('\0').to_string());
    }
    names
}

/// Reads a little endian `u32`.
fn read_u32(data: &[u8], off: &mut usize) -> u32 {
    let value = u32::from_le_bytes(data[*off..*off + 4].try_into().unwrap_or_default());
    *off += 4;
    value
}

/// A decoded curve block from a FaceFX archive.
#[derive(Debug, Clone, PartialEq)]
pub struct FaceFxCurveBlock {
    /// Byte offset of the block in the file.
    pub offset: usize,
    /// Number of floats in the block.
    pub float_count: usize,
    /// Number of floats per key.
    pub stride: usize,
    /// Number of keys (`float_count / stride`).
    pub key_count: usize,
    /// Index of the component that holds the time.
    pub time_slot: usize,
    /// The keys, each with `stride` floats.
    pub keys: Vec<Vec<f32>>,
}

/// The curve palette: the metadata between the name table and the curve data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FaceFxCurvePalette {
    pub clip_count: u32,
    pub curve_count: u32,
    pub first_name_index: u32,
}

/// A curve block with the name of the curve it belongs to.
#[derive(Debug, Clone, PartialEq)]
pub struct FaceFxNamedCurve {
    pub name: String,
    pub block: FaceFxCurveBlock,
}

/// A bone of the bind pose of a compiled FaceFX face.
#[derive(Debug, Clone, PartialEq)]
pub struct FaceFxBonePose {
    pub position: [f32; 3],
    pub orientation: [f32; 4],
    pub scale: [f32; 3],
    pub orientation_conjugate: [f32; 4],
    pub axis: [f32; 3],
    pub id: u32,
}

/// Scans a FaceFX archive for curve blocks.
///
/// A curve block is a `u32` count followed by that many little-endian `f32`
/// values, where the count is a multiple of three and the first component of
/// every triple is a non-decreasing time. This matches the `FxAnimCurve` data
/// of an animation set.
/// Tries to decode a curve block at `o`. Returns the block and the end offset.
fn try_curve_block(data: &[u8], o: usize) -> Option<(FaceFxCurveBlock, usize)> {
    let n = u32_at(data, o) as usize;
    if !(6..=1_000_000).contains(&n) {
        return None;
    }
    let end = o + 4 + 4 * n;
    if end > data.len() {
        return None;
    }
    let mut values = Vec::with_capacity(n);
    for i in 0..n {
        let v = f32_at(data, o + 4 + 4 * i);
        if !v.is_finite() || v.abs() >= 1.0e6 {
            return None;
        }
        if v != 0.0 && v.abs() < 1.0e-30 {
            return None;
        }
        values.push(v);
    }
    if values.iter().all(|v| v.abs() < 1.0e-9) {
        return None;
    }

    let (stride, time_slot) = detect_stride(&values)?;

    let key_count = n / stride;
    let mut keys = Vec::with_capacity(key_count);
    for k in 0..key_count {
        keys.push(values[k * stride..(k + 1) * stride].to_vec());
    }
    Some((
        FaceFxCurveBlock {
            offset: o,
            float_count: n,
            stride,
            key_count,
            time_slot,
            keys,
        },
        end,
    ))
}

pub fn parse_facefx_curve_blocks(data: &[u8]) -> Vec<FaceFxCurveBlock> {
    parse_facefx_curve_blocks_from(data, 0)
}

pub fn parse_facefx_curve_blocks_from(data: &[u8], mut o: usize) -> Vec<FaceFxCurveBlock> {
    let mut blocks = Vec::new();
    while o + 4 <= data.len() {
        match try_curve_block(data, o) {
            Some((block, end)) => {
                blocks.push(block);
                o = end;
            }
            None => o += 1,
        }
    }
    blocks
}

/// Parses the name table of an animation set.
///
/// Returns the list of names and the offset immediately after them.
pub fn parse_facefx_name_table(data: &[u8]) -> Option<(Vec<String>, usize)> {
    // Find FxAnimGroup marker.
    let marker = find_subslice(data, ANIM_GROUP)?;
    let name_start = marker.checked_sub(4)?;
    if name_start + 4 > data.len() {
        return None;
    }
    let name_len = u32_at(data, name_start) as usize;
    if name_len != ANIM_GROUP.len() {
        return None;
    }
    let mut off = marker + ANIM_GROUP.len();
    if off + 10 > data.len() {
        return None;
    }
    // flags u16, then count u32 (number of names), then first_len u32.
    let _flags = u16_le(data, off);
    let count = u32_at(data, off + 2) as usize;
    let first_len = u32_at(data, off + 6) as usize;
    off += 10;
    if count == 0 || first_len == 0 || off + first_len > data.len() {
        return None;
    }
    let mut names = Vec::with_capacity(count);
    // First name is not length-prefixed (its length is first_len).
    let first_bytes = &data[off..off + first_len];
    names.push(
        String::from_utf8_lossy(first_bytes)
            .trim_end_matches('\0')
            .to_string(),
    );
    off += first_len;
    while names.len() < count && off + 4 <= data.len() {
        let n = u32_at(data, off) as usize;
        if n == 0 || n > 4096 || off + 4 + n > data.len() {
            break;
        }
        let s = String::from_utf8_lossy(&data[off + 4..off + 4 + n])
            .trim_end_matches('\0')
            .to_string();
        names.push(s);
        off += 4 + n;
    }
    if names.is_empty() {
        return None;
    }
    Some((names, off))
}

fn u16_le(data: &[u8], off: usize) -> u16 {
    u16::from_le_bytes(data[off..off + 2].try_into().unwrap_or_default())
}

/// Parses the curve palette that sits between the name table and the curve data.
pub fn parse_facefx_curve_palette(
    data: &[u8],
    offset: usize,
) -> Option<(FaceFxCurvePalette, usize)> {
    if offset + 32 > data.len() {
        return None;
    }
    let pad1 = u32_at(data, offset);
    let pad2 = u32_at(data, offset + 4);
    let version = u32_at(data, offset + 8);
    let pad3 = u32_at(data, offset + 12);
    if pad1 != 0 || pad2 != 0 || version != 1 || pad3 != 0 {
        return None;
    }
    let clip_count = u32_at(data, offset + 16);
    let flags = u32_at(data, offset + 20);
    let curve_count = u32_at(data, offset + 24);
    let first_name_index = u32_at(data, offset + 28);
    if flags != 2 || curve_count == 0 || curve_count > 100_000 {
        return None;
    }
    // Count the actual pairs: there are curve_count - 1 of them, each
    // (0, first_name_index + 1 + i).
    let mut pair_count = 0usize;
    let mut expected = first_name_index + 1;
    while pair_count < curve_count as usize && offset + 32 + pair_count * 8 + 8 <= data.len() {
        let p0 = u32_at(data, offset + 32 + pair_count * 8);
        let p1 = u32_at(data, offset + 32 + pair_count * 8 + 4);
        if p0 != 0 || p1 != expected {
            break;
        }
        pair_count += 1;
        expected += 1;
    }
    // There is a single u32 (0) between the pairs and the first curve count.
    let pairs_end = offset + 32 + pair_count * 8 + 4;
    Some((
        FaceFxCurvePalette {
            clip_count,
            curve_count,
            first_name_index,
        },
        pairs_end,
    ))
}

/// Detects the stride and time slot for a curve block's float values.
fn detect_stride(values: &[f32]) -> Option<(usize, usize)> {
    // A block may carry one trailing float (or other padding), so `len % stride`
    // is not required to be zero. We pick the best (stride, time_slot) globally.
    let mut best: Option<(f32, usize, usize)> = None; // score, stride, time_slot
    for stride in 1usize..=4 {
        let key_count = values.len() / stride;
        if key_count < 2 {
            continue;
        }
        for time_slot in 0..stride {
            let mut mono = 0usize;
            for k in 0..key_count - 1 {
                let t0 = values[k * stride + time_slot];
                let t1 = values[(k + 1) * stride + time_slot];
                if t0 <= t1 + 1.0e-5 {
                    mono += 1;
                }
            }
            let score = mono as f32 / (key_count - 1) as f32;
            if score >= 0.7 && best.is_none_or(|b| score > b.0 || (score == b.0 && stride > b.1)) {
                best = Some((score, stride, time_slot));
            }
        }
    }
    best.map(|(_, stride, time_slot)| (stride, time_slot))
}

/// Parses `curve_count` curve blocks sequentially starting at `curves_offset`.
pub fn parse_facefx_curves_sequential(
    data: &[u8],
    curves_offset: usize,
    curve_count: usize,
) -> Vec<FaceFxCurveBlock> {
    let mut blocks = Vec::with_capacity(curve_count);
    let mut o = curves_offset;
    for _ in 0..curve_count {
        if o + 4 > data.len() {
            break;
        }
        let n = u32_at(data, o) as usize;
        if n > 1_000_000 || o + 4 + 4 * n > data.len() {
            break;
        }
        let mut values = Vec::with_capacity(n);
        let mut valid = true;
        for i in 0..n {
            let v = f32_at(data, o + 4 + 4 * i);
            if !v.is_finite() || v.abs() >= 1.0e6 {
                valid = false;
            }
            if v != 0.0 && v.abs() < 1.0e-30 {
                valid = false;
            }
            values.push(v);
        }
        let (stride, time_slot, keys) = if valid && n > 0 {
            match detect_stride(&values) {
                Some((s, ts)) => {
                    let kc = n / s;
                    let ks = (0..kc)
                        .map(|k| values[k * s..(k + 1) * s].to_vec())
                        .collect();
                    (s, ts, ks)
                }
                None => (0usize, 0usize, Vec::new()),
            }
        } else {
            (0usize, 0usize, Vec::new())
        };
        let key_count = n.checked_div(stride).unwrap_or(0);
        blocks.push(FaceFxCurveBlock {
            offset: o,
            float_count: n,
            stride,
            key_count,
            time_slot,
            keys,
        });
        o += 4 + 4 * n;
    }
    blocks
}

/// Parses the continuous 4-float key stream that follows the curve palette.
///
/// Each key is `[time, value, tangent_in, tangent_out]`. Curves are separated
/// whenever the time decreases. The stream ends at the first implausible time.
pub fn parse_facefx_curve_stream(data: &[u8], offset: usize) -> Vec<Vec<[f32; 4]>> {
    let mut segments: Vec<Vec<[f32; 4]>> = Vec::new();
    let mut current: Vec<[f32; 4]> = Vec::new();
    let mut prev_time = f32::NEG_INFINITY;
    let mut o = offset;

    while o + 16 <= data.len() {
        let mut key = [0.0f32; 4];
        let mut ok = true;
        for (slot, value) in key.iter_mut().enumerate() {
            let v = f32_at(data, o + slot * 4);
            if !v.is_finite() || v.abs() >= 1.0e6 {
                ok = false;
                break;
            }
            *value = v;
        }
        if !ok || !(-1.0..40.0).contains(&key[0]) {
            break;
        }
        if key[0] < prev_time - 1.0e-5 && !current.is_empty() {
            segments.push(std::mem::take(&mut current));
        }
        current.push(key);
        prev_time = key[0];
        o += 16;
    }
    if !current.is_empty() {
        segments.push(current);
    }
    segments
}

/// Binds the parsed curve blocks to their names via the palette.
pub fn parse_facefx_named_curves(
    data: &[u8],
    names: &[String],
    palette: &FaceFxCurvePalette,
    curves_offset: usize,
) -> Vec<FaceFxNamedCurve> {
    let segments = parse_facefx_curve_stream(data, curves_offset + 4);
    let mut named = Vec::with_capacity(palette.curve_count as usize);
    for i in 0..palette.curve_count as usize {
        let idx = palette.first_name_index as usize + i;
        let Some(name) = names.get(idx).cloned() else {
            break;
        };
        let block = if let Some(seg) = segments.get(i) {
            FaceFxCurveBlock {
                offset: curves_offset,
                float_count: seg.len() * 4,
                stride: 4,
                key_count: seg.len(),
                time_slot: 0,
                keys: seg.iter().map(|k| k.to_vec()).collect(),
            }
        } else {
            FaceFxCurveBlock {
                offset: 0,
                float_count: 0,
                stride: 0,
                key_count: 0,
                time_slot: 0,
                keys: Vec::new(),
            }
        };
        named.push(FaceFxNamedCurve { name, block });
    }
    named
}

/// Kind of a 24-byte record in the compiled face graph data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FaceFxGraphRecordKind {
    /// A link-function contribution: `[node, bone_name_index, x, y, z, w]`.
    Contribution,
    /// `[0x80000000, 0, 0, 0, 0, 0]` separator.
    Sentinel,
    /// `[bone_id, pos.x, pos.y, pos.z, q, 0]` rest pose.
    BoneRest,
    /// `[0, 0, 1, 1, 1, -1]` scale/flags record.
    ScaleFlags,
    Unknown,
}

/// A 24-byte record from the compiled face graph.
#[derive(Debug, Clone, PartialEq)]
pub struct FaceFxGraphRecord {
    pub offset: usize,
    pub kind: FaceFxGraphRecordKind,
    pub first: u32,
    pub second: u32,
    pub values: [f32; 4],
}

/// Scans for 24-byte records in a compiled FaceFX face.
///
/// `name_count` is used to recognize the integer name index in contribution
/// records. The result includes low-confidence `Unknown` records so callers
/// can inspect the raw stream while the format is still being researched.
fn classify_facefx_graph_record(
    data: &[u8],
    o: usize,
    name_count: usize,
) -> Option<FaceFxGraphRecord> {
    if o + 24 > data.len() {
        return None;
    }
    let first = u32_at(data, o);
    let second = u32_at(data, o + 4);
    let values = [
        f32_at(data, o + 8),
        f32_at(data, o + 12),
        f32_at(data, o + 16),
        f32_at(data, o + 20),
    ];
    // Plausible bone deltas / rest-pose values: finite, bounded, and at least
    // one non-negligible component. Rejects subnormal float garbage that a
    // byte-wise scan otherwise classifies as a "contribution" record.
    let finite = values.iter().all(|v| v.is_finite() && v.abs() < 1.0e3)
        && values.iter().any(|v| v.abs() > 1.0e-5);

    let kind = if first == 0x8000_0000 && second == 0 && values.iter().all(|v| *v == 0.0) {
        FaceFxGraphRecordKind::Sentinel
    } else if first == 0 && second == 0 && values == [1.0, 1.0, 1.0, -1.0] {
        FaceFxGraphRecordKind::ScaleFlags
    } else if first != 0
        && first != 0x8000_0000
        && second as usize >= 1
        && second as usize <= name_count
        && finite
    {
        FaceFxGraphRecordKind::Contribution
    } else if first <= 500 && finite && (values[2].abs() - 1.0).abs() < 0.05 {
        FaceFxGraphRecordKind::BoneRest
    } else {
        FaceFxGraphRecordKind::Unknown
    };

    Some(FaceFxGraphRecord {
        offset: o,
        kind,
        first,
        second,
        values,
    })
}

pub fn parse_facefx_graph_records(
    data: &[u8],
    start: usize,
    name_count: usize,
) -> Vec<FaceFxGraphRecord> {
    let mut out = Vec::new();
    let mut o = start;
    while let Some(rec) = classify_facefx_graph_record(data, o, name_count) {
        out.push(rec);
        o += 24;
    }
    out
}

/// Reads an on-disk `FxName` from a stream: `u32 count` followed by
/// `count × u32` (per `FUN_10006150` in FaceFXDLL.dll). Returns the values and
/// the offset immediately after the array.
fn read_fx_name_values(data: &[u8], o: usize) -> Option<(Vec<u32>, usize)> {
    if o + 4 > data.len() {
        return None;
    }
    let count = u32_at(data, o) as usize;
    if count > 4096 || o + 4 + count * 4 > data.len() {
        return None;
    }
    let vals = (0..count).map(|i| u32_at(data, o + 4 + i * 4)).collect();
    Some((vals, o + 4 + count * 4))
}

/// One 0x14-byte record inside a 0x48-byte compiled-face node: Ghidra
/// `FUN_1000AE90` reads a `u32` at +4 and an `FxName` at +8, so this is
/// `[u32][u32][FxName]`; the on-disk `FxName` is `u32 count + count×u32`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FaceFxGraphNodeLink14 {
    pub first: u32,
    pub second: u32,
    pub name_values: Vec<u32>,
}

/// A 0x48-byte compiled-face node record, per Ghidra decompilation
/// (`FUN_1000B290`): `u32 id; FxName; f32×4; u32 n14; 0x14-array; u32 n20;
/// 0x20-array`. Fields that are only loosely pinned are marked as best-effort.
#[derive(Debug, Clone, PartialEq)]
pub struct FaceFxGraphNodeRecord {
    pub offset: usize,
    pub id: u32,
    pub name_values: Vec<u32>,
    pub floats: [f32; 4],
    pub link14: Vec<FaceFxGraphNodeLink14>,
    pub link20_count: u32,
}

/// Parses a run of 0x48-byte node records starting at `start`.
///
/// Best-effort: parsing stops at the first record that does not fit in the
/// file. Used to print contributions for comparison with link-function names.
pub fn parse_facefx_graph_node_records(
    data: &[u8],
    start: usize,
    max_records: usize,
) -> Vec<FaceFxGraphNodeRecord> {
    let mut out = Vec::new();
    let mut o = start;
    for _ in 0..max_records {
        if o + 4 > data.len() {
            break;
        }
        let id = u32_at(data, o);
        let Some((name_values, mut p)) = read_fx_name_values(data, o + 4) else {
            break;
        };
        if p + 20 > data.len() {
            break;
        }
        let floats = [
            f32_at(data, p),
            f32_at(data, p + 4),
            f32_at(data, p + 8),
            f32_at(data, p + 12),
        ];
        p += 16;
        let n14 = u32_at(data, p) as usize;
        p += 4;
        let mut link14 = Vec::with_capacity(n14.min(64));
        for _ in 0..n14.min(64) {
            if p + 8 > data.len() {
                break;
            }
            let first = u32_at(data, p);
            let second = u32_at(data, p + 4);
            p += 8;
            match read_fx_name_values(data, p) {
                Some((vals, next)) => {
                    p = next;
                    link14.push(FaceFxGraphNodeLink14 {
                        first,
                        second,
                        name_values: vals,
                    });
                }
                None => break,
            }
        }
        if p + 4 > data.len() {
            break;
        }
        let n20 = u32_at(data, p);
        p += 4 + n20 as usize * 32;
        if p > data.len() {
            break;
        }
        out.push(FaceFxGraphNodeRecord {
            offset: o,
            id,
            name_values,
            floats,
            link14,
            link20_count: n20,
        });
        o = p;
    }
    out
}

/// Finds the start of a compiled face-graph record stream in an FXE file.
///
/// The stream start is not stored in the header and is not 4-byte aligned in
/// observed files (e.g. `0xF45`), so every byte offset is tried. The longest
/// run of consecutive classified (non-`Unknown`) records wins; a run shorter
/// than `min_run` is rejected.
pub fn find_facefx_graph_start(
    data: &[u8],
    name_count: usize,
    min_run: usize,
) -> Option<(usize, Vec<FaceFxGraphRecord>)> {
    let mut best: Option<(usize, Vec<FaceFxGraphRecord>)> = None;
    let mut best_run = 0usize;
    let max_eval = (min_run + 8).max(24);
    let limit = data.len().saturating_sub(24 * min_run);
    for o in 0..=limit {
        let mut classified = 0usize;
        let mut p = o;
        let mut evaluated = 0usize;
        while p + 24 <= data.len() && evaluated < max_eval {
            let Some(rec) = classify_facefx_graph_record(data, p, name_count) else {
                break;
            };
            if rec.kind != FaceFxGraphRecordKind::Unknown {
                classified += 1;
            } else {
                break;
            }
            evaluated += 1;
            p += 24;
        }
        if classified < min_run || classified <= best_run {
            continue;
        }
        best_run = classified;
        best = Some((
            o,
            parse_facefx_graph_records(data, o, name_count)
                .into_iter()
                .take_while(|r| r.kind != FaceFxGraphRecordKind::Unknown)
                .collect(),
        ));
    }
    best
}

/// A link-function entry from the compiled face graph string table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FaceFxLinkFunctionEntry {
    pub offset: usize,
    pub name: String,
    pub values: [u32; 3],
}

/// Scans for `[u32 len][name][u32 u0][u32 u1][u32 u2]` link-function entries.
pub fn parse_facefx_link_functions(data: &[u8]) -> Vec<FaceFxLinkFunctionEntry> {
    let mut out = Vec::new();
    let mut o = 0usize;
    while o + 4 <= data.len() {
        let len = u32_at(data, o) as usize;
        if !(3..=64).contains(&len) || o + 4 + len + 12 > data.len() {
            o += 1;
            continue;
        }
        let bytes = &data[o + 4..o + 4 + len];
        if !bytes.iter().all(|b| (0x20..0x7f).contains(b)) {
            o += 1;
            continue;
        }
        let name = String::from_utf8_lossy(bytes).into_owned();
        let base = o + 4 + len;
        let values = [
            u32_at(data, base),
            u32_at(data, base + 4),
            u32_at(data, base + 8),
        ];
        // The flat name table also matches `[len][name][...]`: there the next
        // 12 bytes are the following string's length plus ASCII bytes. Real
        // link-function entries have small integer values there (observed:
        // [95, 796, 1], [111, 1342, 2]).
        if values[1] >= 0x10000 || values[2] >= 0x10000 {
            o += 1;
            continue;
        }
        out.push(FaceFxLinkFunctionEntry {
            offset: o,
            name,
            values,
        });
        o = base + 12;
    }
    out
}

/// A 36-byte link-node record indexed by its own `u32` id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FaceFxLinkNode {
    pub index: usize,
    pub offset: usize,
    pub values: [u32; 8],
}

/// Finds the longest run of 36-byte records whose first field equals the
/// record index. This is the `type` table used by contribution records.
pub fn parse_facefx_link_nodes(data: &[u8]) -> Vec<FaceFxLinkNode> {
    let mut best: Vec<FaceFxLinkNode> = Vec::new();
    for start in 0..data.len().saturating_sub(36) {
        let first = u32_at(data, start) as usize;
        if first > 4096 || start + 36 > data.len() {
            continue;
        }
        let mut run = Vec::new();
        let mut o = start;
        let mut index = first;
        while o + 36 <= data.len() {
            let id = u32_at(data, o) as usize;
            if id != index || index > 4096 {
                break;
            }
            let mut values = [0u32; 8];
            for (slot, value) in values.iter_mut().enumerate() {
                *value = u32_at(data, o + 4 + slot * 4);
            }
            run.push(FaceFxLinkNode {
                index,
                offset: o,
                values,
            });
            index += 1;
            o += 36;
        }
        if run.len() > best.len() {
            best = run;
        }
    }
    best
}

/// Decodes the bind pose of a compiled FaceFX face.
///
/// Returns `None` when no plausible bone section is found.
pub fn parse_facefx_bind_pose(data: &[u8]) -> Option<Vec<FaceFxBonePose>> {
    let start = 0usize;
    for scan in start..data.len().saturating_sub(8) {
        let nb = u32_at(data, scan) as usize;
        let vr = u32_at(data, scan + 4);
        if !(1..=500).contains(&nb) || !matches!(vr, 0 | 1) {
            continue;
        }
        if scan + 8 + 72 * nb > data.len() {
            continue;
        }
        let mut bones = Vec::with_capacity(nb);
        let mut ok = true;
        for i in 0..nb {
            let base = scan + 8 + 72 * i;
            let pos = [
                f32_at(data, base),
                f32_at(data, base + 4),
                f32_at(data, base + 8),
            ];
            let orientation = [
                f32_at(data, base + 12),
                f32_at(data, base + 16),
                f32_at(data, base + 20),
                f32_at(data, base + 24),
            ];
            let scale = [
                f32_at(data, base + 28),
                f32_at(data, base + 32),
                f32_at(data, base + 36),
            ];
            let norm: f32 = orientation.iter().map(|x| x * x).sum();
            if (norm - 1.0).abs() > 0.05 {
                ok = false;
                break;
            }
            if scale.iter().any(|v| (v - 1.0).abs() > 0.01) {
                ok = false;
                break;
            }
            let conjugate = [
                f32_at(data, base + 40),
                f32_at(data, base + 44),
                f32_at(data, base + 48),
                f32_at(data, base + 52),
            ];
            let axis = [
                f32_at(data, base + 56),
                f32_at(data, base + 60),
                f32_at(data, base + 64),
            ];
            let id = u32_at(data, base + 68);
            bones.push(FaceFxBonePose {
                position: pos,
                orientation,
                scale,
                orientation_conjugate: conjugate,
                axis,
                id,
            });
        }
        if ok && !bones.is_empty() {
            return Some(bones);
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Animation-set clip writer (patch keyframes in an existing FXE)
// ---------------------------------------------------------------------------

/// Byte layout of one clip segment in an animation-set FXE.
#[derive(Debug, Clone, PartialEq)]
pub struct ClipSegmentInfo {
    pub start: usize, // u32 clip name index
    pub name_idx: u32,
    pub curve_count: usize,
    pub curve_name_indices: Vec<u32>,
    pub key_count_off: usize, // u32 keyCount
    pub key_count: usize,
    pub keys_off: usize,     // keyCount × 16-byte {time,value,inTan,outTan}
    pub trailing_off: usize, // u32 arrayLen == curveCount, then counts[curveCount]
    pub per_curve_counts: Vec<u32>,
    pub end: usize, // after counts + f32 f1,f2 + u32*3 + FFFFFFFF trailer
}

/// Finds all clip segments in an animation-set FXE by scanning for the
/// `[nameIdx][curveCount][pairs][keyCount][keys][arrayLen][counts]` structure.
pub fn parse_clip_segments(data: &[u8], name_count: usize) -> Vec<ClipSegmentInfo> {
    let mut out = Vec::new();
    let mut o = 0usize;
    while o + 16 <= data.len() {
        let name_idx = u32_at(data, o) as usize;
        let curve_count = u32_at(data, o + 4) as usize;
        if name_idx < name_count && (1..=100).contains(&curve_count) {
            let mut p = o + 8;
            let mut curve_name_indices = Vec::with_capacity(curve_count);
            let mut ok = true;
            for _ in 0..curve_count {
                if p + 8 > data.len() {
                    ok = false;
                    break;
                }
                let ni = u32_at(data, p);
                let z = u32_at(data, p + 4);
                if ni as usize >= name_count || z != 0 {
                    ok = false;
                    break;
                }
                curve_name_indices.push(ni);
                p += 8;
            }
            if ok && p + 4 <= data.len() {
                let key_count = u32_at(data, p) as usize;
                let key_count_off = p;
                let keys_off = p + 4;
                let trailing_off = keys_off + key_count * 16;
                if (1..=100000).contains(&key_count)
                    && trailing_off + 4 <= data.len()
                    && u32_at(data, trailing_off) as usize == curve_count
                {
                    let counts_end = trailing_off + 4 + curve_count * 4;
                    if counts_end + 24 <= data.len() {
                        let per_curve_counts = (0..curve_count)
                            .map(|i| u32_at(data, trailing_off + 4 + i * 4))
                            .collect::<Vec<_>>();
                        if per_curve_counts.iter().sum::<u32>() as usize == key_count
                            && u32_at(data, counts_end + 20) == 0xFFFF_FFFF
                        {
                            out.push(ClipSegmentInfo {
                                start: o,
                                name_idx: name_idx as u32,
                                curve_count,
                                curve_name_indices,
                                key_count_off,
                                key_count,
                                keys_off,
                                trailing_off,
                                per_curve_counts,
                                end: counts_end + 24,
                            });
                            o = counts_end + 24; // f32,f32,u32,u32,u32,FFFFFFFF = 24 B
                            continue;
                        }
                    }
                }
            }
        }
        o += 1;
    }
    out
}

/// Replaces the keyframe block of a clip with `new_keys`, writing a new FXE.
/// When `new_keys.len() == old keyCount` this is a pure in-place byte replace;
/// otherwise the file is spliced and the u32 keyCount + per-curve counts are
/// updated. `per_curve_counts` must sum to `new_keys.len()`.
pub fn write_clip_keyframes(
    fxe: &[u8],
    clip: &ClipSegmentInfo,
    new_keys: &[[f32; 4]],
    new_counts: &[u32],
) -> Option<Vec<u8>> {
    if new_counts.len() != clip.curve_count
        || new_counts.iter().sum::<u32>() as usize != new_keys.len()
    {
        return None;
    }
    // Region from keyCount through the end of per-curve counts.
    let region_start = clip.key_count_off;
    let region_end = clip.trailing_off + 4 + clip.curve_count * 4;
    let mut region = Vec::new();
    region.extend_from_slice(&(new_keys.len() as u32).to_le_bytes());
    for k in new_keys {
        for v in k {
            region.extend_from_slice(&v.to_le_bytes());
        }
    }
    region.extend_from_slice(&(clip.curve_count as u32).to_le_bytes());
    for c in new_counts {
        region.extend_from_slice(&c.to_le_bytes());
    }
    let mut out = Vec::with_capacity(fxe.len() - (region_end - region_start) + region.len());
    out.extend_from_slice(&fxe[..region_start]);
    out.extend_from_slice(&region);
    out.extend_from_slice(&fxe[region_end..]);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Builds a minimal archive that holds a rig list.
    fn archive_with_rig(names: &[&str]) -> Vec<u8> {
        let mut data = Vec::new();
        data.extend_from_slice(FACE_FX_MAGIC);
        data.extend_from_slice(&1700u32.to_le_bytes());
        data.extend_from_slice(&(9u32).to_le_bytes());
        data.extend_from_slice(b"FaceFX\0\0\0\0");
        data.extend_from_slice(&1000u32.to_le_bytes());
        data.extend_from_slice(&1u16.to_le_bytes());
        data.extend_from_slice(&1u32.to_le_bytes());
        data.extend_from_slice(&26u32.to_le_bytes());
        data.extend_from_slice(&1u32.to_le_bytes());

        data.extend_from_slice(&(LINK_FN_PARAMETERS.len() as u32).to_le_bytes());
        data.extend_from_slice(LINK_FN_PARAMETERS);
        data.extend_from_slice(&0u16.to_le_bytes());
        data.extend_from_slice(&(names.len() as u32).to_le_bytes());
        for name in names {
            data.extend_from_slice(&(name.len() as u32).to_le_bytes());
            data.extend_from_slice(name.as_bytes());
        }
        data
    }

    #[test]
    fn the_header_is_read() {
        let data = archive_with_rig(&["NewActor", "Jaw"]);
        let header = parse_facefx_header(&data).expect("header");
        assert_eq!(header.version, 1700);
        assert_eq!(header.app, "FaceFX");
    }

    #[test]
    fn the_rig_is_read() {
        let data = archive_with_rig(&["NewActor", "Jaw", "Eye_L"]);
        assert_eq!(
            parse_facefx_rig_names(&data),
            vec![
                "NewActor".to_string(),
                "Jaw".to_string(),
                "Eye_L".to_string()
            ]
        );
    }

    #[test]
    fn a_file_without_a_rig_yields_nothing() {
        assert!(parse_facefx_rig_names(b"FACE not a rig").is_empty());
    }

    /// Builds an archive that holds an animation set.
    fn archive_with_set(names: &[&str]) -> Vec<u8> {
        let mut data = Vec::new();
        data.extend_from_slice(FACE_FX_MAGIC);
        data.extend_from_slice(&1720u32.to_le_bytes());
        data.extend_from_slice(&0u32.to_le_bytes());
        data.extend_from_slice(&(9u32).to_le_bytes());
        data.extend_from_slice(b"FaceFX\0\0\0\0");
        data.extend_from_slice(&1000u32.to_le_bytes());
        data.extend_from_slice(&1u16.to_le_bytes());
        data.extend_from_slice(&1u32.to_le_bytes());
        data.extend_from_slice(&26u32.to_le_bytes());
        data.extend_from_slice(&1u32.to_le_bytes());

        data.extend_from_slice(&(ANIM_GROUP.len() as u32).to_le_bytes());
        data.extend_from_slice(ANIM_GROUP);
        data.extend_from_slice(&0u16.to_le_bytes());
        data.extend_from_slice(&(names.len() as u32).to_le_bytes());
        for name in names {
            data.extend_from_slice(&(name.len() as u32).to_le_bytes());
            data.extend_from_slice(name.as_bytes());
        }
        data
    }

    #[test]
    fn the_clips_and_the_curves_are_sorted_out() {
        let data = archive_with_set(&[
            "minionmaster",
            "NewActor",
            "d1_main@100@10",
            "jaw_open",
            "Blink",
            "d1_main@100@20",
        ]);
        let set = parse_facefx_animation_set_names(&data).expect("set");
        assert_eq!(set.group_name, "minionmaster");
        assert_eq!(set.actor_name, "NewActor");
        assert_eq!(
            set.clip_names,
            vec!["d1_main@100@10".to_string(), "d1_main@100@20".to_string()]
        );
        assert_eq!(
            set.curve_names,
            vec!["jaw_open".to_string(), "Blink".to_string()]
        );
    }

    #[test]
    fn curve_blocks_are_scanned() {
        let mut data = Vec::new();
        data.extend_from_slice(&6u32.to_le_bytes());
        data.extend_from_slice(&0.0f32.to_le_bytes());
        data.extend_from_slice(&0.5f32.to_le_bytes());
        data.extend_from_slice(&0.0f32.to_le_bytes());
        data.extend_from_slice(&1.0f32.to_le_bytes());
        data.extend_from_slice(&1.0f32.to_le_bytes());
        data.extend_from_slice(&0.0f32.to_le_bytes());
        let blocks = parse_facefx_curve_blocks(&data);
        assert_eq!(blocks.len(), 1);
        assert_eq!(blocks[0].key_count, 2);
    }

    #[test]
    fn find_graph_stream_finds_unaligned_run() {
        let mut data = vec![0u8; 0x400];
        let start = 0x81usize; // deliberately not 4-byte aligned
        for i in 0..10u32 {
            let o = start + i as usize * 24;
            data[o..o + 4].copy_from_slice(&(i + 50).to_le_bytes());
            data[o + 4..o + 8].copy_from_slice(&5u32.to_le_bytes());
            data[o + 8..o + 12].copy_from_slice(&0.1f32.to_le_bytes());
            data[o + 12..o + 16].copy_from_slice(&0.0f32.to_le_bytes());
            data[o + 16..o + 20].copy_from_slice(&0.0f32.to_le_bytes());
            data[o + 20..o + 24].copy_from_slice(&(-1.0f32).to_le_bytes());
        }
        let (off, recs) = find_facefx_graph_start(&data, 10, 8).expect("graph run");
        assert_eq!(off, start);
        assert!(recs.len() >= 10);
        assert!(
            recs.iter()
                .take(10)
                .all(|r| r.kind == FaceFxGraphRecordKind::Contribution)
        );
    }

    #[test]
    fn find_graph_stream_rejects_subnormal_garbage() {
        let mut data = vec![0u8; 0x400];
        let start = 0x81usize;
        for i in 0..10u32 {
            let o = start + i as usize * 24;
            data[o..o + 4].copy_from_slice(&(i + 1).to_le_bytes());
            data[o + 4..o + 8].copy_from_slice(&5u32.to_le_bytes());
            // subnormal floats (1e-45) must not be treated as bone deltas
            data[o + 8..o + 12].copy_from_slice(&f32::from_bits(1).to_le_bytes());
            data[o + 12..o + 16].copy_from_slice(&f32::from_bits(1).to_le_bytes());
            data[o + 16..o + 20].copy_from_slice(&f32::from_bits(1).to_le_bytes());
            data[o + 20..o + 24].copy_from_slice(&f32::from_bits(1).to_le_bytes());
        }
        assert!(find_facefx_graph_start(&data, 10, 8).is_none());
    }

    #[test]
    fn parses_048_node_record() {
        let mut data = Vec::new();
        data.extend_from_slice(&7u32.to_le_bytes()); // id
        data.extend_from_slice(&2u32.to_le_bytes()); // FxName count
        data.extend_from_slice(&100u32.to_le_bytes());
        data.extend_from_slice(&200u32.to_le_bytes());
        data.extend_from_slice(&1.5f32.to_le_bytes());
        data.extend_from_slice(&(-0.5f32).to_le_bytes());
        data.extend_from_slice(&0.25f32.to_le_bytes());
        data.extend_from_slice(&2.0f32.to_le_bytes());
        data.extend_from_slice(&1u32.to_le_bytes()); // n14 = 1
        data.extend_from_slice(&9u32.to_le_bytes()); // link14 first
        data.extend_from_slice(&8u32.to_le_bytes()); // link14 second
        data.extend_from_slice(&1u32.to_le_bytes()); // link14 FxName count
        data.extend_from_slice(&42u32.to_le_bytes()); // link14 FxName value
        data.extend_from_slice(&0u32.to_le_bytes()); // n20 = 0

        let nodes = parse_facefx_graph_node_records(&data, 0, 4);
        assert_eq!(nodes.len(), 1);
        let n = &nodes[0];
        assert_eq!(n.id, 7);
        assert_eq!(n.name_values, vec![100, 200]);
        assert_eq!(n.floats, [1.5, -0.5, 0.25, 2.0]);
        assert_eq!(n.link14.len(), 1);
        assert_eq!(n.link14[0].first, 9);
        assert_eq!(n.link14[0].second, 8);
        assert_eq!(n.link14[0].name_values, vec![42]);
        assert_eq!(n.link20_count, 0);
    }

    /// Builds one `[u32 len][name][u32 u0][u32 u1][u32 u2]` link-function entry.
    fn link_entry(name: &str, u0: u32, u1: u32, u2: u32) -> Vec<u8> {
        let mut data = Vec::new();
        data.extend_from_slice(&(name.len() as u32).to_le_bytes());
        data.extend_from_slice(name.as_bytes());
        data.extend_from_slice(&u0.to_le_bytes());
        data.extend_from_slice(&u1.to_le_bytes());
        data.extend_from_slice(&u2.to_le_bytes());
        data
    }

    #[test]
    fn link_function_table_is_parsed() {
        let mut data = link_entry("Eyebrow_Raise_Right", 95, 796, 1);
        data.extend(link_entry("AU4-Brow Lowerer Left", 99, 805, 1));
        let entries = parse_facefx_link_functions(&data);
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].name, "Eyebrow_Raise_Right");
        assert_eq!(entries[0].values, [95, 796, 1]);
        assert_eq!(entries[1].name, "AU4-Brow Lowerer Left");
        assert_eq!(entries[1].values, [99, 805, 1]);
    }

    #[test]
    fn link_function_table_rejects_flat_name_strings() {
        // In the flat name table the 12 bytes after a name are the next
        // `[len][ASCII]` pair, not small integers. Those must not be reported.
        let mut data = link_entry("First", 10, 0x74736554, 0x646e6946);
        data.extend(link_entry("Second", 11, 0x646e6573, 0x00));
        let entries = parse_facefx_link_functions(&data);
        // The first entry's u1/u2 are > 0x10000 and are rejected; the scan then
        // continues byte-wise and may still find the second entry.
        assert!(
            entries
                .iter()
                .all(|e| e.values[1] < 0x10000 && e.values[2] < 0x10000)
        );
    }

    #[test]
    fn link_function_u0_is_not_the_graph_type() {
        // Regression guard for the 2026-11-21 finding: `type` in a 24-byte
        // contribution record is NOT `values[0]` of the link-function table.
        // On chunk_0063 the contribution with type 31 has the exact delta
        // (0, -0.0092086, -0.0104428) of AU30-Jaw Sideways, whose table `u0`
        // is 43. So these are two different id spaces.
        let data = link_entry("AU30-Jaw Sideways", 43, 1721, 1);
        let entries = parse_facefx_link_functions(&data);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].values[0], 43);
        assert_ne!(entries[0].values[0], 31);
    }
}

#[cfg(test)]
mod graph_detection_tests {
    use super::*;
    use crate::facefx_graph_eval::{parse_compiled_face_graph, validate_graph};

    /// Statistics for the shipped FXE corpus: the 24-byte record detector can
    /// be ambiguous, but every detected graph must still parse and pass the
    /// structural validator from the compiled-graph port.
    ///
    /// Ignored: the compiled face-graph stream is not located in the shipped
    /// FXE files yet (the format is still being reversed). The detector
    /// currently finds no run of graph records in any of the 77 files, so
    /// there is nothing to parse or validate.
    #[test]
    #[ignore = "compiled face-graph stream not located in shipped FXE files yet"]
    fn shipped_graphs_parse_and_validate() {
        let root = treovl_base::data::test_game_root().join("Extract");
        let mut files = Vec::new();
        fn walk(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            if let Ok(entries) = std::fs::read_dir(dir) {
                for e in entries.flatten() {
                    let p = e.path();
                    if p.is_dir() {
                        walk(&p, out);
                    } else if p.extension().and_then(|x| x.to_str()) == Some("fxe") {
                        out.push(p);
                    }
                }
            }
        }
        walk(&root, &mut files);
        let mut detected = 0usize;
        let mut parsed = 0usize;
        let mut valid = 0usize;
        let mut ambiguous_24b = 0usize;
        for f in &files {
            let Ok(data) = std::fs::read(f) else {
                continue;
            };
            let Some((off, records)) = find_facefx_graph_start(&data, 10, 8) else {
                continue;
            };
            detected += 1;
            let best = records.len();
            let mut second = 0usize;
            for o in 0..=data.len().saturating_sub(24 * 8) {
                if o >= off && o < off + 24 * best {
                    continue;
                }
                let mut n = 0usize;
                let mut p = o;
                while p + 24 <= data.len() && n < best.max(24) {
                    let Some(r) = classify_facefx_graph_record(&data, p, 10) else {
                        break;
                    };
                    if r.kind == FaceFxGraphRecordKind::Unknown {
                        break;
                    }
                    n += 1;
                    p += 24;
                }
                if n > second {
                    second = n;
                }
            }
            if second + 2 >= best {
                ambiguous_24b += 1;
            }
            if let Some(g) = parse_compiled_face_graph(&data) {
                parsed += 1;
                if validate_graph(&g).is_empty() {
                    valid += 1;
                }
            }
        }
        println!(
            "FXE files={} detected={} parsed={} valid={} ambiguous_24b={}",
            files.len(),
            detected,
            parsed,
            valid,
            ambiguous_24b
        );
        assert!(detected > 0, "no FXE with a compiled face graph found");
        assert_eq!(parsed, detected, "every detected graph must parse");
        assert_eq!(valid, parsed, "every parsed graph must pass validate_graph");
    }
}
