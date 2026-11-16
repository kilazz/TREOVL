use super::types::*;
use crate::engine::assets::{parse_chunk_elements, parse_typed_container};
pub use crate::engine::format::parse_f32_safe;
use crate::engine::format::read_length_prefixed_string;

pub fn parse_animation_graph(data: &[u8]) -> Vec<CharacterAnimStateJson> {
    let mut states = Vec::new();
    let (_, entries) = match parse_chunk_elements(data) {
        Ok(res) => res,
        Err(_) => return states,
    };

    for (_, chunk) in entries {
        let mut state_name = String::new();
        let mut anim_clip = None;
        let mut sound_cues = Vec::new();

        let mut i = 0;
        while i + 4 <= chunk.len() {
            if let Some(s) = read_length_prefixed_string(&chunk[i..]) {
                if s.contains("ANIM\\") {
                    anim_clip = Some(s.clone());
                } else if s.starts_with("Drop ")
                    || s.starts_with("Peasant ")
                    || s.starts_with("foot")
                    || s.contains("Hit")
                    || s == "Archie Hit"
                {
                    sound_cues.push(s.clone());
                } else if state_name.is_empty() && s.len() >= 3 && !s.starts_with('[') {
                    state_name = s.clone();
                }
                i += 4 + s.len();
            } else {
                i += 1;
            }
        }

        if !state_name.is_empty() {
            sound_cues.dedup();
            states.push(CharacterAnimStateJson {
                state_name,
                anim_clip,
                sound_cues,
            });
        }
    }

    states
}

pub fn parse_ai_behaviors(data: &[u8]) -> Vec<String> {
    let mut behaviors = Vec::new();

    fn scan_behaviors_recursive(slice: &[u8], out: &mut Vec<String>) {
        if let Ok((type_id, fields)) = parse_typed_container(slice) {
            let hi = type_id >> 16;
            let mid = (type_id >> 8) & 0xFF;

            if hi == 0x0046 && (mid == 0x40 || mid == 0x49) {
                for (fid, fdata) in &fields {
                    if (*fid == 20 || *fid == 21)
                        && let Some(s) = read_length_prefixed_string(fdata)
                    {
                        let clean = s.trim();
                        if clean.len() >= 2
                            && !clean.starts_with('[')
                            && !clean.contains("@F")
                            && !clean.contains("@I")
                            && !clean.contains("@G")
                        {
                            out.push(clean.to_string());
                        }
                    }
                }
            }

            for (_, fdata) in fields {
                scan_behaviors_recursive(&fdata, out);
            }
        } else if let Ok((_, elements)) = parse_chunk_elements(slice) {
            for (_, cdata) in elements {
                scan_behaviors_recursive(&cdata, out);
            }
        }
    }

    scan_behaviors_recursive(data, &mut behaviors);

    if behaviors.is_empty() {
        let mut i = 0;
        while i + 4 <= data.len() {
            if let Some(s) = read_length_prefixed_string(&data[i..]) {
                let clean = s.trim();
                if clean.len() >= 3
                    && !clean.starts_with('[')
                    && !clean.contains("@F")
                    && !clean.contains("@I")
                    && !clean.contains("@G")
                {
                    behaviors.push(clean.to_string());
                }
                i += 4 + s.len();
            } else {
                i += 1;
            }
        }
    }

    behaviors.dedup();
    behaviors
}

pub fn parse_ai_actions(data: &[u8]) -> Vec<ActorAiActionJson> {
    let mut actions = Vec::new();

    fn scan_actions_recursive(slice: &[u8], out: &mut Vec<ActorAiActionJson>) {
        if let Ok((type_id, fields)) = parse_typed_container(slice) {
            let hi = type_id >> 16;
            let mid = (type_id >> 8) & 0xFF;

            if hi == 0x0046 && (mid == 0x47 || mid == 0x07) {
                let mut name = String::new();
                let mut range_val = None;
                let mut sec_val = None;

                for (fid, fdata) in &fields {
                    if (*fid == 20 || *fid == 21)
                        && name.is_empty()
                        && let Some(s) = read_length_prefixed_string(fdata)
                    {
                        let clean = s.trim();
                        if clean.len() >= 2 && !clean.starts_with('[') && !clean.contains("@F") {
                            name = clean.to_string();
                        }
                    }

                    if (*fid == 26 || *fid == 28 || *fid == 30)
                        && fdata.len() >= 4
                        && let Some(f) = parse_f32_safe(fdata)
                        && (0.05..=1000.0).contains(&f)
                    {
                        if range_val.is_none() {
                            range_val = Some(f);
                        } else if sec_val.is_none() {
                            sec_val = Some(f);
                        }
                    }
                }

                if !name.is_empty() {
                    out.push(ActorAiActionJson {
                        action_name: name,
                        range_or_speed: range_val,
                        secondary_value: sec_val,
                        raw_hex: None,
                    });
                }
            }

            for (_, fdata) in fields {
                scan_actions_recursive(&fdata, out);
            }
        } else if let Ok((_, elements)) = parse_chunk_elements(slice) {
            for (_, cdata) in elements {
                scan_actions_recursive(&cdata, out);
            }
        }
    }

    scan_actions_recursive(data, &mut actions);

    if actions.is_empty() {
        let mut i = 0;
        while i + 4 <= data.len() {
            if let Some(s) = read_length_prefixed_string(&data[i..]) {
                let clean = s.trim();
                if clean.len() >= 2 && !clean.starts_with('[') && !clean.contains("@F") {
                    let mut range_val = None;
                    let mut sec_val = None;

                    let search_end = (i + 4 + s.len() + 32).min(data.len());
                    let search_window = &data[i + 4 + s.len()..search_end];
                    for window in search_window.windows(4) {
                        let val = f32::from_le_bytes(window.try_into().unwrap_or_default());
                        if val.is_finite() && !val.is_subnormal() && (0.05..=1000.0).contains(&val)
                        {
                            if range_val.is_none() {
                                range_val = Some(val);
                            } else if sec_val.is_none() {
                                sec_val = Some(val);
                                break;
                            }
                        }
                    }

                    actions.push(ActorAiActionJson {
                        action_name: clean.to_string(),
                        range_or_speed: range_val,
                        secondary_value: sec_val,
                        raw_hex: None,
                    });
                }
                i += 4 + s.len();
            } else {
                i += 1;
            }
        }
    }

    actions.dedup_by(|a, b| a.action_name == b.action_name);
    actions
}
