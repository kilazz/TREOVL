use super::entities::extract_fields_from_entry;
use super::types::*;
use crate::engine::format::read_length_prefixed_string;

pub fn extract_quest_logic(data: &[u8]) -> Vec<QuestConditionJson> {
    let mut quests = Vec::new();
    let q_marker = b"\x08\x11\x46\x00"; // 0x00461108
    let mut pos = 0;

    while let Some(rel) = data[pos..].windows(4).position(|w| w == q_marker) {
        let abs_start = pos + rel;
        let (_, fields) = extract_fields_from_entry(&data[abs_start..]);

        let mut context = String::from("Tower_Narrative");
        let mut lua_condition = String::new();
        let mut event_tag = None;

        for (fid, fdata) in fields {
            match fid {
                20 | 24 => {
                    if let Some(s) = read_length_prefixed_string(&fdata) {
                        context = s;
                    }
                }
                21 => {
                    if let Some(s) = read_length_prefixed_string(&fdata) {
                        lua_condition = s;
                    }
                }
                30 | 31 => {
                    event_tag = read_length_prefixed_string(&fdata);
                }
                _ => {}
            }
        }

        if lua_condition.is_empty() {
            for i in 0..data[abs_start..].len().min(400) {
                if let Some(s) = read_length_prefixed_string(&data[abs_start + i..])
                    && (s.starts_with("if") || s.starts_with("return"))
                {
                    lua_condition = s;
                    break;
                }
            }
        }

        if !lua_condition.is_empty() {
            quests.push(QuestConditionJson {
                context,
                lua_condition,
                event_tag,
            });
        }

        pos = abs_start + 4;
    }

    quests
}
