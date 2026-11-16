//! Length prefixed string helpers used by the length prefixed chunk fields.

use super::endian::Endian;

pub fn read_length_prefixed_string(data: &[u8]) -> Option<String> {
    if data.len() < 5 {
        return None;
    }
    let len = u32::from_le_bytes(data[0..4].try_into().ok()?) as usize;
    if len == 0 || len > 2048 || len > data.len() - 4 {
        return None;
    }
    let slice = &data[4..4 + len];
    let clean = slice.strip_suffix(&[0]).unwrap_or(slice);

    if !clean
        .iter()
        .all(|&b| (0x20..=0x7E).contains(&b) || b == b'\t' || b == b'\r' || b == b'\n')
    {
        return None;
    }

    std::str::from_utf8(clean)
        .ok()
        .map(|s| s.trim().to_string())
}

pub fn write_length_prefixed_string(s: &str) -> Vec<u8> {
    write_length_prefixed_string_with_endian(s, Endian::Little)
}

pub fn write_length_prefixed_string_with_endian(s: &str, endian: Endian) -> Vec<u8> {
    endian.write_length_prefixed_string(s)
}
