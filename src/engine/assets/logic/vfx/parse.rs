use anyhow::Result;
use byteorder::{LittleEndian, ReadBytesExt};
use std::io::Cursor;

use super::roles::get_vfx_property_role;
use super::types::*;
use crate::engine::assets::{parse_chunk_elements, parse_typed_container};
use crate::engine::format::read_length_prefixed_string;

pub(super) fn extract_all_emitters_recursive(data: &[u8]) -> Vec<VfxEmitterJson> {
    let mut result = Vec::new();

    if data.len() >= 4
        && (data[2] == 0x73
            || (u32::from_le_bytes(data[0..4].try_into().unwrap_or_default()) >> 16 == 0x0073))
        && let Ok(emitter) = parse_single_emitter(data)
    {
        result.push(emitter);
        return result;
    }

    if let Ok((_, sub_elements)) = parse_chunk_elements(data) {
        for (sid, sdata) in sub_elements {
            if sdata.len() >= 4
                && (sdata[2] == 0x73
                    || (u32::from_le_bytes(sdata[0..4].try_into().unwrap_or_default()) >> 16
                        == 0x0073))
            {
                if let Ok(mut emitter) = parse_single_emitter(&sdata) {
                    emitter.id = sid;
                    result.push(emitter);
                }
            } else {
                let nested = extract_all_emitters_recursive(&sdata);
                result.extend(nested);
            }
        }
    }

    result
}

