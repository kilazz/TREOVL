//! Structural normalization of raw property blobs kept in JSON.
//!
//! This is deliberately not a semantic decoder. It classifies a blob as a byte,
//! scalar, ASCII string, strict TLV container or raw words and preserves the
//! original hex. A four-byte scalar is reported as both `u32` and `f32`; without
//! field context there is no safe way to choose one.

use serde::{Deserialize, Serialize};

use crate::engine::format::{extract_slices_from_table, parse_raw_container_table};

const MAX_VALUES: usize = 64;
const MAX_NESTED: usize = 64;
const MAX_DEPTH: usize = 4;

type TlvElements = Vec<(u32, Vec<u8>)>;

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

/// Mechanical views kept for compatibility with older JSON consumers.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct DecodedMechanical {
    pub u32s: Vec<u32>,
    pub f32s: Vec<f32>,
    pub words: Vec<DecodedWord>,
    pub nested: Vec<DecodedRawElement>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct DecodedRawElement {
    pub id: u32,
    pub size: usize,
    /// Alias of `hex`, matching the TLV vocabulary.
    pub data_hex: String,
    pub hex: String,
    pub text: Option<String>,
    pub u32s: Vec<u32>,
    pub f32s: Vec<f32>,
    pub decoded: Box<DecodedRaw>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct DecodedRaw {
    /// `byte`, `scalar`, `ascii`, `tlv`, `words` or `unknown`.
    pub kind: String,
    pub byte_len: usize,
    pub raw_hex: String,
    pub byte: Option<u8>,
    pub scalar: Option<DecodedScalar>,
    pub ascii: Option<String>,
    pub tlv_count: Option<u8>,
    pub tlv_valid: bool,
    pub trailing_bytes: Option<String>,
    pub elements: Vec<DecodedRawElement>,
    pub mechanical: DecodedMechanical,

    /// Compatibility fields; same data as `mechanical`.
    pub u32s: Vec<u32>,
    pub f32s: Vec<f32>,
    pub strings: Vec<String>,
    pub ascii_strings: Vec<DecodedAsciiString>,
    pub words: Vec<DecodedWord>,
    pub nested: Vec<DecodedRawElement>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct DecodedHexValue {
    pub value: u32,
    pub set_bits: Vec<u32>,
    /// `direct` or `little-endian bytes`.
    pub byte_order: String,
}

/// Parses a hex string as a numeric value, with or without a `0x` prefix.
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

/// Decodes a numeric hex mask such as `0x77000006` directly.
pub fn decode_hex_flags(text: &str) -> Option<DecodedHexValue> {
    let value = decode_hex_u32(text)?;
    Some(flags_from_value(value, "direct"))
}

/// Decodes raw bytes such as `0F00401F` into little-endian `0x1F40000F`.
pub fn decode_hex_flags_bytes(text: &str) -> Option<DecodedHexValue> {
    let bytes = hex::decode(text.trim()).ok()?;
    if bytes.len() != 4 {
        return None;
    }
    let value = u32::from_le_bytes(bytes.try_into().ok()?);
    Some(flags_from_value(value, "little-endian bytes"))
}

fn words(bytes: &[u8]) -> Vec<DecodedWord> {
    let mut out = Vec::new();
    let width = 4;
    for (index, chunk) in bytes.chunks_exact(width).take(MAX_VALUES).enumerate() {
        out.push(DecodedWord {
            offset: index * width,
            hex: hex::encode_upper(chunk),
            u32: u32::from_le_bytes(chunk.try_into().unwrap_or_default()),
            f32: f32::from_le_bytes(chunk.try_into().unwrap_or_default()),
        });
    }
    out
}

fn length_prefixed_ascii(bytes: &[u8]) -> Option<String> {
    if bytes.len() < 5 {
        return None;
    }
    let len = u32::from_le_bytes(bytes[0..4].try_into().ok()?) as usize;
    if len + 4 != bytes.len() {
        return None;
    }
    let rest = &bytes[4..];
    if !rest.iter().all(|b| *b == 0 || (0x20..0x7f).contains(b)) {
        return None;
    }
    let text = String::from_utf8_lossy(rest)
        .trim_end_matches(char::from(0))
        .to_string();
    (!text.is_empty()).then_some(text)
}

fn ascii_strings(bytes: &[u8]) -> Vec<DecodedAsciiString> {
    let mut out = Vec::new();
    let mut start = None;
    for (i, &b) in bytes.iter().enumerate() {
        let ok = b.is_ascii_alphanumeric()
            || matches!(b, b' ' | b'_' | b'\\' | b'[' | b']' | b'.' | b'-' | b'+');
        if ok {
            start.get_or_insert(i);
        } else if let Some(s) = start.take()
            && i - s >= 3
        {
            let slice = &bytes[s..i];
            out.push(DecodedAsciiString {
                offset: s,
                hex: hex::encode_upper(slice),
                text: String::from_utf8_lossy(slice).into_owned(),
            });
        }
    }
    if let Some(s) = start
        && bytes.len() - s >= 3
    {
        let slice = &bytes[s..];
        out.push(DecodedAsciiString {
            offset: s,
            hex: hex::encode_upper(slice),
            text: String::from_utf8_lossy(slice).into_owned(),
        });
    }
    out
}

/// Strict TLV validation: declared count must match the table, every offset
/// must stay in bounds and the elements must consume the whole payload.
fn strict_tlv(bytes: &[u8]) -> Option<(u8, TlvElements)> {
    let table = parse_raw_container_table(bytes, 0, true).ok()?;
    let declared = if table.has_magic {
        let control = *bytes.get(3)?;
        (control & 0x7F) as usize
            + if (control & 0x80) != 0 {
                u32::from_le_bytes(bytes.get(4..8)?.try_into().ok()?) as usize
            } else {
                0
            }
    } else {
        let control = *bytes.first()?;
        (control & 0x7F) as usize
            + if (control & 0x80) != 0 {
                u32::from_le_bytes(bytes.get(1..5)?.try_into().ok()?) as usize
            } else {
                0
            }
    };

    if declared == 0 || declared != table.entries.len() || declared > u8::MAX as usize {
        return None;
    }
    let slices = extract_slices_from_table(bytes, &table);
    if slices.len() != declared {
        return None;
    }
    for (_, _, slice) in &slices {
        if slice.is_empty() || slice.as_ptr() < bytes.as_ptr() {
            return None;
        }
    }
    let consumed = table.data_start
        + slices
            .last()
            .map(|(_, _, slice)| table.entries.last().map_or(0, |e| e.offset) + slice.len())
            .unwrap_or(0);
    if consumed != bytes.len() {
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

pub fn decode_raw_hex(hex: &str) -> DecodedRaw {
    let bytes = hex::decode(hex).unwrap_or_default();
    decode_raw_bytes(&bytes)
}

/// Decodes with an explicit scalar preference such as `f32` or `u32`.
pub fn decode_raw_bytes_with_preference(bytes: &[u8], preferred: &str) -> DecodedRaw {
    let mut decoded = decode_raw_bytes_inner(bytes, 0);
    if let Some(scalar) = decoded.scalar.as_mut() {
        scalar.preferred = preferred.to_string();
    }
    decoded
}

pub fn decode_raw_bytes(bytes: &[u8]) -> DecodedRaw {
    decode_raw_bytes_inner(bytes, 0)
}

fn decode_raw_bytes_inner(bytes: &[u8], depth: usize) -> DecodedRaw {
    let word_list = words(bytes);
    let ascii_list = ascii_strings(bytes);
    let prefixed_ascii = length_prefixed_ascii(bytes);
    let whole_ascii = prefixed_ascii.is_some()
        || (bytes.len() >= 3
            && ascii_list.len() == 1
            && ascii_list[0].text.len() + 1 == bytes.len());

    let mut elements = Vec::new();
    let mut tlv_count = None;
    let mut tlv_valid = false;

    // Four-byte blobs are scalars: TLV parsing of `01 01 00 00` is ambiguous
    // and would create a bogus one-byte element.
    if bytes.len() != 4
        && depth < MAX_DEPTH
        && let Some((count, list)) = strict_tlv(bytes)
    {
        tlv_count = Some(count);
        tlv_valid = true;
        for (id, data) in list.into_iter().take(MAX_NESTED) {
            let decoded = decode_raw_bytes_inner(&data, depth + 1);
            let text = decoded.ascii.clone();
            elements.push(DecodedRawElement {
                id,
                size: data.len(),
                data_hex: hex::encode_upper(&data),
                hex: hex::encode_upper(&data),
                text,
                u32s: decoded.u32s.clone(),
                f32s: decoded.f32s.clone(),
                decoded: Box::new(decoded),
            });
        }
    }

    let kind = if bytes.is_empty() {
        "unknown"
    } else if bytes.len() == 1 {
        "byte"
    } else if bytes.len() == 4 {
        "scalar"
    } else if whole_ascii {
        "ascii"
    } else if tlv_valid {
        "tlv"
    } else if !word_list.is_empty() {
        "words"
    } else {
        "unknown"
    };

    let byte = (bytes.len() == 1).then(|| bytes[0]);
    let scalar = (bytes.len() == 4 && !word_list.is_empty()).then(|| DecodedScalar {
        u32: word_list[0].u32,
        f32: word_list[0].f32,
        preferred: "ambiguous".to_string(),
    });
    let ascii = prefixed_ascii.or_else(|| {
        whole_ascii
            .then(|| ascii_list.first().map(|s| s.text.clone()))
            .flatten()
    });

    let mechanical = DecodedMechanical {
        u32s: word_list.iter().map(|w| w.u32).collect(),
        f32s: word_list.iter().map(|w| w.f32).collect(),
        words: word_list.clone(),
        nested: elements.clone(),
    };
    let strings = ascii_list.iter().map(|s| s.text.clone()).collect();

    DecodedRaw {
        kind: kind.to_string(),
        byte_len: bytes.len(),
        raw_hex: hex::encode_upper(bytes),
        byte,
        scalar,
        ascii,
        tlv_count,
        tlv_valid,
        trailing_bytes: None,
        elements: elements.clone(),
        mechanical: mechanical.clone(),
        u32s: mechanical.u32s.clone(),
        f32s: mechanical.f32s.clone(),
        strings,
        ascii_strings: ascii_list,
        words: mechanical.words.clone(),
        nested: elements,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scalars_are_ambiguous() {
        let d = decode_raw_hex("00000040");
        assert_eq!(d.kind, "scalar");
        let s = d.scalar.expect("scalar");
        assert_eq!(s.u32, 0x4000_0000);
        assert_eq!(s.f32, 2.0);
        assert_eq!(s.preferred, "ambiguous");
    }

    #[test]
    fn ascii_is_semantic() {
        let mut data = vec![0x01, 0x14, 0x00, 0x0A, 0x00, 0x00, 0x00];
        data.extend_from_slice(b"[16020]0\\0");
        let d = decode_raw_bytes(&data);
        assert_eq!(d.kind, "tlv");
        assert_eq!(d.tlv_count, Some(1));
        assert_eq!(d.elements.len(), 1);
        assert_eq!(d.elements[0].decoded.ascii.as_deref(), Some("[16020]0\\0"));
    }

    #[test]
    fn known_scalars_are_not_tlv() {
        for hex in ["01010000", "03000000", "57BA835A"] {
            let d = decode_raw_hex(hex);
            assert_eq!(d.kind, "scalar", "{hex}");
            assert!(!d.tlv_valid, "{hex}");
        }
    }

    #[test]
    fn tlv_counts_match_examples() {
        let debris = decode_raw_hex(
            "050D000E011A021B1E1D1F0000031E001F07240E011E0001010000011E0001010000011E00010100000000",
        );
        assert_eq!(debris.kind, "tlv");
        assert_eq!(debris.tlv_count, Some(5));
        assert_eq!(debris.elements.len(), 5);

        let id56 = decode_raw_hex("020C0011040100000002000000");
        assert_eq!(id56.tlv_count, Some(2));

        let id60 = decode_raw_hex("02200023010002000000");
        assert_eq!(id60.tlv_count, Some(2));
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
}
