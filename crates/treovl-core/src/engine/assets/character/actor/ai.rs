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

fn is_plausible_action_name(name: &str) -> bool {
    let lower = name.to_lowercase();
    if lower.ends_with(".tif") || lower.ends_with(".dds") || lower.ends_with(".png") {
        return false;
    }
    let bone_markers = [
        "wrist", "finger", "shoulder", "elbow", "knee", "l_ball", "r_ball", "head", "neck",
        "spine", "thigh", "calf", "foot", "hand", "_l", "_r",
    ];
    if bone_markers.iter().any(|m| lower.contains(m)) {
        return false;
    }
    let action_markers = [
        "spell", "attack", "move", "cast", "fire", "bolt", "flame", "rage", "slide", "jump",
        "strike", "charge", "throw", "hit", "block", "dodge", "run", "walk", "skill", "knock",
        "passive", "down",
    ];
    action_markers.iter().any(|m| lower.contains(m))
}

#[derive(Debug, Default)]
pub struct ParsedAiActions {
    pub actions: Vec<ActorAiActionJson>,
    pub discarded: Vec<DiscardedAiCandidate>,
}

fn record_discarded(
    discarded: &mut Vec<DiscardedAiCandidate>,
    kind: &str,
    value: String,
    reason: &str,
    offset: Option<usize>,
) {
    discarded.push(DiscardedAiCandidate {
        kind: kind.to_string(),
        value,
        reason: reason.to_string(),
        offset,
    });
}

pub fn parse_ai_actions_detailed(data: &[u8]) -> ParsedAiActions {
    let mut result = ParsedAiActions::default();

    fn scan_actions_recursive(slice: &[u8], result: &mut ParsedAiActions) {
        if let Ok((type_id, fields)) = parse_typed_container(slice) {
            let hi = type_id >> 16;
            let mid = (type_id >> 8) & 0xFF;

            if hi == 0x0046 && (mid == 0x47 || mid == 0x07) {
                let mut name = String::new();
                let mut range_val = None;
                let mut sec_val = None;

                for (fid, fdata) in &fields {
                    if (*fid == 20 || *fid == 21)
                        && let Some(s) = read_length_prefixed_string(fdata)
                    {
                        let clean = s.trim();
                        if clean.len() >= 2 && !clean.starts_with('[') && !clean.contains("@F") {
                            if is_plausible_action_name(clean) {
                                if name.is_empty() {
                                    name = clean.to_string();
                                }
                            } else {
                                let reason = if clean.to_lowercase().ends_with(".tif")
                                    || clean.to_lowercase().ends_with(".dds")
                                    || clean.to_lowercase().ends_with(".png")
                                {
                                    "image_name"
                                } else {
                                    "bone_or_non_action_name"
                                };
                                record_discarded(
                                    &mut result.discarded,
                                    "string",
                                    clean.to_string(),
                                    reason,
                                    None,
                                );
                            }
                        }
                    }

                    if (*fid == 26 || *fid == 28 || *fid == 30)
                        && fdata.len() >= 4
                        && let Some(f) = parse_f32_safe(fdata)
                    {
                        if (0.05..=50.0).contains(&f) {
                            if range_val.is_none() {
                                range_val = Some(f);
                            } else if sec_val.is_none() {
                                sec_val = Some(f);
                            }
                        } else {
                            record_discarded(
                                &mut result.discarded,
                                "f32",
                                f.to_string(),
                                "implausible_action_value",
                                Some(*fid as usize),
                            );
                        }
                    }
                }

                if !name.is_empty() {
                    result.actions.push(ActorAiActionJson {
                        action_name: name,
                        range_or_speed: range_val,
                        secondary_value: sec_val,
                        raw_hex: None,
                    });
                }
            }

            for (_, fdata) in fields {
                scan_actions_recursive(&fdata, result);
            }
        } else if let Ok((_, elements)) = parse_chunk_elements(slice) {
            for (_, cdata) in elements {
                scan_actions_recursive(&cdata, result);
            }
        }
    }

    scan_actions_recursive(data, &mut result);

    if result.actions.is_empty() {
        let mut i = 0;
        while i + 4 <= data.len() {
            if let Some(s) = read_length_prefixed_string(&data[i..]) {
                let clean = s.trim();
                if clean.len() >= 2 && !clean.starts_with('[') && !clean.contains("@F") {
                    if !is_plausible_action_name(clean) {
                        let reason = if clean.to_lowercase().ends_with(".tif")
                            || clean.to_lowercase().ends_with(".dds")
                            || clean.to_lowercase().ends_with(".png")
                        {
                            "image_name"
                        } else {
                            "bone_or_non_action_name"
                        };
                        record_discarded(
                            &mut result.discarded,
                            "string",
                            clean.to_string(),
                            reason,
                            Some(i),
                        );
                    } else {
                        let mut range_val = None;
                        let mut sec_val = None;
                        let search_end = (i + 4 + s.len() + 32).min(data.len());
                        let search_window = &data[i + 4 + s.len()..search_end];
                        for (offset, window) in search_window.windows(4).enumerate() {
                            let abs = i + 4 + s.len() + offset;
                            if abs % 4 != 0 {
                                continue;
                            }
                            let val = f32::from_le_bytes(window.try_into().unwrap_or_default());
                            if val.is_finite() && !val.is_subnormal() {
                                if (0.05..=50.0).contains(&val) {
                                    if range_val.is_none() {
                                        range_val = Some(val);
                                    } else if sec_val.is_none() {
                                        sec_val = Some(val);
                                        break;
                                    }
                                } else {
                                    record_discarded(
                                        &mut result.discarded,
                                        "f32",
                                        val.to_string(),
                                        "implausible_action_value",
                                        Some(abs),
                                    );
                                }
                            }
                        }
                        result.actions.push(ActorAiActionJson {
                            action_name: clean.to_string(),
                            range_or_speed: range_val,
                            secondary_value: sec_val,
                            raw_hex: None,
                        });
                    }
                }
                i += 4 + s.len();
            } else {
                i += 1;
            }
        }
    }

    result
        .actions
        .dedup_by(|a, b| a.action_name == b.action_name);
    result
}

pub fn parse_ai_actions(data: &[u8]) -> Vec<ActorAiActionJson> {
    parse_ai_actions_detailed(data).actions
}
