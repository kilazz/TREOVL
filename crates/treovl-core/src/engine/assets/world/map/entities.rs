//! Placed-entity parsing of an OMP map.
//!
//! The object groups block is a nested list structure, walked here with the
//! strict container model of [`treovl_base::format::list`] (the `parseList` /
//! `parseRecord` of the TowerHeart reference):
//!
//! ```text
//! 21 -> list { 20 -> list { [1] -> list { group records } } }
//! group record (flag 9,0,70,0) -> list {
//!     31 -> name,
//!     32 -> list { [n] -> list { entity records } }
//! }
//! ```
//!
//! An entity record carries its transform in field 20 (position) and 21
//! (quaternion), its template global id in field 11, its id in field 10, its
//! script name in field 12 and, for lights, the light block in field 3080.

use treovl_base::format::list::{
    List, Record, entry_f32, entry_string, entry_u32, parse_list, parse_list_at, parse_record_at,
};

use super::types::*;

/// The object groups chunk of a map: item 21 of the main list.
///
/// `data` may be a whole `.omp` file or an already extracted item-21 chunk.
pub fn object_groups_chunk(data: &[u8]) -> Option<Vec<u8>> {
    if data.starts_with(OMP_MAGIC) {
        let offset = super::package::find_omp_master_table_offset(data);
        let (_, elements) = crate::engine::assets::parse_chunk_elements(&data[offset..]).ok()?;
        elements
            .into_iter()
            .find(|(id, _)| *id == 21)
            .map(|(_, chunk)| chunk)
    } else {
        Some(data.to_vec())
    }
}

/// Walks every object group of an item-21 chunk.
///
/// `group` receives the group index and name; `entity` receives the group
/// index/name and the entity record with the buffer it was parsed from.
/// Returns false when the chunk is not the expected nested list.
pub fn walk_object_groups<G, E>(chunk: &[u8], mut group: G, mut entity: E) -> bool
where
    G: FnMut(u32, &str),
    E: FnMut(u32, &str, &Record, &[u8]),
{
    let Some(outer) = parse_list(chunk, 0) else {
        return false;
    };
    let mut group_index = 0u32;
    for item20 in outer.find_all(20) {
        let Some(wrapper) = parse_list_at(chunk, item20.offset, item20.end) else {
            continue;
        };
        for w in &wrapper.entries {
            let Some(records) = parse_list_at(chunk, w.offset, w.end) else {
                continue;
            };
            for g in &records.entries {
                let Some(record) = parse_record_at(chunk, g.offset, g.end) else {
                    continue;
                };
                let name = record
                    .list
                    .find(31)
                    .and_then(|field| entry_string(field.data(chunk)))
                    .unwrap_or_default();
                group(group_index, &name);
                if let Some(members) = record.list.find(32)
                    && let Some(entity_wrapper) = parse_list_at(chunk, members.offset, members.end)
                {
                    for ew in &entity_wrapper.entries {
                        let Some(entities) = parse_list_at(chunk, ew.offset, ew.end) else {
                            continue;
                        };
                        for e in &entities.entries {
                            if let Some(entity_record) = parse_record_at(chunk, e.offset, e.end) {
                                entity(group_index, &name, &entity_record, chunk);
                            }
                        }
                    }
                }
                group_index += 1;
            }
        }
    }
    true
}

/// Visits every record of a `list -> [n] -> list of records` block, the shape
/// most OMP items share (TowerHeart `forEachWrappedRecord`). Returns false
/// when the block is not such a list.
pub fn for_each_wrapped_record(data: &[u8], mut visit: impl FnMut(&Record, &[u8])) -> bool {
    let Some(outer) = parse_list(data, 0) else {
        return false;
    };
    for wrapper in &outer.entries {
        let Some(records) = parse_list_at(data, wrapper.offset, wrapper.end) else {
            continue;
        };
        for entry in &records.entries {
            if let Some(record) = parse_record_at(data, entry.offset, entry.end) {
                visit(&record, data);
            }
        }
    }
    true
}

