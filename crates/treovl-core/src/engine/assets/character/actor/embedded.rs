use super::types::*;
use crate::engine::assets::{build_chunk_from_elements_with_endian, parse_chunk_elements};
pub use crate::engine::format::parse_f32_safe;
use crate::engine::format::{Endian, read_length_prefixed_string};

pub fn extract_embedded_lua_and_bytecode(data: &[u8]) -> Option<(String, Vec<u8>)> {
    let limit = if let Some(pos) = data.windows(4).position(|w| w == b"\x1bLua") {
        pos.saturating_sub(4)
    } else {
        data.len()
    };

    let mut lines = Vec::new();
    let mut i = 0;

    while i + 4 <= limit {
        let len = u32::from_le_bytes(data[i..i + 4].try_into().unwrap_or_default()) as usize;
        if len > 0 && len < 2048 && i + 4 + len <= limit {
            let slice = &data[i + 4..i + 4 + len];
            if slice
                .iter()
                .all(|&b| (0x20..=0x7E).contains(&b) || b == b'\t' || b == b' ')
            {
                if let Ok(s) = std::str::from_utf8(slice) {
                    let clean = s.trim_matches(char::from(0));
                    if !clean.is_empty() {
                        lines.push(clean.to_string());
                    }
                }
                i += 4 + len;
                continue;
            }
        }
        i += 1;
    }

    let bytecode = if let Some(pos) = data.windows(4).position(|w| w == b"\x1bLua") {
        data[pos..].to_vec()
    } else {
        Vec::new()
    };

    if !lines.is_empty() {
        Some((lines.join("\n"), bytecode))
    } else {
        None
    }
}

pub fn rebuild_lua_component(original_bytes: &[u8], new_lua: &str) -> Vec<u8> {
    let mut new_text_blob = Vec::new();
    for line in new_lua.lines() {
        let bytes = line.as_bytes();
        new_text_blob.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
        new_text_blob.extend_from_slice(bytes);
    }

    if let Some(pos) = original_bytes.windows(4).position(|w| w == b"\x1bLua") {
        let prefix_len = 4.min(original_bytes.len());
        let mut out = original_bytes[..prefix_len].to_vec();
        out.extend_from_slice(&new_text_blob);
        out.extend_from_slice(&original_bytes[pos.saturating_sub(4)..]);
        return out;
    }

    new_text_blob
}

pub fn extract_embedded_facefx(data: &[u8]) -> Option<Vec<u8>> {
    if let Ok((_, sub_elems)) = parse_chunk_elements(data) {
        for (sub_id, face_data) in sub_elems {
            if sub_id == 11 && face_data.starts_with(b"FACE") {
                return Some(face_data);
            }
            if sub_id == 11 && face_data.len() > 4 && &face_data[4..8] == b"FACE" {
                return Some(face_data[4..].to_vec());
            }
        }
    }
    None
}

pub fn rebuild_embedded_facefx(
    _original_chunk: &[u8],
    new_fxe_bytes: &[u8],
    endian: Endian,
) -> Vec<u8> {
    let size_bytes = endian.u32_to_bytes(new_fxe_bytes.len() as u32).to_vec();
    let sub_elements = vec![(10, size_bytes), (11, new_fxe_bytes.to_vec())];
    build_chunk_from_elements_with_endian(false, &sub_elements, endian)
}

pub fn parse_all_effect_receptors(
    data: &[u8],
) -> (
    Option<String>,
    Vec<String>,
    Vec<CharacterAttachmentReceptorJson>,
) {
    let mut lifeforce = None;
    let mut grapple_bones = Vec::new();
    let mut effect_receptors = Vec::new();

    if let Some(pos) = data.windows(15).position(|w| w == b"Lifeforce_Emit_") {
        let slice = &data[pos + 15..pos + 25.min(data.len())];
        if let Ok(s) = std::str::from_utf8(slice) {
            let color: String = s
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric())
                .collect();
            if !color.is_empty() {
                lifeforce = Some(color);
            }
        }
    }

    let mut i = 0;
    let mut last_event = String::new();

    while i + 4 <= data.len() {
        if let Some(s) = read_length_prefixed_string(&data[i..]) {
            let clean = s.trim_matches(char::from(0)).trim().to_string();

            if clean == "Held (Target)"
                || clean == "Hold"
                || clean == "Character_Burn"
                || clean == "Ouch"
                || clean == "FleshHit"
                || clean == "Flesh Impact"
                || clean == "ClothHit"
                || clean == "Clothing Impact"
                || clean.starts_with("Head Slowdown")
                || clean.starts_with("Head Confused")
                || clean.starts_with("Betrayal")
                || clean.starts_with("Head Submission")
                || clean == "lichaam confused"
                || clean == "klein"
            {
                last_event = clean.clone();
            } else if !last_event.is_empty()
                && (clean.ends_with("_Hip")
                    || clean.ends_with("_Shoulder")
                    || clean.ends_with("_Elbow")
                    || clean.ends_with("_Wrist")
                    || clean.ends_with("_Knee")
                    || clean.ends_with("_Ankle")
                    || clean.ends_with("_Ball")
                    || clean.starts_with("Back_")
                    || clean == "Back Low"
                    || clean == "Back High"
                    || clean == "Head"
                    || clean == "Neck"
                    || clean == "head_item")
            {
                if last_event == "Held (Target)" && clean != "head_item" {
                    grapple_bones.push(clean.clone());
                }

                effect_receptors.push(CharacterAttachmentReceptorJson {
                    event_type: last_event.clone(),
                    target_bone: clean,
                });
            }

            i += 4 + s.len();
        } else {
            i += 1;
        }
    }

    grapple_bones.dedup();
    (lifeforce, grapple_bones, effect_receptors)
}

pub fn update_lifeforce_color(data: &[u8], new_color: &str) -> Vec<u8> {
    let target = b"Lifeforce_Emit_";
    if let Some(pos) = data.windows(target.len()).position(|w| w == target) {
        let color_start = pos + target.len();
        if let Some(null_rel) = data[color_start..].iter().position(|&b| b == 0) {
            let null_pos = color_start + null_rel;
            let mut out = data[..color_start].to_vec();
            out.extend_from_slice(new_color.as_bytes());
            out.extend_from_slice(&data[null_pos..]);
            return out;
        }
    }
    data.to_vec()
}
