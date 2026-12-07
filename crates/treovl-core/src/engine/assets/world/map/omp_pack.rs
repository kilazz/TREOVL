//! Byte-exact OMP write-back for placed-entity transforms.
//!
//! Positions are patched in place: the original container tables, field order
//! and padding are preserved, only the twelve bytes of field 20 in selected
//! entity records are overwritten. With an empty edit map the output is
//! byte-identical to the input, which makes this a safe no-op pack for
//! unmodified maps.
//!
//! Renames, removals and additions change the size of length-prefixed fields,
//! so those rebuild the entity lists of the affected object groups (and the
//! group, object-groups and master containers around them). Every unrelated
//! byte is kept as it was.

use std::collections::{HashMap, HashSet};

use anyhow::{Result, bail};
use treovl_base::format::list::{entry_u32, parse_list, parse_list_at, parse_record_at};
use treovl_base::format::write_length_prefixed_string;
use treovl_base::{build_chunk_from_elements, build_typed_container};

use super::package::find_omp_master_table_offset;

/// Rebuild an OMP with new positions for the given entity ids (field 10).
///
/// Returns a byte-exact copy when `positions` is empty.
pub fn pack_omp_with_positions(data: &[u8], positions: &HashMap<u32, [f32; 3]>) -> Result<Vec<u8>> {
    if positions.is_empty() {
        return Ok(data.to_vec());
    }
    let values: HashMap<u32, Vec<f32>> = positions
        .iter()
        .map(|(id, position)| (*id, position.to_vec()))
        .collect();
    patch_entity_fields(data, 20, 12, &values)
}

/// Rebuild an OMP with new rotations for the given entity ids: field 21,
/// the 16-byte quaternion (x, y, z, w). Entities without the field are left
/// untouched, so the output stays byte-exact elsewhere.
pub fn pack_omp_with_rotations(data: &[u8], rotations: &HashMap<u32, [f32; 4]>) -> Result<Vec<u8>> {
    if rotations.is_empty() {
        return Ok(data.to_vec());
    }
    let values: HashMap<u32, Vec<f32>> = rotations
        .iter()
        .map(|(id, rotation)| (*id, rotation.to_vec()))
        .collect();
    patch_entity_fields(data, 21, 16, &values)
}

/// Overwrites one fixed-size float field of selected entity records in place.
fn patch_entity_fields(
    data: &[u8],
    field_id: u32,
    min_size: usize,
    values: &HashMap<u32, Vec<f32>>,
) -> Result<Vec<u8>> {
    let master_offset = find_omp_master_table_offset(data);
    let main = parse_list_at(data, master_offset, data.len())
        .ok_or_else(|| anyhow::anyhow!("OMP main list does not parse"))?;
    let groups = main
        .find(21)
        .map(|entry| entry.data(data))
        .ok_or_else(|| anyhow::anyhow!("OMP has no entity container (element 21)"))?;
    let groups_abs = groups.as_ptr() as usize - data.as_ptr() as usize;

    let mut output = data.to_vec();
    let mut patched = 0usize;
    super::entities::walk_object_groups(
        groups,
        |_, _| {},
        |_, _, record, file| {
            let Some(id) = record.list.find(10).and_then(|f| entry_u32(f.data(file))) else {
                return;
            };
            let Some(value) = values.get(&id) else {
                return;
            };
            let Some(field) = record.list.find(field_id).filter(|f| f.size() >= min_size) else {
                return;
            };
            let start = groups_abs + field.offset;
            for (index, component) in value.iter().enumerate() {
                let at = start + index * 4;
                if at + 4 <= output.len() {
                    output[at..at + 4].copy_from_slice(&component.to_le_bytes());
                }
            }
            patched += 1;
        },
    );
    if patched == 0 && !values.is_empty() {
        bail!("no entity of the OMP carries the requested ids");
    }
    Ok(output)
}

/// A placed entity to append to an object group.
#[derive(Debug, Clone, PartialEq)]
pub struct AddedEntity {
    /// New entity id (field 10); the caller keeps it unique.
    pub id: u32,
    pub name: String,
    pub position: [f32; 3],
    /// Entity record class (`0x0046xxxx`).
    pub type_id: u32,
    /// Index of the object group the entity is appended to (0 = BASE).
    pub group: u32,
    /// Template global id for field 11; `u32::MAX` means none.
    pub template_global_id: u32,
}