fn field<'a>(record: &Record, file: &'a [u8], id: u32) -> Option<&'a [u8]> {
    record.list.find(id).map(|entry| entry.data(file))
}

/// Human label of an entity record class, the same names the type-id table
/// used before the parser walked the groups: a light, an actor, a mechanism.
pub fn entity_category(type_id: u32) -> &'static str {
    match type_id {
        ENTITY_TYPE_SPAWNER_NODE => "SpawnerNode",
        ENTITY_TYPE_TOWER_BLOCK => "TowerBlockMechanism",
        ENTITY_TYPE_TRIGGER_ZONE => "TriggerZone",
        ENTITY_TYPE_ACTOR_NODE => "ActorNode",
        ENTITY_TYPE_DWARF_ACTOR => "DwarfActor",
        ENTITY_TYPE_ENEMY_ACTOR => "EnemyActor",
        ENTITY_TYPE_ENEMY_GROUP => "EnemyGroup",
        ENTITY_TYPE_ZONE_MARKER => "ZoneMarker",
        ENTITY_TYPE_PLAYER_SPAWN_GROUP => "PlayerSpawnGroup",
        id if ENTITY_TYPE_PROP_OBJECTS.contains(&id) => "PropObject",
        id if ENTITY_TYPE_PLACEMENT_OBJECTS.contains(&id) => "PlacementObject",
        id if ENTITY_TYPE_MECHANISMS.contains(&id) => "Mechanism",
        id if ENTITY_TYPE_LIGHT_MARKERS.contains(&id) => "LightMarker",
        _ => "Entity",
    }
}

/// Fields of one raw entry, trying a typed container first and a plain chunk
/// table after: shared with the quest scanner.
pub(super) fn extract_fields_from_entry(chunk: &[u8]) -> (u32, Vec<(u32, Vec<u8>)>) {
    if let Ok((t, f)) = crate::engine::assets::parse_typed_container(chunk) {
        return (t, f);
    }
    if let Ok((_, f)) = crate::engine::assets::parse_chunk_elements(chunk) {
        return (0, f);
    }
    for offset in 1..chunk.len().min(8) {
        if let Ok((t, f)) = crate::engine::assets::parse_typed_container(&chunk[offset..]) {
            return (t, f);
        }
    }
    (0, Vec::new())
}

fn parse_point_light(block: &[u8]) -> Option<MapPointLight> {
    let list: List = parse_list(block, 0)?;
    let mut light = MapPointLight::default();
    let mut any = false;
    for entry in &list.entries {
        let data = entry.data(block);
        match entry.id {
            3020 => {
                light.effect = entry_u32(data).unwrap_or(0) as u8;
                any = true;
            }
            3021 => {
                light.effect_speed = entry_f32(data).unwrap_or(1.0);
                any = true;
            }
            3022 => {
                light.effect_value = entry_f32(data).unwrap_or(0.5);
                any = true;
            }
            3023 => {
                light.quadratic = entry_u32(data).unwrap_or(1) != 0;
                any = true;
            }
            3024 => {
                light.color = entry_u32(data).unwrap_or(0xFF_FFFF);
                any = true;
            }
            3025 if data.len() >= 12 => {
                light.offset = [
                    entry_f32(data).unwrap_or(0.0),
                    entry_f32(&data[4..]).unwrap_or(0.0),
                    entry_f32(&data[8..]).unwrap_or(0.0),
                ];
                any = true;
            }
            3027 => {
                light.radius = entry_f32(data).unwrap_or(10.0);
                any = true;
            }
            _ => {}
        }
    }
    any.then_some(light)
}

