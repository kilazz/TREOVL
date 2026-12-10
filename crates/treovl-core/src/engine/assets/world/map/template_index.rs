//! Minimal map template/pack resolution abstraction ported from TowerHeart
//! (`src/formats/map/placement.hpp` + TemplateIndex). Kept as pure functions
//! on primitive TREOVL types so it does not depend on TowerHeart's full
//! ObjectTemplate/TemplateIndex implementation.

use crate::engine::assets::world::map::model::EntityFamily;
use std::collections::HashMap;

/// A placed structure with a numeric state (e.g. intact/destroyed).
#[derive(Debug, Clone, Default)]
pub struct MapStructure {
    pub name: String,
    pub state: u32,
}

/// Count how many structures are in each state.
pub fn structure_state_counts(structures: &[MapStructure]) -> HashMap<u32, usize> {
    let mut counts = HashMap::new();
    for s in structures {
        *counts.entry(s.state).or_insert(0) += 1;
    }
    counts
}

/// Resolve the pack name that holds a given model, given a list of
/// (model_name, pack_name) pairs.
pub fn model_pack_for<'a>(pairs: &'a [(String, String)], model: &str) -> Option<&'a str> {
    pairs
        .iter()
        .find(|(m, _)| m == model)
        .map(|(_, p)| p.as_str())
}

/// Resolve pack names for a list of global ids, given a (global_id, pack_name)
/// lookup table.
pub fn packs_for_global_id(lookup: &[(u32, String)], ids: &[u32]) -> Vec<String> {
    let mut out = Vec::new();
    for id in ids {
        if let Some((_, pack)) = lookup.iter().find(|(g, _)| g == id)
            && !out.contains(pack)
        {
            out.push(pack.clone());
        }
    }
    out
}

/// Resolve pack names referenced by a resource table (list of global ids).
pub fn packs_of_resource_table(lookup: &[(u32, String)], table: &[u32]) -> Vec<String> {
    packs_for_global_id(lookup, table)
}

/// Field ids for template records (TowerHeart templateField).
pub mod template_field {
    pub const CHUNK: u32 = 20;
    pub const NAME: u32 = 21;
    pub const GLOBAL_ID: u32 = 22;
    pub const ITEM_MODEL: u32 = 30;
    pub const MODEL: u32 = 31;
    pub const VIEW_DISTANCE: u32 = 33;
    pub const FADE_DISTANCE: u32 = 34;
    pub const SCALE_MIN: u32 = 36;
    pub const SCALE_MAX: u32 = 37;
    pub const STRUCTURE_MODEL: u32 = 50;
    pub const SPAWNER_MODEL: u32 = 67;
    pub const STATES: u32 = 70;
    pub const FIRST_STATE: u32 = 40;
    pub const STATE_MODEL: u32 = 42;
}

/// Fields that may name the drawable record, most specific first.
pub fn model_fields_of(family: EntityFamily) -> [u32; 2] {
    match family {
        EntityFamily::Item => [template_field::ITEM_MODEL, 0],
        EntityFamily::Spawner => [template_field::SPAWNER_MODEL, 0],
        EntityFamily::Structure => [template_field::STRUCTURE_MODEL, 0],
        EntityFamily::LightOrZone | EntityFamily::DestructibleProp => {
            [template_field::MODEL, template_field::ITEM_MODEL]
        }
        EntityFamily::Object => [template_field::MODEL, 0],
        _ => [0, 0],
    }
}

#[derive(Debug, Clone, Default)]
pub struct TemplateRecord {
    pub chunk: String,
    pub name: String,
    pub global_id: u32,
    pub model_refs: Vec<String>,
    /// Field 70 entries 40..47: the model link of each structure/prop state.
    pub states: Vec<(String, String)>,
    pub view_distance: f32,
    pub fade_distance: f32,
    pub scale_min: f32,
    pub scale_max: f32,
    pub state_count: usize,
}

impl TemplateRecord {
    /// The model chunk a piece shows in `state`: the state's own link when it
    /// has one, else the template model.
    pub fn model_of_state(&self, state: Option<i32>) -> Option<&str> {
        if let Some(state) = state
            && let Some((chunk, _)) = self.states.get(state.max(0) as usize)
            && !chunk.is_empty()
        {
            return Some(chunk);
        }
        self.model_refs.first().map(String::as_str)
    }
}