/// Rebuild an OMP with renamed, removed and added entities.
///
/// `names` only needs the entities whose name actually changed. Added
/// entities are appended to the object group named by `AddedEntity::group`.
pub fn pack_omp_with_entity_edits(
    data: &[u8],
    names: &HashMap<u32, String>,
    added: &[AddedEntity],
    removed: &[u32],
) -> Result<Vec<u8>> {
    if names.is_empty() && added.is_empty() && removed.is_empty() {
        return Ok(data.to_vec());
    }
    let removed: HashSet<u32> = removed.iter().copied().collect();
    let master_offset = find_omp_master_table_offset(data);
    let master_end = data.len();
    let master = parse_list_at(data, master_offset, master_end)
        .ok_or_else(|| anyhow::anyhow!("OMP main list does not parse"))?;

    let mut new_master: Vec<(u32, Vec<u8>)> = Vec::with_capacity(master.entries.len());
    for entry in &master.entries {
        if entry.id != 21 {
            new_master.push((entry.id, entry.data(data).to_vec()));
            continue;
        }
        let rebuilt = rebuild_groups(entry.data(data), names, added, &removed)
            .ok_or_else(|| anyhow::anyhow!("OMP object groups do not parse"))?;
        new_master.push((entry.id, rebuilt));
    }

    let mut output = Vec::with_capacity(data.len());
    output.extend_from_slice(&data[..master_offset]);
    output.extend_from_slice(&build_chunk_from_elements(false, &new_master));
    Ok(output)
}

/// Rebuilds the item-21 object groups chunk with entity edits applied.
fn rebuild_groups(
    chunk: &[u8],
    names: &HashMap<u32, String>,
    added: &[AddedEntity],
    removed: &HashSet<u32>,
) -> Option<Vec<u8>> {
    let outer = parse_list(chunk, 0)?;
    let mut out_outer: Vec<(u32, Vec<u8>)> = Vec::new();
    for entry in &outer.entries {
        if entry.id != 20 {
            out_outer.push((entry.id, entry.data(chunk).to_vec()));
            continue;
        }
        let wrapper = parse_list_at(chunk, entry.offset, entry.end)?;
        let mut wrapper_entries: Vec<(u32, Vec<u8>)> = Vec::new();
        for w in &wrapper.entries {
            let records = parse_list_at(chunk, w.offset, w.end)?;
            let mut group_entries: Vec<(u32, Vec<u8>)> = Vec::new();
            for (group_index, g) in records.entries.iter().enumerate() {
                let record = parse_record_at(chunk, g.offset, g.end)?;
                let mut fields: Vec<(u32, Vec<u8>)> = Vec::new();
                let mut wrote_members = false;
                for f in &record.list.entries {
                    if f.id != 32 {
                        fields.push((f.id, f.data(chunk).to_vec()));
                        continue;
                    }
                    wrote_members = true;
                    fields.push((
                        32,
                        rebuild_members(
                            chunk,
                            f.offset,
                            f.end,
                            group_index as u32,
                            names,
                            added,
                            removed,
                        )?,
                    ));
                }
                if !wrote_members {
                    let additions = additions_for_group(group_index as u32, added);
                    if !additions.is_empty() {
                        fields.push((32, build_members(&additions)));
                    }
                }
                group_entries.push((g.id, build_typed_container(record.type_id(), &fields)));
            }
            wrapper_entries.push((w.id, build_chunk_from_elements(false, &group_entries)));
        }
        out_outer.push((entry.id, build_chunk_from_elements(false, &wrapper_entries)));
    }
    Some(build_chunk_from_elements(false, &out_outer))
}