fn parse_entity_record(
    group_index: u32,
    group_name: &str,
    record: &Record,
    file: &[u8],
    running: u32,
) -> OmpSpawner {
    let flag = record.flag;
    let id = field(record, file, 10)
        .and_then(entry_u32)
        .unwrap_or(running);
    let template_id = field(record, file, 11)
        .and_then(entry_u32)
        .filter(|id| *id != 0 && *id != u32::MAX);
    let script_name = field(record, file, 12).and_then(entry_string);
    let display_name = field(record, file, 60).and_then(entry_string);
    let name = script_name
        .clone()
        .or_else(|| display_name.clone())
        .unwrap_or_else(|| format!("{group_name}_{running}"));

    let position = field(record, file, 20)
        .filter(|data| data.len() >= 12)
        .map(|data| {
            [
                entry_f32(data).unwrap_or(0.0),
                entry_f32(&data[4..]).unwrap_or(0.0),
                entry_f32(&data[8..]).unwrap_or(0.0),
            ]
        })
        .filter(|p| p.iter().all(|v| v.is_finite()))
        .unwrap_or([0.0; 3]);

    let rotation_raw = field(record, file, 21)
        .filter(|data| data.len() >= 16)
        .map(|data| {
            [
                entry_f32(data).unwrap_or(0.0),
                entry_f32(&data[4..]).unwrap_or(0.0),
                entry_f32(&data[8..]).unwrap_or(0.0),
                entry_f32(&data[12..]).unwrap_or(1.0),
            ]
        })
        .filter(|q| {
            let norm = q.iter().map(|v| v * v).sum::<f32>();
            q.iter().all(|v| v.is_finite()) && (norm - 1.0).abs() < 0.2
        });

    // structure pieces turn by field 61 quarter turns when field 21 is absent
    let quarter_turns = (flag[1] == ENTITY_FAMILY_STRUCTURE)
        .then(|| field(record, file, 61))
        .flatten()
        .and_then(|data| (data.len() == 4).then(|| i32::from_le_bytes(data.try_into().unwrap())));
    let rotation_raw = rotation_raw.or_else(|| {
        quarter_turns.map(|turns| {
            let angle = (turns.rem_euclid(4) as f32) * std::f32::consts::FRAC_PI_2;
            [0.0, (angle * 0.5).sin(), 0.0, (angle * 0.5).cos()]
        })
    });

    let seed = field(record, file, 41).and_then(|data| data.first().copied());
    let link_id = field(record, file, 70).and_then(|data| {
        let list = parse_list(data, 0)?;
        list.find(10).and_then(|entry| entry_u32(entry.data(data)))
    });
    let light = field(record, file, 3080).and_then(parse_point_light);
    let zone_range = (flag == [0, 33, 70, 0])
        .then(|| {
            let start = field(record, file, 63).and_then(entry_f32);
            let end = field(record, file, 64).and_then(entry_f32);
            start.zip(end)
        })
        .flatten();

    let radius = zone_range.map(|(_, end)| end);
    let mesh_ref_ids = field(record, file, 60)
        .filter(|data| data.len() >= 12 && entry_string(data).is_none())
        .and_then(|data| {
            Some([
                entry_u32(data)?,
                entry_u32(&data[4..])?,
                entry_u32(&data[8..])?,
            ])
        });

    OmpSpawner {
        id,
        name,
        category: entity_category(record.type_id()).to_string(),
        position,
        rotation_raw,
        radius,
        group_id: Some(group_index),
        mesh_ref_ids,
        group_name: Some(group_name.to_string()),
        template_ref: template_id.map(|id| (id >> 22, id & 0x003F_FFFF)),
        template_id,
        tag22: field(record, file, 22).and_then(entry_u32),
        tag23: field(record, file, 23).and_then(entry_u32),
        flag,
        display_name,
        seed,
        quarter_turns,
        link_id,
        light,
        zone_range: zone_range.map(|(start, end)| [start, end]),
    }
}

/// Parses every placed entity of an OMP (or of an item-21 chunk).
pub fn parse_omp_spawners(chunk_data: &[u8]) -> Vec<OmpSpawner> {
    let Some(chunk) = object_groups_chunk(chunk_data) else {
        return Vec::new();
    };
    let mut spawners = Vec::new();
    let mut running = 0u32;
    walk_object_groups(
        &chunk,
        |_, _| {},
        |group_index, group_name, record, file| {
            spawners.push(parse_entity_record(
                group_index,
                group_name,
                record,
                file,
                running,
            ));
            running += 1;
        },
    );
    spawners
}

