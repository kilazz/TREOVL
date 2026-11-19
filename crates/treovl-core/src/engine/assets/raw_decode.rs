//! Structural normalization of raw property blobs kept in JSON.
//!
//! This module is deliberately **not** a semantic decoder. It classifies a blob
//! into one of a small number of structural kinds, preserves the original bytes
//! and refuses to guess where it has insufficient information:
//!
//! * `byte`    - a single byte.
//! * `scalar`  - exactly four bytes; reported as both `u32` and `f32`.
//! * `ascii`   - printable ASCII, optionally length-prefixed.
//! * `tlv`     - a strict TLV container whose children also decode cleanly.
//! * `words`   - a multiple-of-four sequence of 32-bit words.
//! * `unknown` - anything else. `trailing_bytes` explains what was left over.
//!
//! TLV validation is intentionally conservative: a container is only accepted
//! when its declared child count matches, every child stays in bounds, the
//! children consume the whole payload, no child has `id == 0`, and no child
//! decodes to `unknown` or to `words` with trailing bytes. That last rule is
//! what keeps the 113-byte `id 7` block (which merely *looks* like TLV) from
//! being reported as one.

use serde::{Deserialize, Serialize};

use crate::engine::format::{extract_slices_from_table, parse_raw_container_table};

const MAX_VALUES: usize = 64;
const MAX_NESTED: usize = 64;
const MAX_DEPTH: usize = 4;

type TlvElements = Vec<(u32, Vec<u8>)>;

// ---------------------------------------------------------------------------
// Public data model
// ---------------------------------------------------------------------------

#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct DecodedScalar {
    pub u32: u32,
    pub f32: f32,
    /// `ambiguous` unless a caller supplies field context.
    pub preferred: String,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct DecodedWord {
    pub offset: usize,
    pub hex: String,
    pub u32: u32,
    pub f32: f32,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct DecodedAsciiString {
    pub offset: usize,
    pub hex: String,
    pub text: String,
}

/// Shallow reference to a nested element, without the decoded subtree.
///
/// The full tree lives in [`DecodedRaw::elements`]; `nested` is only a flat
/// `(id, size)` index so consumers can cheaply list children without forcing
/// JSON serialization to duplicate the entire subtree at every level.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct NestedRef {
    pub id: u32,
    pub size: usize,
}

/// Mechanical 32-bit reinterpretation of the raw bytes.
///
/// Only meaningful for blobs that were *not* classified as TLV. The field is
/// kept for compatibility with older JSON consumers but should be treated as a
/// debugging aid, not as game data.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct DecodedMechanical {
    pub u32s: Vec<u32>,
    pub f32s: Vec<f32>,
    pub words: Vec<DecodedWord>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
#[serde(default)]
pub struct DecodedRawElement {
    pub id: u32,
    pub size: usize,
    /// Raw bytes of this element, uppercase hex.
    pub data_hex: String,
    /// Set when the element payload decodes to `ascii`.
    pub text: Option<String>,
    pub decoded: Box<DecodedRaw>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
#[serde(default)]
pub struct DecodedRaw {
    /// `byte`, `scalar`, `ascii`, `tlv`, `words` or `unknown`.
    pub kind: String,
    pub byte_len: usize,
    pub raw_hex: String,
    pub byte: Option<u8>,
    pub scalar: Option<DecodedScalar>,
    pub ascii: Option<String>,

    /// Present only when `kind == "tlv"`.
    pub tlv_count: Option<u8>,
    /// Present only when `kind == "tlv"`.
    pub tlv_valid: Option<bool>,

    /// Set when the input was not consumed cleanly (non-multiple-of-4 tail,
    /// a `words` blob with a leftover tail, etc.).
    pub trailing_bytes: Option<String>,
    /// Set when `MAX_VALUES`, `MAX_NESTED` or `MAX_DEPTH` clipped the result.
    pub truncated: bool,

