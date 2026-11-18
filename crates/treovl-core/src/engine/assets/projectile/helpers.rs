use byteorder::{LittleEndian, ReadBytesExt};
use std::io::Cursor;

use crate::engine::assets::{parse_chunk_elements, parse_typed_container};
use crate::engine::format::read_length_prefixed_string;
pub(super) fn parse_hold_offset(chunk: &[u8]) -> Option<[f32; 3]> {
    if chunk.len() >= 15 && chunk[0] == 1 && chunk[1] == 20 {
        let mut cur = Cursor::new(&chunk[3..15]);
        let x = cur.read_f32::<LittleEndian>().ok()?;
        let y = cur.read_f32::<LittleEndian>().ok()?;
        let z = cur.read_f32::<LittleEndian>().ok()?;
        if x.is_finite() && y.is_finite() && z.is_finite() {
            return Some([x, y, z]);
        }
    } else if chunk.len() >= 12 {
        let mut cur = Cursor::new(&chunk[0..12]);
        let x = cur.read_f32::<LittleEndian>().ok()?;
        let y = cur.read_f32::<LittleEndian>().ok()?;
        let z = cur.read_f32::<LittleEndian>().ok()?;
        if x.is_finite() && y.is_finite() && z.is_finite() {
            return Some([x, y, z]);
        }
    }
    None
}

pub(super) fn parse_f32_from_variable_chunk(chunk: &[u8]) -> Option<f32> {
    for window in chunk.windows(4) {
        let val = f32::from_le_bytes(window.try_into().unwrap_or_default());
        if val.is_finite() && !val.is_nan() && (1.0..=500.0).contains(&val) {
            return Some(val);
        }
    }
    None
}

pub(super) fn extract_string_from_raw_block(chunk: &[u8]) -> Option<String> {
    let mut i = 0;
    while i + 4 <= chunk.len() {
        if let Some(s) = read_length_prefixed_string(&chunk[i..]) {
            if s.len() >= 3 && !s.starts_with('[') {
                return Some(s);
            }
            i += 4 + s.len();
        } else {
            i += 1;
        }
    }
    None
}

pub(super) fn extract_first_valid_string(data: &[u8]) -> Option<String> {
    if let Some(s) = read_length_prefixed_string(data)
        && s.len() >= 2
        && (!s.starts_with('[') || s.contains("Grating") || s.contains("Fire"))
    {
        return Some(s);
    }

    if let Ok((_, elements)) = parse_chunk_elements(data) {
        for (_, chunk) in elements {
            if let Some(s) = extract_first_valid_string(&chunk) {
                return Some(s);
            }
        }
    }

    if let Ok((_, elements)) = parse_typed_container(data) {
        for (_, chunk) in elements {
            if let Some(s) = extract_first_valid_string(&chunk) {
                return Some(s);
            }
        }
    }

    let mut i = 0;
    while i + 4 <= data.len() {
        if let Some(s) = read_length_prefixed_string(&data[i..]) {
            if s.len() >= 3
                && (!s.starts_with('[') || s.contains("Grating") || s.contains("Fire"))
                && s.chars().all(|c| c.is_ascii_graphic() || c == ' ')
            {
                return Some(s);
            }
            i += 4 + s.len();
        } else {
            i += 1;
        }
    }

    None
}
