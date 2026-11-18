//! Generic decoding of raw property blobs kept in JSON for round-tripping.
//!
//! The decoders are best-effort: they expose the numbers and strings that are
//! always present in a Triumph blob, while the original bytes stay in the JSON
//! so an edit never loses data.

use serde::{Deserialize, Serialize};

use super::parse_chunk_elements;

const MAX_VALUES: usize = 64;
const MAX_NESTED: usize = 64;

#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct DecodedRawElement {
    pub id: u32,
    pub size: usize,
    pub text: Option<String>,
    pub u32s: Vec<u32>,
    pub f32s: Vec<f32>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct DecodedRaw {
    pub byte_len: usize,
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
    /// How the hex string was interpreted.
    pub byte_order: String,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct DecodedAsciiString {
    pub offset: usize,
    pub hex: String,
    pub text: String,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct DecodedWord {
    pub offset: usize,
    pub hex: String,
    pub u32: u32,
    pub f32: f32,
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

/// Decodes a raw byte sequence such as `0F00401F` into little-endian `0x1F40000F`.
pub fn decode_hex_flags_bytes(text: &str) -> Option<DecodedHexValue> {
    let bytes = hex::decode(text.trim()).ok()?;
    if bytes.len() != 4 {
        return None;
    }
    let value = u32::from_le_bytes(bytes.try_into().ok()?);
    Some(flags_from_value(value, "little-endian bytes"))
}

fn values(bytes: &[u8]) -> (Vec<u32>, Vec<f32>) {
    let mut ints = Vec::new();
    let mut floats = Vec::new();
    let width = 4;
    for chunk in bytes.chunks_exact(width).take(MAX_VALUES) {
        let raw = u32::from_le_bytes(chunk.try_into().unwrap_or_default());
        ints.push(raw);
        floats.push(f32::from_le_bytes(chunk.try_into().unwrap_or_default()));
    }
    (ints, floats)
}

fn strings(bytes: &[u8]) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = Vec::new();
    for &b in bytes {
        if b.is_ascii_alphanumeric() || matches!(b, b' ' | b'_' | b'\\' | b'[' | b']' | b'.') {
            current.push(b);
        } else {
            if current.len() >= 3 {
                out.push(String::from_utf8_lossy(&current).into_owned());
            }
            current.clear();
        }
    }
    if current.len() >= 3 {
        out.push(String::from_utf8_lossy(&current).into_owned());
    }
    out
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

fn text_of(bytes: &[u8]) -> Option<String> {
    let (ints, _) = values(bytes);
    if bytes.len() >= 4 && ints.first().copied() == Some(bytes.len() as u32 - 4) {
        return None;
    }
    let s = strings(bytes);
    if s.len() == 1 && s[0].len() + 1 == bytes.len() {
        return Some(s[0].clone());
    }
    if bytes.iter().all(|b| *b == 0 || (0x20..0x7f).contains(b)) {
        let trimmed = String::from_utf8_lossy(bytes)
            .trim_matches(char::from(0))
            .to_string();
        if !trimmed.is_empty() {
            return Some(trimmed);
        }
    }
    None
}

/// Decodes a raw hex blob into the generic numeric/string/nested representation.
pub fn decode_raw_hex(hex: &str) -> DecodedRaw {
    let bytes = hex::decode(hex).unwrap_or_default();
    decode_raw_bytes(&bytes)
}

pub fn decode_raw_bytes(bytes: &[u8]) -> DecodedRaw {
    let (u32s, f32s) = values(bytes);
    let strings = strings(bytes);
    let mut nested = Vec::new();
    if bytes.len() >= 8
        && let Ok((_, elements)) = parse_chunk_elements(bytes)
    {
        for (id, data) in elements.into_iter().take(MAX_NESTED) {
            let (nints, nfloats) = values(&data);
            nested.push(DecodedRawElement {
                id,
                size: data.len(),
                text: text_of(&data),
                u32s: nints,
                f32s: nfloats,
            });
        }
    }
    DecodedRaw {
        byte_len: bytes.len(),
        u32s,
        f32s,
        strings,
        ascii_strings: ascii_strings(bytes),
        words: words(bytes),
        nested,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_numbers_and_strings() {
        let mut data = Vec::new();
        data.extend_from_slice(&42u32.to_le_bytes());
        data.extend_from_slice(&1.5f32.to_le_bytes());
        data.extend_from_slice(b"Hello\0");
        let decoded = decode_raw_bytes(&data);
        assert_eq!(decoded.u32s.first(), Some(&42));
        assert!(decoded.strings.iter().any(|s| s == "Hello"));
        assert!(
            decoded
                .ascii_strings
                .iter()
                .any(|s| s.text == "Hello" && s.hex == "48656C6C6F")
        );
        assert_eq!(decoded.words.first().map(|w| w.offset), Some(0));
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