    pub elements: Vec<DecodedRawElement>,
    /// Flat list of `(id, size)`; no recursive payload.
    pub nested: Vec<NestedRef>,
    pub ascii_strings: Vec<DecodedAsciiString>,

    /// Mechanical words; empty for TLV blobs.
    pub mechanical: DecodedMechanical,

    // ----- compatibility aliases (mirror `mechanical`) -----
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub u32s: Vec<u32>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub f32s: Vec<f32>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub strings: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub words: Vec<DecodedWord>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct DecodedHexValue {
    pub value: u32,
    pub set_bits: Vec<u32>,
    /// `direct` or `little-endian bytes`.
    pub byte_order: String,
}

// ---------------------------------------------------------------------------
// Hex flag helpers
// ---------------------------------------------------------------------------

pub fn decode_hex_u32(text: &str) -> Option<u32> {
    let clean = text
        .trim()
        .trim_start_matches("0x")
        .trim_start_matches("0X");
    u32::from_str_radix(clean, 16).ok()
}

fn flags_from_value(value: u32, byte_order: &str) -> DecodedHexValue {
    let set_bits = (0..32)
        .filter(|bit| value & (1u32 << bit) != 0)
        .map(|bit| bit as u32)
        .collect();
    DecodedHexValue {
        value,
        set_bits,
        byte_order: byte_order.to_string(),
    }
}

pub fn decode_hex_flags(text: &str) -> Option<DecodedHexValue> {
    let value = decode_hex_u32(text)?;
    Some(flags_from_value(value, "direct"))
}

pub fn decode_hex_flags_bytes(text: &str) -> Option<DecodedHexValue> {
    let bytes = hex::decode(text.trim()).ok()?;
    if bytes.len() != 4 {
        return None;
    }
    let value = u32::from_le_bytes(bytes.try_into().ok()?);
    Some(flags_from_value(value, "little-endian bytes"))
}

// ---------------------------------------------------------------------------
// Public entry points
// ---------------------------------------------------------------------------

#[derive(Debug)]
pub struct DecodeHexError(pub hex::FromHexError);

impl std::fmt::Display for DecodeHexError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "invalid hex: {}", self.0)
    }
}

impl std::error::Error for DecodeHexError {}

/// Decodes a hex string. Returns an error if the input is not valid hex;
/// silently converting to an empty buffer would hide corruption.
pub fn decode_raw_hex(hex: &str) -> Result<DecodedRaw, DecodeHexError> {
    let bytes = hex::decode(hex.trim()).map_err(DecodeHexError)?;
    Ok(decode_raw_bytes(&bytes))
}

pub fn decode_raw_bytes(bytes: &[u8]) -> DecodedRaw {
    decode_raw_bytes_inner(bytes, 0)
}

/// Decodes and, for the top-level scalar only, overrides `preferred`.
///
/// We do not recurse: `preferred` is field-level context that the caller has
/// no way to apply to nested payloads without a schema.
pub fn decode_raw_bytes_with_preference(bytes: &[u8], preferred: &str) -> DecodedRaw {
    let mut decoded = decode_raw_bytes(bytes);
    if let Some(scalar) = decoded.scalar.as_mut() {
        scalar.preferred = preferred.to_string();
    }
    decoded
}

// ---------------------------------------------------------------------------
// Core
// ---------------------------------------------------------------------------