/// Rebuilds one field-32 member wrapper: one list of entity records per
/// wrapper entry, with renames/removals applied and additions appended to the
/// first list.
fn rebuild_members(
    chunk: &[u8],
    members_offset: usize,
    members_end: usize,
    group_index: u32,
    names: &HashMap<u32, String>,
    added: &[AddedEntity],
    removed: &HashSet<u32>,
) -> Option<Vec<u8>> {
    let members = parse_list_at(chunk, members_offset, members_end)?;
    let mut out_members: Vec<(u32, Vec<u8>)> = Vec::new();
    let additions = additions_for_group(group_index, added);
    let mut appended = false;
    for m in &members.entries {
        let entities = parse_list_at(chunk, m.offset, m.end)?;
        let mut out_entities: Vec<(u32, Vec<u8>)> = Vec::new();
        for e in &entities.entries {
            let entity = parse_record_at(chunk, e.offset, e.end)?;
            let id = entity
                .list
                .find(10)
                .and_then(|f| entry_u32(f.data(chunk)))
                .unwrap_or(0);
            if removed.contains(&id) {
                continue;
            }
            let mut bytes = e.data(chunk).to_vec();
            if let Some(name) = names.get(&id) {
                let (type_id, mut fields) =
                    crate::engine::assets::parse_typed_container(&bytes).ok()?;
                let encoded = write_length_prefixed_string(name);
                match fields.iter_mut().find(|(fid, _)| *fid == 60) {
                    Some((_, data)) => *data = encoded,
                    None => fields.push((60, encoded)),
                }
                bytes = build_typed_container(type_id, &fields);
            }
            out_entities.push((e.id, bytes));
        }
        if !appended && !additions.is_empty() {
            for entity in &additions {
                out_entities.push((
                    out_entities.len() as u32,
                    build_entity_record(
                        entity.type_id,
                        entity.group,
                        entity.template_global_id,
                        entity.id,
                        &entity.name,
                        entity.position,
                    ),
                ));
            }
            appended = true;
        }
        out_members.push((m.id, build_chunk_from_elements(false, &out_entities)));
    }
    Some(build_chunk_from_elements(false, &out_members))
}

/// Wraps added entity records in a fresh field-32 member list.
fn build_members(additions: &[&AddedEntity]) -> Vec<u8> {
    let entities: Vec<(u32, Vec<u8>)> = additions
        .iter()
        .enumerate()
        .map(|(place, entity)| {
            (
                place as u32,
                build_entity_record(
                    entity.type_id,
                    entity.group,
                    entity.template_global_id,
                    entity.id,
                    &entity.name,
                    entity.position,
                ),
            )
        })
        .collect();
    let entity_list = build_chunk_from_elements(false, &entities);
    build_chunk_from_elements(false, &[(0u32, entity_list)])
}

fn additions_for_group(group_index: u32, added: &[AddedEntity]) -> Vec<&AddedEntity> {
    added
        .iter()
        .filter(|entity| entity.group == group_index)
        .collect()
}

/// Builds one placed-entity record: field 10 id, 11 template, 20 position and
/// 60 name.
pub fn build_entity_record(
    type_id: u32,
    _group: u32,
    template_global_id: u32,
    id: u32,
    name: &str,
    position: [f32; 3],
) -> Vec<u8> {
    let pos: Vec<u8> = position.iter().flat_map(|v| v.to_le_bytes()).collect();
    let fields = vec![
        (10, id.to_le_bytes().to_vec()),
        (11, template_global_id.to_le_bytes().to_vec()),
        (20, pos),
        (60, write_length_prefixed_string(name)),
    ];
    build_typed_container(type_id, &fields)
}

