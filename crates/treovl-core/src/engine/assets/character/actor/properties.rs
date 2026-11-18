use byteorder::{LittleEndian, ReadBytesExt};
use std::io::Cursor;

use super::types::*;
use crate::engine::assets::{build_chunk_from_elements_with_endian, parse_chunk_elements};
pub use crate::engine::format::parse_f32_safe;
use crate::engine::format::{Endian, read_length_prefixed_string};

pub fn parse_hold_offset(chunk: &[u8]) -> Option<[f32; 3]> {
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

pub fn parse_morph_parameters(chunk: &[u8]) -> (Option<f32>, Option<f32>) {
    let mut duration = Some(5.0f32);
    let mut scale = Some(1.0f32);

    for window in chunk.windows(4) {
        let val = f32::from_le_bytes(window.try_into().unwrap_or_default());
        if val == 5.0 {
            duration = Some(5.0);
        } else if val == 1.0 {
            scale = Some(1.0);
        }
    }

    (duration, scale)
}

pub fn parse_model_binding(data: &[u8]) -> Option<CharacterModelBinding> {
    if let Ok((_, elements)) = parse_chunk_elements(data) {
        let mut obj_path = String::new();
        let mut model_name = String::new();

        for (id, chunk) in elements {
            if id == 20
                && let Some(s) = read_length_prefixed_string(&chunk)
            {
                obj_path = s;
            } else if id == 21
                && let Some(s) = read_length_prefixed_string(&chunk)
            {
                model_name = s;
            }
        }

        if !obj_path.is_empty() {
            return Some(CharacterModelBinding {
                object_path: obj_path,
                model_name,
            });
        }
    }
    None
}

pub fn build_model_binding(obj_path: &str, model_name: &str, endian: Endian) -> Vec<u8> {
    let elements = vec![
        (20, endian.write_length_prefixed_string(obj_path)),
        (21, endian.write_length_prefixed_string(model_name)),
    ];
    build_chunk_from_elements_with_endian(false, &elements, endian)
}

pub fn parse_transformation_container(data: &[u8]) -> Vec<CharacterTransformationJson> {
    let mut out = Vec::new();
    let mut str_list = Vec::new();
    let mut i = 0;

    while i + 4 <= data.len() {
        if let Some(s) = read_length_prefixed_string(&data[i..]) {
            if !s.is_empty() && !s.starts_with('[') {
                str_list.push(s.clone());
            }
            i += 4 + s.len();
        } else {
            i += 1;
        }
    }

    if str_list.len() >= 2 {
        out.push(CharacterTransformationJson {
            name: str_list[0].clone(),
            target_root: str_list[1].clone(),
        });
    }

    out
}