fn decode_raw_bytes_inner(bytes: &[u8], depth: usize) -> DecodedRaw {
    let word_list = words(bytes);
    let ascii_list = ascii_strings(bytes);
    let prefixed_ascii = length_prefixed_ascii(bytes);

    let whole_ascii = prefixed_ascii.is_some() || is_pure_ascii(bytes, &ascii_list);

    let mut elements: Vec<DecodedRawElement> = Vec::new();
    let mut truncated = false;
    let mut tlv_count: Option<u8> = None;

    if bytes.len() != 4 && depth < MAX_DEPTH {
        if let Some((count, list)) = strict_tlv(bytes) {
            let mut accepts = true;
            for (id, data) in list.iter() {
                if elements.len() >= MAX_NESTED {
                    // Declared count exceeded our child budget; keep what we
                    // have and flag truncation. Do not treat this as a
                    // structural failure of the TLV itself.
                    truncated = true;
                    break;
                }
                let child = decode_raw_bytes_inner(data, depth + 1);
                if !semantically_plausible_child(*id, &child) {
                    accepts = false;
                    break;
                }
                elements.push(DecodedRawElement {
                    id: *id,
                    size: data.len(),
                    data_hex: hex::encode_upper(data),
                    text: child.ascii.clone(),
                    decoded: Box::new(child),
                });
            }
            if accepts && !elements.is_empty() {
                tlv_count = Some(count);
            } else {
                elements.clear();
                truncated = false;
            }
        }
    } else if depth >= MAX_DEPTH && bytes.len() > 4 && strict_tlv(bytes).is_some() {
        // We cannot recurse further; flag so the caller knows a deeper
        // structure was clipped.
        truncated = true;
    }

    let tlv_active = tlv_count.is_some();

    // For TLV blobs, mechanical words are pure noise: suppress them so the
    // output cannot be mistaken for game data.
    let mechanical = if tlv_active || whole_ascii {
        DecodedMechanical::default()
    } else {
        DecodedMechanical {
            u32s: word_list.iter().map(|w| w.u32).collect(),
            f32s: word_list.iter().map(|w| w.f32).collect(),
            words: word_list.clone(),
        }
    };

    // A length-prefixed ASCII payload consumes the whole blob by definition,
    // even when its byte length is not a multiple of four. Only report a
    // trailing fragment for genuine word-stream blobs.
    let rem = bytes.len() % 4;
    let trailing_bytes = if !tlv_active && prefixed_ascii.is_none() && bytes.len() > 1 && rem != 0 {
        Some(hex::encode_upper(&bytes[bytes.len() - rem..]))
    } else {
        None
    };

    if !tlv_active && bytes.len() > MAX_VALUES * 4 {
        truncated = true;
    }

    let is_words_clean = !word_list.is_empty() && rem == 0 && !tlv_active;

    let kind = if bytes.is_empty() {
        "unknown"
    } else if bytes.len() == 1 {
        "byte"
    } else if bytes.len() == 4 {
        "scalar"
    } else if whole_ascii {
        "ascii"
    } else if tlv_active {
        "tlv"
    } else if is_words_clean {
        "words"
    } else {
        "unknown"
    };

    let byte = (bytes.len() == 1).then(|| bytes[0]);
    let scalar = (bytes.len() == 4).then(|| DecodedScalar {
        u32: word_list[0].u32,
        f32: word_list[0].f32,
        preferred: "ambiguous".to_string(),
    });
    let ascii = if kind == "ascii" {
        prefixed_ascii.or_else(|| ascii_list.first().map(|s| s.text.clone()))
    } else {
        None
    };

    let strings: Vec<String> = ascii_list.iter().map(|s| s.text.clone()).collect();
    let nested: Vec<NestedRef> = elements
        .iter()
        .map(|e| NestedRef {
            id: e.id,
            size: e.size,
        })
        .collect();

    DecodedRaw {
        kind: kind.to_string(),
        byte_len: bytes.len(),
        raw_hex: hex::encode_upper(bytes),
        byte,
        scalar,
        ascii,
        tlv_count,
        tlv_valid: tlv_active.then_some(true),
        trailing_bytes,
        truncated,
        elements,
        nested,
        ascii_strings: ascii_list,
        mechanical: mechanical.clone(),
        u32s: mechanical.u32s,
        f32s: mechanical.f32s,
        strings,
        words: mechanical.words,
    }
}

