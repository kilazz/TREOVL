use anyhow::Result;

use super::types::*;
use crate::engine::assets::{
    build_chunk_from_elements_with_endian, build_typed_container_with_endian,
};
use crate::engine::assets::{parse_chunk_elements, parse_typed_container};
use crate::engine::format::{Endian, parse_f32_safe, read_length_prefixed_string};
pub fn parse_item_trigger_actions(chunk: &[u8]) -> Vec<ItemTriggerActionJson> {
    let mut actions = Vec::new();
    if let Ok((_, sub_parts)) = parse_chunk_elements(chunk) {
        for (_, pdata) in sub_parts {
            let mut type_id_hex = None;
            let fields = if let Ok((type_id, f)) = parse_typed_container(&pdata) {
                type_id_hex = Some(format!("{:08X}", type_id));
                f
            } else if let Ok((_, f)) = parse_chunk_elements(&pdata) {
                f
            } else {
                vec![(0, pdata.clone())]
            };

            let mut action_name = String::new();
            let mut target_resource = None;
            let mut delay_sec = None;
            let mut is_active = None;

            for (fid, fdata) in fields {
                match fid {
                    25 if !fdata.is_empty() => is_active = Some(fdata[0] != 0),
                    26 | 28 => {
                        if let Some(f) = parse_f32_safe(&fdata) {
                            delay_sec = Some(f);
                        }
                    }
                    40 => {
                        if let Ok((_, s_fields)) = parse_chunk_elements(&fdata) {
                            for (sid, sdata) in s_fields {
                                if sid == 20
                                    && let Some(s) = read_length_prefixed_string(&sdata)
                                {
                                    action_name = s;
                                } else if sid == 21
                                    && let Some(s) = read_length_prefixed_string(&sdata)
                                {
                                    target_resource = Some(s);
                                }
                            }
                        } else if let Some(s) = read_length_prefixed_string(&fdata)
                            && (action_name.is_empty() || action_name == "Trigger")
                        {
                            action_name = s;
                        }
                    }
                    41 => {
                        if let Some(s) = read_length_prefixed_string(&fdata) {
                            if action_name.is_empty() || action_name == "Trigger" {
                                action_name = s;
                            } else if target_resource.is_none() {
                                target_resource = Some(s);
                            }
                        }
                    }
                    20 => {
                        if (action_name.is_empty() || action_name == "Trigger")
                            && let Some(s) = read_length_prefixed_string(&fdata)
                        {
                            action_name = s;
                        }
                    }
                    21 => {
                        if target_resource.is_none()
                            && let Some(s) = read_length_prefixed_string(&fdata)
                        {
                            target_resource = Some(s);
                        }
                    }
                    _ => {}
                }
            }

            if action_name.is_empty() {
                action_name = "Trigger".into();
            }

            actions.push(ItemTriggerActionJson {
                action_name,
                target_resource,
                type_id_hex,
                delay_sec,
                is_active,
                raw_hex: None,
            });
        }
    }
    actions
}

pub fn rebuild_item_trigger_actions(
    actions: &[ItemTriggerActionJson],
    endian: Endian,
) -> Result<Vec<u8>> {
    let mut sub_chunks = Vec::new();

    for (i, act) in actions.iter().enumerate() {
        if let Some(ref raw_h) = act.raw_hex
            && let Ok(raw_b) = hex::decode(raw_h)
        {
            sub_chunks.push((i as u32, raw_b));
            continue;
        }

        let type_id = act
            .type_id_hex
            .as_deref()
            .and_then(|h| u32::from_str_radix(h.trim_start_matches("0x"), 16).ok())
            .unwrap_or(0x00460758);

        let mut fields = Vec::new();
        if let Some(active) = act.is_active {
            fields.push((25, vec![if active { 1 } else { 0 }, 0, 0, 0]));
        }

        if let Some(delay) = act.delay_sec {
            fields.push((28, endian.f32_to_bytes(delay).to_vec()));
        }

        let mut name_sub = Vec::new();
        name_sub.push((20, endian.write_length_prefixed_string(&act.action_name)));
        if let Some(ref tr) = act.target_resource {
            name_sub.push((21, endian.write_length_prefixed_string(tr)));
        }

        let name_blob = build_chunk_from_elements_with_endian(false, &name_sub, endian);
        fields.push((40, name_blob));

        let act_blob = build_typed_container_with_endian(type_id, &fields, endian);
        sub_chunks.push((i as u32, act_blob));
    }

    Ok(build_chunk_from_elements_with_endian(
        true,
        &sub_chunks,
        endian,
    ))
}