fn read_f32_le(bytes: &[u8], off: usize) -> f32 {
    if off + 4 > bytes.len() {
        return 0.0;
    }
    f32::from_le_bytes([bytes[off], bytes[off + 1], bytes[off + 2], bytes[off + 3]])
}

/// Read a model link `{20 chunk, 21 name}` stored as a plain list in a field.
fn model_link_of(field_data: &[u8]) -> (String, String) {
    use treovl_base::format::list::{entry_string, parse_list};
    let mut chunk = String::new();
    let mut name = String::new();
    if let Some(list) = parse_list(field_data, 0) {
        for entry in &list.entries {
            let data = entry.data(field_data);
            match entry.id {
                20 => chunk = entry_string(data).unwrap_or_default(),
                21 => name = entry_string(data).unwrap_or_default(),
                _ => {}
            }
        }
    }
    (chunk, name)
}

/// Parse a template record from its class and a list of (field_id, data) pairs.
///
/// The distance and scale fields (33/34/36/37) only carry those meanings for
/// the Object and DestructibleProp families; other families keep unrelated
/// numbers there, which used to shrink placed objects to nothing.
/// A template text field: a 4-byte little-endian length followed by the
/// bytes, or the plain bytes. Trailing NULs are dropped either way.
fn field_text(data: &[u8]) -> String {
    let mut end = data.len();
    while end > 0 && data[end - 1] == 0 {
        end -= 1;
    }
    let trimmed = &data[..end];
    if trimmed.len() > 4 {
        let len = u32::from_le_bytes(trimmed[..4].try_into().unwrap()) as usize;
        if len + 4 == trimmed.len() && !trimmed[4..].contains(&0) {
            return String::from_utf8_lossy(&trimmed[4..]).to_string();
        }
    }
    String::from_utf8_lossy(trimmed).to_string()
}

