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
    pub u32s: Vec<u32>,
    pub f32s: Vec<f32>,
    pub strings: Vec<String>,
    pub nested: Vec<DecodedRawElement>,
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
        u32s,
        f32s,
        strings,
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
    }
}
