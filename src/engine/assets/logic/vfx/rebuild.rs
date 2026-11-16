use anyhow::Result;

use super::types::*;
use crate::engine::assets::{
    build_chunk_from_elements_with_endian, build_typed_container_with_endian,
};
use crate::engine::format::Endian;
pub(super) fn rebuild_emitter_hierarchy(
    emitters: &[VfxEmitterJson],
    endian: Endian,
) -> Result<Vec<u8>> {
    let mut rebuilt_layers = Vec::new();

    for (idx, em) in emitters.iter().enumerate() {
        let clean_type_id = em.type_id.trim_start_matches("0x");
        let type_id = u32::from_str_radix(clean_type_id, 16).unwrap_or(0x00730004);
        let mut em_elements = Vec::new();

        for prop in &em.properties {
            let chunk = match prop.ptype.as_str() {
                "string" => {
                    let s = prop.string_val.as_deref().unwrap_or(&em.name);
                    endian.write_length_prefixed_string(s)
                }
                "float" => {
                    let f = prop.float_val.unwrap_or(0.0);
                    endian.f32_to_bytes(f).to_vec()
                }
                "int" => {
                    let i = prop.int_val.unwrap_or(0);
                    endian.i32_to_bytes(i).to_vec()
                }
                "uint" => {
                    let u = prop.uint_val.unwrap_or(0);
                    endian.u32_to_bytes(u).to_vec()
                }
                "emitter_link" => {
                    let target_id = prop.target_emitter_id.or(prop.uint_val).unwrap_or(0);
                    if target_id < 64 {
                        endian.u32_to_bytes(target_id).to_vec()
                    } else {
                        let link_elements = vec![
                            (10, endian.u32_to_bytes(target_id).to_vec()),
                            (1, vec![0u8]),
                        ];
                        build_chunk_from_elements_with_endian(false, &link_elements, endian)
                    }
                }
                "color" => {
                    if let Some(ref col) = prop.color {
                        let clean = col.trim_start_matches('#');
                        let val = u32::from_str_radix(clean, 16).unwrap_or(0xFFFFFFFF);
                        endian.u32_to_bytes(val).to_vec()
                    } else {
                        vec![0xFF, 0xFF, 0xFF, 0xFF]
                    }
                }
                "vector3" => {
                    let [x, y, z] = prop.vector3_val.unwrap_or([0.0, 0.0, 0.0]);
                    let mut b = Vec::with_capacity(12);
                    let _ = endian.write_f32(&mut b, x);
                    let _ = endian.write_f32(&mut b, y);
                    let _ = endian.write_f32(&mut b, z);
                    b
                }
                "vector4" => {
                    let [x, y, z, w] = prop.vector4_val.unwrap_or([0.0, 0.0, 0.0, 0.0]);
                    let mut b = Vec::with_capacity(16);
                    let _ = endian.write_f32(&mut b, x);
                    let _ = endian.write_f32(&mut b, y);
                    let _ = endian.write_f32(&mut b, z);
                    let _ = endian.write_f32(&mut b, w);
                    b
                }
                _ => {
                    if let Some(ref h) = prop.hex_val {
                        hex::decode(h).unwrap_or_default()
                    } else {
                        Vec::new()
                    }
                }
            };
            em_elements.push((prop.id, chunk));
        }

        if !em.sub_emitters.is_empty() {
            let mut sub_chunks = Vec::new();
            for (s_idx, sub_em) in em.sub_emitters.iter().enumerate() {
                let clean_sub_type = sub_em.type_id.trim_start_matches("0x");
                let sub_type = u32::from_str_radix(clean_sub_type, 16).unwrap_or(0x00730008);
                let mut sub_props = Vec::new();
                for sp in &sub_em.properties {
                    let s_chunk = match sp.ptype.as_str() {
                        "string" => endian.write_length_prefixed_string(
                            sp.string_val.as_deref().unwrap_or(&sub_em.name),
                        ),
                        "float" => endian.f32_to_bytes(sp.float_val.unwrap_or(0.0)).to_vec(),
                        "int" => endian.i32_to_bytes(sp.int_val.unwrap_or(0)).to_vec(),
                        "uint" => endian.u32_to_bytes(sp.uint_val.unwrap_or(0)).to_vec(),
                        "color" => {
                            let clean = sp
                                .color
                                .as_deref()
                                .unwrap_or("FFFFFFFF")
                                .trim_start_matches('#');
                            let val = u32::from_str_radix(clean, 16).unwrap_or(0xFFFFFFFF);
                            endian.u32_to_bytes(val).to_vec()
                        }
                        "vector3" => {
                            let [x, y, z] = sp.vector3_val.unwrap_or([0.0, 0.0, 0.0]);
                            let mut b = Vec::with_capacity(12);
                            let _ = endian.write_f32(&mut b, x);
                            let _ = endian.write_f32(&mut b, y);
                            let _ = endian.write_f32(&mut b, z);
                            b
                        }
                        _ => sp
                            .hex_val
                            .as_deref()
                            .and_then(|h| hex::decode(h).ok())
                            .unwrap_or_default(),
                    };
                    sub_props.push((sp.id, s_chunk));
                }
                let sub_container = build_typed_container_with_endian(sub_type, &sub_props, endian);
                sub_chunks.push((s_idx as u32, sub_container));
            }
            let sub_table = build_chunk_from_elements_with_endian(true, &sub_chunks, endian);
            em_elements.push((50, sub_table));
        }

        // The emitter's name lives in element 20/21 of its container; preserve it.
        if !em.name.is_empty()
            && em.name != "Unnamed_Emitter"
            && !em_elements.iter().any(|(id, _)| *id == 2)
        {
            em_elements.push((2, endian.write_length_prefixed_string(&em.name)));
        }

        em_elements.sort_by_key(|&(id, _)| id);
        let emitter_blob = build_typed_container_with_endian(type_id, &em_elements, endian);
        rebuilt_layers.push((idx as u32, emitter_blob));
    }

    let emitter_list_container =
        build_chunk_from_elements_with_endian(true, &rebuilt_layers, endian);
    let wrapper_sub = vec![
        (10, endian.u32_to_bytes(38).to_vec()),
        (1, emitter_list_container),
    ];
    let wrapper_chunk = build_chunk_from_elements_with_endian(false, &wrapper_sub, endian);
    let top_layer = vec![(30, wrapper_chunk)];

    Ok(build_chunk_from_elements_with_endian(
        false, &top_layer, endian,
    ))
}
