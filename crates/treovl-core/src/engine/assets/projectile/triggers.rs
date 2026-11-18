use anyhow::Result;

use super::helpers::*;
use super::types::*;
use crate::engine::assets::{
    build_chunk_from_elements_with_endian, build_typed_container_with_endian,
};
use crate::engine::assets::{parse_chunk_elements, parse_typed_container};
use crate::engine::format::{Endian, parse_f32_safe};
pub(super) fn parse_projectile_trigger_events(chunk: &[u8]) -> Vec<ProjectileTriggerEventJson> {
    let mut events = Vec::new();

    if let Ok((_, sub_parts)) = parse_chunk_elements(chunk) {
        for (_, pdata) in sub_parts {
            if let Ok((type_id, fields)) = parse_typed_container(&pdata) {
                let mut event_name = String::new();
                let mut target_bone = None;
                let mut radius = None;

                for (fid, fdata) in fields {
                    if let Some(s) = extract_first_valid_string(&fdata) {
                        if s.ends_with("_item")
                            || s.contains("hand")
                            || s.contains("Head")
                            || s.contains("R_")
                        {
                            target_bone = Some(s);
                        } else if event_name.is_empty() {
                            event_name = s;
                        }
                    } else if fid == 28 && fdata.len() == 4 && radius.is_none() {
                        radius = parse_f32_safe(&fdata);
                    }
                }

                if !event_name.is_empty() {
                    events.push(ProjectileTriggerEventJson {
                        event_name,
                        type_id_hex: Some(format!("{:08X}", type_id)),
                        radius,
                        target_bone,
                        raw_hex: None,
                    });
                }
            }
        }
    }

    events
}

pub(super) fn rebuild_projectile_trigger_events(
    events: &[ProjectileTriggerEventJson],
    endian: Endian,
) -> Result<Vec<u8>> {
    let mut sub_chunks = Vec::new();

    for (i, ev) in events.iter().enumerate() {
        if let Some(ref raw_h) = ev.raw_hex
            && let Ok(raw_b) = hex::decode(raw_h)
        {
            sub_chunks.push((i as u32, raw_b));
            continue;
        }

        let type_id = ev
            .type_id_hex
            .as_deref()
            .and_then(|h| u32::from_str_radix(h.trim_start_matches("0x"), 16).ok())
            .unwrap_or(0x00460758);

        let mut fields = Vec::new();
        fields.push((20, endian.write_length_prefixed_string(&ev.event_name)));
        if let Some(r) = ev.radius {
            fields.push((28, endian.f32_to_bytes(r).to_vec()));
        }
        if let Some(ref bone) = ev.target_bone {
            fields.push((21, endian.write_length_prefixed_string(bone)));
        }

        let ev_blob = build_typed_container_with_endian(type_id, &fields, endian);
        sub_chunks.push((i as u32, ev_blob));
    }

    Ok(build_chunk_from_elements_with_endian(
        true,
        &sub_chunks,
        endian,
    ))
}

