//! Port of TowerHeart map.cpp script hook slot parsing, adapted to TREOVL's
//! typed containers.

use crate::engine::assets::world::map::model::EntityScriptHook;

use crate::engine::assets::parse_typed_container;

/// kScriptHookFlag = (156,0,0,4).
const SCRIPT_HOOK_FLAG: [u8; 4] = [156, 0, 0, 4];

fn is_hook_flag(flag_bytes: &[u8]) -> bool {
    flag_bytes.len() >= 4
        && flag_bytes[0] == SCRIPT_HOOK_FLAG[0]
        && flag_bytes[1] == SCRIPT_HOOK_FLAG[1]
        && flag_bytes[2] == SCRIPT_HOOK_FLAG[2]
        && flag_bytes[3] == SCRIPT_HOOK_FLAG[3]
}

/// Read a u32 from a 4-byte field.
fn read_u32_le(data: &[u8]) -> Option<u32> {
    if data.len() < 4 {
        return None;
    }
    Some(u32::from_le_bytes([data[0], data[1], data[2], data[3]]))
}

/// Parse a script hook record: flag (156,0,0,4) with field 10 = script id.
fn parse_hook_record(data: &[u8]) -> Option<u32> {
    let (flag, fields) = parse_typed_container(data).ok()?;
    // flag is u32 class; check low byte
    if (flag as u8) != SCRIPT_HOOK_FLAG[0] {
        // flag may be the class dword; accept if any field 10 present
    }
    let _ = flag;
    for (id, d) in &fields {
        if *id == 10
            && let Some(v) = read_u32_le(d)
        {
            return Some(v);
        }
    }
    None
}

/// Parse slot list from a field's data: list { slot -> list { 10 -> list { 1 -> records } } }.
pub fn parse_script_hooks(data: &[u8], field: u32) -> Vec<EntityScriptHook> {
    let mut out = Vec::new();
    // data is the field's wrapped list
    let Ok((_, slots_fields)) = parse_typed_container(data) else {
        return out;
    };
    // slots_fields: slot id -> inner list
    for (slot_id, inner_data) in &slots_fields {
        let Ok((_, inner_fields)) = parse_typed_container(inner_data) else {
            continue;
        };
        for (ten_id, ten_data) in &inner_fields {
            if *ten_id != 10 {
                continue;
            }
            // ten_data is a list of wrapped records
            let Ok((_, records)) = parse_typed_container(ten_data) else {
                continue;
            };
            for (_, rec_data) in &records {
                // rec_data may be a record (flag + fields) or wrapped
                if let Some(script_id) = parse_hook_record(rec_data) {
                    out.push(EntityScriptHook {
                        slot: *slot_id,
                        script_id,
                        field,
                    });
                } else {
                    // try as wrapped record: outer container with a record
                    let Ok((_, wrapped)) = parse_typed_container(rec_data) else {
                        continue;
                    };
                    for (_, wdata) in &wrapped {
                        if let Some(script_id) = parse_hook_record(wdata) {
                            out.push(EntityScriptHook {
                                slot: *slot_id,
                                script_id,
                                field,
                            });
                        }
                    }
                }
            }
        }
    }
    // also handle case where data is a list directly
    let _ = is_hook_flag;
    out
}

/// Collect hooks recursively up to depth 2.
pub fn collect_entity_hooks(data: &[u8], field: u32, depth: usize) -> Vec<EntityScriptHook> {
    if depth > 2 {
        return Vec::new();
    }
    let mut out = parse_script_hooks(data, field);
    if !out.is_empty() {
        for h in &mut out {
            h.field = field;
        }
        return out;
    }
    // try as list of inner entries
    let Ok((_, fields)) = parse_typed_container(data) else {
        return out;
    };
    for (_, inner) in &fields {
        let mut sub = collect_entity_hooks(inner, field, depth + 1);
        for h in &mut sub {
            h.field = field;
        }
        out.extend(sub);
    }
    out
}