/// Parses the placed entities together with their group names, in file order.
pub fn parse_omp_groups(chunk_data: &[u8]) -> Vec<OmpEntityGroup> {
    let Some(chunk) = object_groups_chunk(chunk_data) else {
        return Vec::new();
    };
    let mut groups: Vec<OmpEntityGroup> = Vec::new();
    let mut pending: Vec<OmpSpawner> = Vec::new();
    let mut running = 0u32;
    walk_object_groups(
        &chunk,
        |index, name| {
            groups.push(OmpEntityGroup {
                index,
                name: name.to_string(),
                entities: Vec::new(),
            })
        },
        |group_index, group_name, record, file| {
            let spawner = parse_entity_record(group_index, group_name, record, file, running);
            running += 1;
            pending.push(spawner);
        },
    );
    for spawner in pending {
        if let Some(group) = groups.get_mut(spawner.group_id.unwrap_or(0) as usize) {
            group.entities.push(spawner);
        }
    }
    groups
}

/// Global template id of a placed entity, when it carries one.
pub fn template_global_id(spawner: &OmpSpawner) -> Option<u32> {
    spawner
        .template_id
        .or_else(|| spawner.template_ref.map(|(hi, lo)| (hi << 22) | lo))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::assets::{build_chunk_from_elements, build_typed_container};
    use crate::engine::format::write_length_prefixed_string;

    fn record(type_id: u32, name: Option<&str>, pos: Option<[f32; 3]>) -> Vec<u8> {
        let mut fields = vec![(10, 7u32.to_le_bytes().to_vec())];
        if let Some(name) = name {
            fields.push((12, write_length_prefixed_string(name)));
        }
        if let Some(pos) = pos {
            let bytes: Vec<u8> = pos.iter().flat_map(|v| v.to_le_bytes()).collect();
            fields.push((20, bytes));
        }
        build_typed_container(type_id, &fields)
    }

    fn sample_chunk() -> Vec<u8> {
        let entities = vec![
            (
                0u32,
                record(0x0046_4638, Some("First"), Some([1.0, 2.0, 3.0])),
            ),
            (
                1,
                record(0x0046_4638, Some("Second"), Some([4.0, 5.0, 6.0])),
            ),
        ];
        let entity_list = build_chunk_from_elements(false, &entities);
        let wrapper = build_chunk_from_elements(false, &[(0, entity_list)]);
        let mut group_fields = vec![(31, write_length_prefixed_string("BASE"))];
        group_fields.push((32, wrapper));
        let group = build_typed_container(0x0046_0009, &group_fields);
        let records = build_chunk_from_elements(false, &[(0, group)]);
        let middle = build_chunk_from_elements(false, &[(0, records)]);
        build_chunk_from_elements(false, &[(20, middle)])
    }

    #[test]
    fn nested_walk_reads_positions() {
        let chunk = sample_chunk();
        let spawners = parse_omp_spawners(&chunk);
        assert_eq!(spawners.len(), 2);
        assert_eq!(spawners[0].name, "First");
        assert_eq!(spawners[0].position, [1.0, 2.0, 3.0]);
        assert_eq!(spawners[1].position, [4.0, 5.0, 6.0]);
        assert_eq!(spawners[0].group_name.as_deref(), Some("BASE"));
        assert_eq!(spawners[0].id, 7);
    }

    #[test]
    fn groups_keep_their_members() {
        let groups = parse_omp_groups(&sample_chunk());
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].name, "BASE");
        assert_eq!(groups[0].entities.len(), 2);
    }

    #[test]
    fn point_light_block_reads_defaults_and_fields() {
        let block = build_chunk_from_elements(
            false,
            &[
                (3024, 0x0000_00FF_u32.to_le_bytes().to_vec()),
                (3027, 12.5f32.to_le_bytes().to_vec()),
            ],
        );
        let light = parse_point_light(&block).expect("light");
        assert_eq!(light.color, 0xFF);
        assert!((light.radius - 12.5).abs() < 1e-6);
        assert!((light.effect_speed - 1.0).abs() < 1e-6);
    }
}