pub(super) fn parse_projectile_trigger_actions(chunk: &[u8]) -> Vec<ProjectileTriggerActionJson> {
    let mut actions = Vec::new();

    if let Ok((_, sub_parts)) = parse_chunk_elements(chunk) {
        for (_, pdata) in sub_parts {
            let (type_id, fields) = if let Ok((t, f)) = parse_typed_container(&pdata) {
                (t, f)
            } else if let Ok((_, f)) = parse_chunk_elements(&pdata) {
                (0x00460756, f)
            } else {
                (0x00460756, vec![(0, pdata.clone())])
            };

            let mut action_name = String::new();
            let mut delay_sec = None;
            let mut target_socket = None;
            let mut is_active = None;

            for (fid, fdata) in fields {
                match fid {
                    25 if !fdata.is_empty() => is_active = Some(fdata[0] != 0),
                    26 | 28 if fdata.len() >= 4 => delay_sec = parse_f32_safe(&fdata),
                    19 if fdata.len() >= 4 && delay_sec.is_none() => {
                        delay_sec = parse_f32_safe(&fdata);
                    }
                    40 | 20 | 21 => {
                        if let Some(s) = extract_first_valid_string(&fdata)
                            && (action_name.is_empty() || action_name == "TriggerAction")
                        {
                            action_name = s;
                        }
                    }
                    41 => {
                        if let Some(s) = extract_first_valid_string(&fdata) {
                            action_name = s;
                        }
                    }
                    43 | 22 | 23 => {
                        if let Some(s) = extract_first_valid_string(&fdata) {
                            target_socket = Some(s);
                        }
                    }
                    _ => {
                        if action_name.is_empty()
                            && let Some(s) = extract_first_valid_string(&fdata)
                        {
                            action_name = s;
                        }
                    }
                }
            }

            if action_name.is_empty() {
                if let Some(s) = extract_first_valid_string(&pdata) {
                    action_name = s;
                } else {
                    action_name = "TriggerAction".into();
                }
            }

            actions.push(ProjectileTriggerActionJson {
                action_name,
                type_id_hex: Some(format!("{:08X}", type_id)),
                delay_sec,
                target_socket,
                is_active,
                raw_hex: None,
            });
        }
    } else if let Ok((type_id, fields)) = parse_typed_container(chunk) {
        let mut action_name = String::new();
        let mut delay_sec = None;
        let mut target_socket = None;
        let mut is_active = None;

        for (fid, fdata) in fields {
            match fid {
                25 if !fdata.is_empty() => is_active = Some(fdata[0] != 0),
                26 | 28 if fdata.len() >= 4 => delay_sec = parse_f32_safe(&fdata),
                19 if fdata.len() >= 4 && delay_sec.is_none() => {
                    delay_sec = parse_f32_safe(&fdata);
                }
                40 | 20 | 21 | 41 => {
                    if let Some(s) = extract_first_valid_string(&fdata)
                        && (action_name.is_empty() || action_name == "TriggerAction")
                    {
                        action_name = s;
                    }
                }
                43 | 22 | 23 => {
                    if let Some(s) = extract_first_valid_string(&fdata) {
                        target_socket = Some(s);
                    }
                }
                _ => {}
            }
        }

        if !action_name.is_empty() {
            actions.push(ProjectileTriggerActionJson {
                action_name,
                type_id_hex: Some(format!("{:08X}", type_id)),
                delay_sec,
                target_socket,
                is_active,
                raw_hex: None,
            });
        }
    }

    actions
}

pub(super) fn rebuild_projectile_trigger_actions(
    actions: &[ProjectileTriggerActionJson],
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
            .unwrap_or(0x00460756);

        let mut fields = Vec::new();
        fields.push((
            25,
            vec![if act.is_active.unwrap_or(true) { 1 } else { 0 }, 0, 0, 0],
        ));

        let delay = act.delay_sec.unwrap_or(0.01);
        fields.push((26, endian.f32_to_bytes(delay).to_vec()));

        let name_sub = vec![(20, endian.write_length_prefixed_string(&act.action_name))];
        let name_blob = build_chunk_from_elements_with_endian(false, &name_sub, endian);
        fields.push((40, name_blob));

        fields.push((41, vec![1, 0, 0, 0, 0, 0, 0, 0]));

        if let Some(ref sock) = act.target_socket {
            let sock_sub = vec![(20, endian.write_length_prefixed_string(sock))];
            let sock_blob = build_chunk_from_elements_with_endian(false, &sock_sub, endian);
            fields.push((43, sock_blob));
        }

        let act_blob = build_typed_container_with_endian(type_id, &fields, endian);
        sub_chunks.push((i as u32, act_blob));
    }

    Ok(build_chunk_from_elements_with_endian(
        true,
        &sub_chunks,
        endian,
    ))
}