pub fn parse_template_record(type_id: u32, fields: &[(u32, Vec<u8>)]) -> Option<TemplateRecord> {
    let family = ((type_id >> 8) & 0xFF) as u8;
    let carries_distances = family == 70 || family == 48;
    let mut tr = TemplateRecord::default();
    let mut found = false;
    for (id, data) in fields {
        match *id {
            template_field::CHUNK => {
                tr.chunk = field_text(data);
                found = true;
            }
            template_field::NAME => {
                tr.name = field_text(data);
            }
            template_field::GLOBAL_ID => {
                if data.len() >= 4 {
                    tr.global_id = u32::from_le_bytes([data[0], data[1], data[2], data[3]]);
                }
            }
            template_field::VIEW_DISTANCE if carries_distances => {
                tr.view_distance = read_f32_le(data, 0);
            }
            template_field::FADE_DISTANCE if carries_distances => {
                tr.fade_distance = read_f32_le(data, 0);
            }
            template_field::SCALE_MIN if carries_distances => {
                tr.scale_min = read_f32_le(data, 0);
            }
            template_field::SCALE_MAX if carries_distances => {
                tr.scale_max = read_f32_le(data, 0);
            }
            template_field::ITEM_MODEL
            | template_field::MODEL
            | template_field::STRUCTURE_MODEL
            | template_field::SPAWNER_MODEL => {
                let (chunk, name) = model_link_of(data);
                if !chunk.is_empty() || !name.is_empty() {
                    tr.model_refs
                        .push(if chunk.is_empty() { name } else { chunk });
                }
            }
            template_field::STATES => {
                // 40..47: one model link {20 chunk, 21 name} per state. A
                // light template keeps its light block here instead, which
                // has none of those entry ids and leaves the list empty.
                if let Some(list) = treovl_base::format::list::parse_list(data, 0) {
                    for index in 0..8u32 {
                        let state = list
                            .find(template_field::FIRST_STATE + index)
                            .and_then(|entry| {
                                let link = treovl_base::format::list::parse_list_at(
                                    data,
                                    entry.offset,
                                    entry.end,
                                )?;
                                let chunk = link
                                    .find(20)
                                    .and_then(|e| {
                                        treovl_base::format::list::entry_string(e.data(data))
                                    })
                                    .unwrap_or_default();
                                let name = link
                                    .find(21)
                                    .and_then(|e| {
                                        treovl_base::format::list::entry_string(e.data(data))
                                    })
                                    .unwrap_or_default();
                                Some((chunk, name))
                            })
                            .unwrap_or_default();
                        tr.states.push(state);
                    }
                    tr.state_count = tr
                        .states
                        .iter()
                        .filter(|(chunk, name)| !chunk.is_empty() || !name.is_empty())
                        .count();
                }
            }
            _ => {}
        }
    }
    if found || tr.global_id != 0 || !tr.name.is_empty() {
        Some(tr)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_states() {
        let s = vec![
            MapStructure {
                name: "a".into(),
                state: 0,
            },
            MapStructure {
                name: "b".into(),
                state: 1,
            },
            MapStructure {
                name: "c".into(),
                state: 0,
            },
        ];
        let c = structure_state_counts(&s);
        assert_eq!(c.get(&0), Some(&2));
        assert_eq!(c.get(&1), Some(&1));
    }

    #[test]
    fn parses_template_fields() {
        let fields = vec![
            (20u32, b"MODELS\\CHEST".to_vec()),
            (21, b"Chest".to_vec()),
            (22, 7u32.to_le_bytes().to_vec()),
            (33, 100f32.to_le_bytes().to_vec()),
            (34, 200f32.to_le_bytes().to_vec()),
            (36, 0.5f32.to_le_bytes().to_vec()),
            (37, 2.0f32.to_le_bytes().to_vec()),
        ];
        let r = parse_template_record(0x0000_4607, &fields).expect("record");
        assert_eq!(r.chunk, "MODELS\\CHEST");
        assert_eq!(r.name, "Chest");
        assert_eq!(r.global_id, 7);
        assert_eq!(r.view_distance, 100.0);
        assert_eq!(r.fade_distance, 200.0);
        assert_eq!(r.scale_min, 0.5);
        assert_eq!(r.scale_max, 2.0);
    }

    #[test]
    fn strips_length_prefix_from_text_fields() {
        let prefixed = |text: &str| {
            let mut out = (text.len() as u32).to_le_bytes().to_vec();
            out.extend_from_slice(text.as_bytes());
            out.push(0);
            out
        };
        let fields = vec![
            (20u32, prefixed("MODELS\\GOAT")),
            (21, prefixed("Goat_Pen_LOD_A")),
            (22, 9u32.to_le_bytes().to_vec()),
        ];
        let r = parse_template_record(0x0000_4607, &fields).expect("record");
        assert_eq!(r.chunk, "MODELS\\GOAT");
        assert_eq!(r.name, "Goat_Pen_LOD_A");
    }

    #[test]
    fn parses_state_model_links() {
        use crate::engine::assets::build_chunk_from_elements;
        let link = |name: &str| {
            let mut chunk = (name.len() as u32).to_le_bytes().to_vec();
            chunk.extend_from_slice(name.as_bytes());
            build_chunk_from_elements(false, &[(20, chunk.clone()), (21, chunk)])
        };
        let states = build_chunk_from_elements(
            false,
            &[
                (40, link("STATE0")),
                (41, link("STATE1")),
                (42, link("STATE2")),
            ],
        );
        let fields = vec![
            (20u32, b"MODELS\\WALL".to_vec()),
            (22, 5u32.to_le_bytes().to_vec()),
            (70, states),
        ];
        let record = parse_template_record(0x0000_4607, &fields).expect("record");
        assert_eq!(record.states.len(), 8);
        assert_eq!(record.state_count, 3);
        assert_eq!(record.model_of_state(Some(1)), Some("STATE1"));
        assert_eq!(record.model_of_state(Some(7)), None);
    }

    #[test]
    fn model_pack() {
        let pairs = vec![("chest".to_string(), "props.prp".to_string())];
        assert_eq!(model_pack_for(&pairs, "chest"), Some("props.prp"));
        assert_eq!(model_pack_for(&pairs, "missing"), None);
    }

    #[test]
    fn packs_for_ids() {
        let lookup = vec![(1u32, "a.prp".to_string()), (2, "b.prp".to_string())];
        let out = packs_for_global_id(&lookup, &[1, 2, 1]);
        assert_eq!(out, vec!["a.prp".to_string(), "b.prp".to_string()]);
    }

    #[test]
    fn packs_of_table() {
        let lookup = vec![(7u32, "x.prp".to_string())];
        assert_eq!(
            packs_of_resource_table(&lookup, &[7]),
            vec!["x.prp".to_string()]
        );
    }
}