pub(super) fn parse_single_emitter(data: &[u8]) -> Result<VfxEmitterJson> {
    let (type_id, elements) = parse_typed_container(data)?;
    let mut name = String::new();
    let mut tag = None;
    let mut emitter_type = None;
    let mut delay_seconds = None;
    let mut lifetime = None;
    let mut spawn_rate = None;
    let mut speed = None;
    let mut size = None;
    let mut color_rgba = None;
    let mut properties = Vec::new();
    let mut sub_emitters = Vec::new();

    for (id, chunk) in elements {
        if id == 50 {
            if chunk.len() > 16 {
                let nested = extract_all_emitters_recursive(&chunk);
                if !nested.is_empty() {
                    sub_emitters.extend(nested);
                    continue;
                }
            }

            if let Ok((_, link_elements)) = parse_chunk_elements(&chunk)
                && let Some((_, data_id10)) = link_elements.iter().find(|(sub_id, _)| *sub_id == 10)
                && data_id10.len() >= 4
            {
                let target_id = u32::from_le_bytes(data_id10[0..4].try_into().unwrap_or_default());
                properties.push(VfxPropertyBlockJson {
                    id: 50,
                    role: Some("Trigger Link / Target Chain Emitter".to_string()),
                    ptype: "emitter_link".to_string(),
                    string_val: None,
                    float_val: None,
                    int_val: None,
                    uint_val: Some(target_id),
                    color: None,
                    target_emitter_id: Some(target_id),
                    vector3_val: None,
                    vector4_val: None,
                    hex_val: None,
                });
                continue;
            }

            if chunk.len() == 4 {
                let target_id = u32::from_le_bytes(chunk[0..4].try_into().unwrap_or_default());
                if target_id < 64 {
                    properties.push(VfxPropertyBlockJson {
                        id: 50,
                        role: Some("Trigger Link / Target Chain Emitter".to_string()),
                        ptype: "emitter_link".to_string(),
                        string_val: None,
                        float_val: None,
                        int_val: None,
                        uint_val: Some(target_id),
                        color: None,
                        target_emitter_id: Some(target_id),
                        vector3_val: None,
                        vector4_val: None,
                        hex_val: None,
                    });
                    continue;
                }
            }
        }

        let mut ptype = "raw".to_string();
        let mut string_val = None;
        let mut float_val = None;
        let mut int_val = None;
        let mut uint_val = None;
        let mut color = None;
        let mut vector3_val = None;
        let mut vector4_val = None;
        let target_emitter_id = None;
        let mut hex_val = Some(hex::encode_upper(&chunk));

        if (id == 2 || id == 20 || id == 21)
            && let Some(s) = read_length_prefixed_string(&chunk)
        {
            if tag.is_none() && id != 21 {
                tag = Some(s.clone());
            }
            if name.is_empty() || id == 21 {
                name = s.clone();
            }
            string_val = Some(s);
            ptype = "string".to_string();
            hex_val = None;
        }

        if ptype == "raw"
            && chunk.len() == 4
            && (id == 40 || id == 41 || id == 46 || id == 58 || id == 69)
        {
            let val = u32::from_le_bytes(chunk[0..4].try_into().unwrap_or_default());
            let f = f32::from_bits(val);

            if f.is_finite() && (0.001..=10.0).contains(&f) && id == 58 {
                float_val = Some(f);
                ptype = "float".to_string();
                hex_val = None;
            } else if val > 0x0000_FFFF || id == 40 || id == 41 || id == 46 {
                let col_hex = format!("#{:08X}", val);
                color = Some(col_hex.clone());
                ptype = "color".to_string();
                hex_val = None;
                if id == 40 || id == 46 {
                    color_rgba = Some(col_hex);
                }
            }
        }

        if ptype == "raw" && chunk.len() == 12 {
            let mut cur = Cursor::new(&chunk);
            if let (Ok(x), Ok(y), Ok(z)) = (
                cur.read_f32::<LittleEndian>(),
                cur.read_f32::<LittleEndian>(),
                cur.read_f32::<LittleEndian>(),
            ) && x.is_finite()
                && y.is_finite()
                && z.is_finite()
                && x.abs() < 50_000.0
                && y.abs() < 50_000.0
                && z.abs() < 50_000.0
            {
                vector3_val = Some([x, y, z]);
                ptype = "vector3".to_string();
                hex_val = None;
            }
        }

        if ptype == "raw" && chunk.len() == 16 {
            let mut cur = Cursor::new(&chunk);
            if let (Ok(x), Ok(y), Ok(z), Ok(w)) = (
                cur.read_f32::<LittleEndian>(),
                cur.read_f32::<LittleEndian>(),
                cur.read_f32::<LittleEndian>(),
                cur.read_f32::<LittleEndian>(),
            ) && x.is_finite()
                && y.is_finite()
                && z.is_finite()
                && w.is_finite()
                && x.abs() < 50_000.0
                && y.abs() < 50_000.0
                && z.abs() < 50_000.0
            {
                vector4_val = Some([x, y, z, w]);
                ptype = "vector4".to_string();
                hex_val = None;
            }
        }

        if ptype == "raw" && chunk.len() == 4 {
            let raw_u32 = u32::from_le_bytes(chunk[0..4].try_into().unwrap_or_default());
            let f = f32::from_bits(raw_u32);

            if raw_u32 == 0xFFFFFFFF && (id == 52 || id == 59 || id == 61) {
                int_val = Some(-1);
                ptype = "int".to_string();
                hex_val = None;
            } else {
                let is_clean_float = f.is_finite()
                    && !f.is_nan()
                    && (f.abs() >= 1e-4 || f == 0.0)
                    && f.abs() <= 50_000.0
                    && (id == 23 || (29..=40).contains(&id) || (53..=72).contains(&id));

                if is_clean_float
                    && id != 52
                    && id != 54
                    && id != 55
                    && id != 59
                    && id != 71
                    && id != 72
                {
                    float_val = Some(f);
                    ptype = "float".to_string();
                    hex_val = None;

                    match id {
                        29 => delay_seconds = Some(f),
                        30 => spawn_rate = Some(f),
                        31 => lifetime = Some(f),
                        32 | 33 => size = Some(f),
                        34 | 35 => speed = Some(f),
                        _ => {}
                    }
                } else {
                    uint_val = Some(raw_u32);
                    ptype = "uint".to_string();
                    hex_val = None;

                    if id == 55 {
                        emitter_type = Some(match raw_u32 {
                            12 => "LightningArc".to_string(),
                            13 => "BillboardSprite".to_string(),
                            14 => "RibbonTrail".to_string(),
                            15 => "MeshDebris".to_string(),
                            other => format!("Type_{}", other),
                        });
                    }
                }
            }
        }

        if ptype == "raw" && (chunk.len() == 1 || chunk.len() == 2) {
            let mut val = 0u32;
            for (b_i, &byte) in chunk.iter().enumerate() {
                val |= (byte as u32) << (b_i * 8);
            }
            uint_val = Some(val);
            ptype = "uint".to_string();
            hex_val = None;
        }

        properties.push(VfxPropertyBlockJson {
            id,
            role: Some(get_vfx_property_role(id).to_string()),
            ptype,
            string_val,
            float_val,
            int_val,
            uint_val,
            color,
            target_emitter_id,
            vector3_val,
            vector4_val,
            hex_val,
        });
    }

    if name.is_empty() {
        name = tag.clone().unwrap_or_else(|| "Unnamed_Emitter".to_string());
    }

    Ok(VfxEmitterJson {
        id: 0,
        type_id: format!("0x{:08X}", type_id),
        name,
        emitter_type,
        tag,
        delay_seconds,
        lifetime,
        spawn_rate,
        speed,
        size,
        color_rgba,
        properties,
        sub_emitters,
    })
}