/// A child is plausible iff it decodes to something concrete.
///
/// * `id == 0` is rejected; Overlord II containers do not use it, and its
///   presence is the strongest single signal that a `count` byte was not a
///   real TLV header (see the 113-byte `id 7` block).
/// * `unknown` means the payload does not fit any known shape.
/// * `words` with a leftover tail means the length is not a clean multiple of
///   four, which is exactly the shape of the `id 7` false positive.
fn semantically_plausible_child(id: u32, child: &DecodedRaw) -> bool {
    if id == 0 {
        return false;
    }
    match child.kind.as_str() {
        "unknown" => false,
        "words" => child.trailing_bytes.is_none(),
        _ => true,
    }
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn words(bytes: &[u8]) -> Vec<DecodedWord> {
    let mut out = Vec::new();
    let width = 4;
    for (index, chunk) in bytes.chunks_exact(width).take(MAX_VALUES).enumerate() {
        let u = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        out.push(DecodedWord {
            offset: index * width,
            hex: hex::encode_upper(chunk),
            u32: u,
            f32: f32::from_bits(u),
        });
    }
    out
}

fn is_pure_ascii(bytes: &[u8], ascii_list: &[DecodedAsciiString]) -> bool {
    if bytes.len() < 3 || ascii_list.len() != 1 {
        return false;
    }
    let n = ascii_list[0].text.len();
    n == bytes.len() || (n + 1 == bytes.len() && bytes.last() == Some(&0))
}

fn length_prefixed_ascii(bytes: &[u8]) -> Option<String> {
    if bytes.len() < 5 {
        return None;
    }
    let len = u32::from_le_bytes(bytes[0..4].try_into().ok()?) as usize;
    // Exact-length match only; nested payloads in Overlord II are typically
    // a single prefix + string with nothing after it.
    if len + 4 != bytes.len() {
        return None;
    }
    let rest = &bytes[4..];
    if !rest.iter().all(|b| *b == 0 || (0x20..=0x7e).contains(b)) {
        return None;
    }
    let text = String::from_utf8_lossy(rest)
        .trim_end_matches(char::from(0))
        .to_string();
    (!text.is_empty()).then_some(text)
}

fn ascii_strings(bytes: &[u8]) -> Vec<DecodedAsciiString> {
    let mut out = Vec::new();
    let mut start: Option<usize> = None;
    for (i, &b) in bytes.iter().enumerate() {
        let ok = b.is_ascii_alphanumeric()
            || matches!(
                b,
                b' ' | b'_'
                    | b'\\'
                    | b'['
                    | b']'
                    | b'('
                    | b')'
                    | b'.'
                    | b'-'
                    | b'+'
                    | b':'
                    | b','
                    | b'/'
                    | b'\''
            );
        if ok {
            start.get_or_insert(i);
        } else if let Some(s) = start.take()
            && i - s >= 3
        {
            push_ascii(&mut out, bytes, s, i);
        }
    }
    if let Some(s) = start
        && bytes.len() - s >= 3
    {
        push_ascii(&mut out, bytes, s, bytes.len());
    }
    out
}

fn push_ascii(out: &mut Vec<DecodedAsciiString>, bytes: &[u8], start: usize, end: usize) {
    let slice = &bytes[start..end];
    out.push(DecodedAsciiString {
        offset: start,
        hex: hex::encode_upper(slice),
        text: String::from_utf8_lossy(slice).into_owned(),
    });
}

/// Strict TLV validation.
///
/// Returns `None` unless the declared child count matches the table, every
/// child stays in bounds, and the children consume the entire payload.
fn strict_tlv(bytes: &[u8]) -> Option<(u8, TlvElements)> {
    let table = parse_raw_container_table(bytes, 0, true).ok()?;

    let declared = if table.has_magic {
        let control = *bytes.get(3)?;
        let base = (control & 0x7F) as usize;
        if (control & 0x80) != 0 {
            base + u32::from_le_bytes(bytes.get(4..8)?.try_into().ok()?) as usize
        } else {
            base
        }
    } else {
        let control = *bytes.first()?;
        let base = (control & 0x7F) as usize;
        if (control & 0x80) != 0 {
            base + u32::from_le_bytes(bytes.get(1..5)?.try_into().ok()?) as usize
        } else {
            base
        }
    };

    if declared == 0 || declared != table.entries.len() || declared > u8::MAX as usize {
        return None;
    }

    // Every element must start exactly where the previous one ended. A gap
    // before the first offset or between offsets means the control byte was
    // not a real TLV header (e.g. `01 02 03 04 05 06 07`).
    let payload_len = bytes.len().checked_sub(table.data_start)?;
    let mut expected_offset = 0usize;
    for (i, entry) in table.entries.iter().enumerate() {
        if entry.offset != expected_offset {
            return None;
        }
        let end = if i + 1 < table.entries.len() {
            table.entries[i + 1].offset
        } else {
            payload_len
        };
        if end <= entry.offset || end > payload_len {
            return None;
        }
        expected_offset = end;
    }

    let slices = extract_slices_from_table(bytes, &table);
    if slices.len() != declared || slices.iter().any(|(_, _, slice)| slice.is_empty()) {
        return None;
    }

    Some((
        declared as u8,
        slices
            .into_iter()
            .map(|(id, _, data)| (id, data.to_vec()))
            .collect(),
    ))
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scalars_are_ambiguous() {
        let d = decode_raw_hex("00000040").expect("decode");
        assert_eq!(d.kind, "scalar");
        let s = d.scalar.expect("scalar");
        assert_eq!(s.u32, 0x4000_0000);
        assert_eq!(s.f32, 2.0);
        assert_eq!(s.preferred, "ambiguous");
        assert_eq!(d.tlv_valid, None);
    }

    #[test]
    fn ascii_is_semantic() {
        let mut data = vec![0x01, 0x14, 0x00, 0x0A, 0x00, 0x00, 0x00];
        data.extend_from_slice(b"[16020]0\\0");
        let d = decode_raw_bytes(&data);
        assert_eq!(d.kind, "tlv");
        assert_eq!(d.tlv_count, Some(1));
        assert_eq!(d.tlv_valid, Some(true));
        assert_eq!(d.elements.len(), 1);
        assert_eq!(d.elements[0].decoded.ascii.as_deref(), Some("[16020]0\\0"));
    }

    #[test]
    fn known_scalars_are_not_tlv() {
        for raw in ["01010000", "03000000", "57BA835A"] {
            let d = decode_raw_hex(raw).expect("decode");
            assert_eq!(d.kind, "scalar", "{raw}");
            assert_eq!(d.tlv_valid, None, "{raw}");
        }
    }

    #[test]
    fn tlv_counts_match_examples() {
        let debris = decode_raw_hex(
            "050D000E011A021B1E1D1F0000031E001F07240E011E0001010000011E0001010000011E00010100000000",
        )
        .expect("debris");
        assert_eq!(debris.kind, "tlv");
        assert_eq!(debris.tlv_count, Some(5));
        assert_eq!(debris.tlv_valid, Some(true));
        assert_eq!(debris.elements.len(), 5);

        let id56 = decode_raw_hex("020C0011040100000002000000").expect("id56");
        assert_eq!(id56.tlv_count, Some(2));

        let id60 = decode_raw_hex("02200023010002000000").expect("id60");
        assert_eq!(id60.tlv_count, Some(2));
    }

    #[test]
    fn id10_parses_as_six_elements() {
        let raw = "061E001F0A200B210C220D2317021E000104010000000000000002140001040100000000051E001F07200E2115221C011E0001010000011E0001010000011E0001010000011E0001010000011E0001010000";
        let d = decode_raw_hex(raw).expect("id10");
        assert_eq!(d.kind, "tlv");
        assert_eq!(d.tlv_count, Some(6));
        assert_eq!(d.tlv_valid, Some(true));
        let sizes: Vec<usize> = d.elements.iter().map(|e| e.size).collect();
        assert_eq!(sizes, vec![10, 1, 1, 1, 10, 46]);
        // No mechanical words leak through the TLV tree.
        assert!(d.mechanical.words.is_empty());
        assert!(d.u32s.is_empty());
        assert!(d.f32s.is_empty());
    }

    #[test]
    fn id7_is_not_tlv() {
        // 113-byte block that *looks* like TLV (count=1) but contains
        // length-prefixed strings and floats; its child id is 0 and the
        // payload is not TLV. Must be classified as `unknown`.
        let raw = "010100010000ABBC46000B14001504321F33263427352E363537363A3A3B3E3D4F02000000170000004455414C20415245412044414D414745204445414C45520129009A99194000011E0000002041012800000048440001010000010100000101000100006DB046000114000300000000";
        let d = decode_raw_hex(raw).expect("id7");
        assert_ne!(d.kind, "tlv", "id7 must not be classified as TLV");
        assert_eq!(d.tlv_valid, None);
        assert_eq!(d.byte_len, 113);
    }

    #[test]
    fn non_multiple_of_four_reports_trailing() {
        let d = decode_raw_bytes(&[0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07]);
        assert_eq!(d.kind, "unknown");
        assert_eq!(d.trailing_bytes.as_deref(), Some("050607"));
    }

    #[test]
    fn pure_ascii_without_nul_is_ascii() {
        let d = decode_raw_bytes(b"LizardHead");
        assert_eq!(d.kind, "ascii");
        assert_eq!(d.ascii.as_deref(), Some("LizardHead"));
    }

    #[test]
    fn invalid_hex_is_an_error() {
        assert!(decode_raw_hex("zz").is_err());
    }

    #[test]
    fn decodes_flags_byte_order() {
        let flags = decode_hex_flags_bytes("0F00401F").expect("flags");
        assert_eq!(flags.value, 0x1F40_000F);
        assert_eq!(flags.byte_order, "little-endian bytes");
        let direct = decode_hex_flags("0x77000006").expect("flags");
        assert_eq!(direct.value, 0x7700_0006);
        assert_eq!(direct.byte_order, "direct");
    }

    #[test]
    fn nested_refs_are_flat() {
        let raw = "061E001F0A200B210C220D2317021E000104010000000000000002140001040100000000051E001F07200E2115221C011E0001010000011E0001010000011E0001010000011E0001010000011E0001010000";
        let d = decode_raw_hex(raw).expect("id10");
        assert_eq!(d.nested.len(), d.elements.len());
        for (nested, element) in d.nested.iter().zip(d.elements.iter()) {
            assert_eq!(nested.id, element.id);
            assert_eq!(nested.size, element.size);
        }
    }

    #[test]
    fn json_size_stays_bounded_with_depth() {
        // The 82-byte `id 10` blob has depth 4 with repeated `01 00 00 00`
        // scalars. With the old triple-nested `mechanical`/`nested`/`elements`
        // duplication the JSON was megabytes; flat `nested` should stay well
        // under 64 KiB.
        let raw = "061E001F0A200B210C220D2317021E000104010000000000000002140001040100000000051E001F07200E2115221C011E0001010000011E0001010000011E0001010000011E0001010000011E0001010000";
        let d = decode_raw_hex(raw).expect("id10");
        let json = serde_json::to_string(&d).expect("serialize");
        assert!(json.len() < 64 * 1024, "json size {} too large", json.len());
    }

    #[test]
    fn id7_payload_has_no_mechanical_words_leak() {
        // Even when we reject the TLV, the top-level result should still be
        // `unknown` (not `words`) because 113 % 4 != 0.
        let raw = "010100010000ABBC46000B14001504321F33263427352E363537363A3A3B3E3D4F02000000170000004455414C20415245412044414D414745204445414C45520129009A99194000011E0000002041012800000048440001010000010100000101000100006DB046000114000300000000";
        let d = decode_raw_hex(raw).expect("id7");
        assert_eq!(d.kind, "unknown");
        assert_eq!(d.trailing_bytes.as_deref(), Some("00"));
    }
}