/// Rename entities without adding or removing any.
pub fn pack_omp_with_names(data: &[u8], names: &HashMap<u32, String>) -> Result<Vec<u8>> {
    pack_omp_with_entity_edits(data, names, &[], &[])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::assets::world::map::parse_omp_spawners;

    fn player_map() -> Option<Vec<u8>> {
        let root = treovl_base::data::test_game_root();
        std::fs::read(root.join("Maps/PlayerMap.omp")).ok()
    }

    #[test]
    fn empty_edit_map_is_byte_exact() {
        let Some(data) = player_map() else {
            return;
        };
        let packed = pack_omp_with_positions(&data, &HashMap::new()).expect("no-op pack");
        assert_eq!(packed, data);
    }

    #[test]
    fn name_edit_repacks_and_parses() {
        let Some(data) = player_map() else {
            return;
        };
        let before = parse_omp_spawners(&data);
        let Some(target) = before
            .iter()
            .find(|s| !s.name.is_empty() && s.group_id.is_some())
        else {
            return;
        };
        let mut edits = HashMap::new();
        edits.insert(target.id, "RENAMED_ENTITY_LONG".to_string());
        let packed = pack_omp_with_names(&data, &edits).expect("name pack");
        let after = parse_omp_spawners(&packed);
        assert_eq!(after.len(), before.len());
        let renamed = after
            .iter()
            .find(|s| s.id == target.id)
            .expect("entity survives");
        assert_eq!(renamed.name, "RENAMED_ENTITY_LONG");
        assert_eq!(renamed.position, target.position);
    }

    #[test]
    fn added_entity_is_created_and_removed_entity_disappears() {
        let Some(data) = player_map() else {
            return;
        };
        let before = parse_omp_spawners(&data);
        let Some(victim) = before.first().map(|s| s.id) else {
            return;
        };
        let new_id = before.iter().map(|s| s.id).max().unwrap_or(0) + 1;
        let global = 0x1234_5678u32;
        let added = vec![AddedEntity {
            id: new_id,
            name: "ADDED_ENTITY".to_string(),
            position: [4.0, 5.0, 6.0],
            type_id: crate::engine::assets::world::map::ENTITY_TYPE_SPAWNER_NODE,
            group: 0,
            template_global_id: global,
        }];
        let packed = pack_omp_with_entity_edits(
            &data,
            &HashMap::new(),
            &added,
            std::slice::from_ref(&victim),
        )
        .expect("entity edit pack");
        let after = parse_omp_spawners(&packed);
        assert_eq!(after.len(), before.len());
        assert!(!after.iter().any(|s| s.id == victim));
        let added = after.iter().find(|s| s.id == new_id).expect("added entity");
        assert_eq!(added.name, "ADDED_ENTITY");
        assert_eq!(added.position, [4.0, 5.0, 6.0]);
        assert_eq!(
            added.template_ref,
            Some((global >> 22, global & 0x003F_FFFF))
        );
        assert_eq!(added.group_id, Some(0));
    }

    #[test]
    fn position_edit_preserves_every_other_byte() {
        let Some(data) = player_map() else {
            return;
        };
        let before = parse_omp_spawners(&data);
        let Some(target) = before.iter().find(|s| s.position != [0.0; 3]).map(|s| s.id) else {
            return;
        };
        let mut edits = HashMap::new();
        edits.insert(target, [1.0, 2.0, 3.0]);
        let packed = pack_omp_with_positions(&data, &edits).expect("position pack");
        assert_eq!(packed.len(), data.len());
        let differences = packed
            .iter()
            .zip(data.iter())
            .filter(|(a, b)| a != b)
            .count();
        assert!(
            differences > 0 && differences <= 12,
            "{differences} bytes differ"
        );
        let after = parse_omp_spawners(&packed);
        assert!(
            after
                .iter()
                .any(|s| s.id == target && s.position == [1.0, 2.0, 3.0])
        );
    }

    #[test]
    fn rotation_edit_patches_field_21() {
        let Some(data) = player_map() else {
            return;
        };
        let before = parse_omp_spawners(&data);
        let Some(target) = before
            .iter()
            .find(|s| s.rotation_raw.is_some())
            .map(|s| s.id)
        else {
            return;
        };
        let half = std::f32::consts::FRAC_1_SQRT_2;
        let rotation = [0.0, half, 0.0, half];
        let mut edits = HashMap::new();
        edits.insert(target, rotation);
        let packed = pack_omp_with_rotations(&data, &edits).expect("rotation pack");
        assert_eq!(packed.len(), data.len());
        let after = parse_omp_spawners(&packed);
        let raw = after
            .iter()
            .find(|s| s.id == target)
            .and_then(|s| s.rotation_raw)
            .expect("rotation survives");
        for (value, expected) in raw.iter().zip(rotation.iter()) {
            assert!((value - expected).abs() < 1e-5);
        }
    }

    #[test]
    fn empty_rotation_map_is_byte_exact() {
        let Some(data) = player_map() else {
            return;
        };
        let packed = pack_omp_with_rotations(&data, &HashMap::new()).expect("no-op pack");
        assert_eq!(packed, data);
    }
}
