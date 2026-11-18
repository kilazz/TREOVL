use super::types::*;
use crate::engine::assets::{
    build_chunk_from_elements_with_endian, parse_chunk_elements, parse_typed_container,
};
pub use crate::engine::format::parse_f32_safe;
use crate::engine::format::{Endian, read_length_prefixed_string};

pub(super) fn extract_equipment_string(data: &[u8]) -> Option<String> {
    if let Some(s) = read_length_prefixed_string(data)
        && !s.is_empty()
        && (!s.starts_with('[') || s.starts_with("[REPLACE]"))
        && !s.contains('\\')
        && s != "dummy"
    {
        return Some(s);
    }
    if let Ok((_, elements)) = parse_chunk_elements(data) {
        for (_, chunk) in elements {
            if let Some(s) = extract_equipment_string(&chunk) {
                return Some(s);
            }
        }
    }
    if let Ok((_, elements)) = parse_typed_container(data) {
        for (_, chunk) in elements {
            if let Some(s) = extract_equipment_string(&chunk) {
                return Some(s);
            }
        }
    }
    None
}

pub fn parse_alert_distance(chunk: &[u8]) -> Option<f32> {
    if let Ok((_, sub)) = parse_chunk_elements(chunk) {
        for (sid, sdata) in sub {
            if sid == 34 && sdata.len() >= 4 {
                return parse_f32_safe(&sdata);
            }
        }
    }
    if chunk.len() >= 7 {
        return parse_f32_safe(&chunk[3..7]);
    }
    None
}

pub fn build_alert_distance(dist: f32, endian: Endian) -> Vec<u8> {
    let sub = vec![(34, endian.f32_to_bytes(dist).to_vec())];
    build_chunk_from_elements_with_endian(false, &sub, endian)
}

pub fn parse_ragdoll_config(data: &[u8]) -> Option<ActorRagdollConfigJson> {
    if let Ok((_, elements)) = parse_chunk_elements(data) {
        let mut cfg = ActorRagdollConfigJson::default();
        for (id, val) in elements {
            match id {
                30 if !val.is_empty() => cfg.ragdoll_mode = Some(val[0]),
                31 if val.len() >= 4 => cfg.blend_time_sec = parse_f32_safe(&val),
                34 if !val.is_empty() => cfg.ragdoll_flags = Some(val[0]),
                35 if val.len() >= 4 => {
                    cfg.impact_reaction_mode =
                        Some(u32::from_le_bytes(val[0..4].try_into().unwrap_or_default()))
                }
                _ => {}
            }
        }
        return Some(cfg);
    }
    None
}

pub fn build_ragdoll_config(cfg: &ActorRagdollConfigJson, endian: Endian) -> Vec<u8> {
    let mut sub = Vec::new();
    sub.push((30, vec![cfg.ragdoll_mode.unwrap_or(0)]));
    if let Some(t) = cfg.blend_time_sec {
        sub.push((31, endian.f32_to_bytes(t).to_vec()));
    }
    sub.push((34, vec![cfg.ragdoll_flags.unwrap_or(2)]));
    sub.push((
        35,
        endian
            .u32_to_bytes(cfg.impact_reaction_mode.unwrap_or(0))
            .to_vec(),
    ));
    build_chunk_from_elements_with_endian(false, &sub, endian)
}

pub fn parse_collision_filter(data: &[u8]) -> Option<ActorCollisionFilterJson> {
    if let Ok((_, elements)) = parse_chunk_elements(data) {
        let mut f = ActorCollisionFilterJson::default();
        for (id, val) in elements {
            match id {
                42 if !val.is_empty() => f.layer_mask_a = val[0],
                43 if !val.is_empty() => f.layer_mask_b = val[0],
                _ => {}
            }
        }
        return Some(f);
    }
    None
}

pub fn build_collision_filter(f: &ActorCollisionFilterJson, endian: Endian) -> Vec<u8> {
    let sub = vec![(42, vec![f.layer_mask_a]), (43, vec![f.layer_mask_b])];
    build_chunk_from_elements_with_endian(false, &sub, endian)
}
