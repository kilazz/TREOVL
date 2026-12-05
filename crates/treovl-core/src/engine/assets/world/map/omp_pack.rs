//! Byte-exact OMP write-back for placed-entity transforms.
//!
//! The original container tables, field order and padding are preserved: only
//! the twelve bytes of field 20 (position) in selected entity records are
//! overwritten. With an empty edit map the output is byte-identical to the
//! input, which makes this a safe no-op pack for unmodified maps.

use std::collections::HashMap;

use anyhow::{Result, bail};

use super::package::find_omp_master_table_offset;
use crate::engine::assets::parse_typed_container;
use crate::engine::format::{extract_slices_from_table, parse_raw_container_table};

/// Rebuild an OMP with new positions for the given entity indices.
///
/// Returns a byte-exact copy when `positions` is empty.
pub fn pack_omp_with_positions(data: &[u8], positions: &HashMap<u32, [f32; 3]>) -> Result<Vec<u8>> {
    if positions.is_empty() {
        return Ok(data.to_vec());
    }
    let master_offset = find_omp_master_table_offset(data);
    let master_table = parse_raw_container_table(data, master_offset, true)?;
    let master = extract_slices_from_table(data, &master_table);
    let Some((_, _, spawner_blob)) = master.iter().find(|(id, _, _)| *id == 21) else {
        bail!("OMP has no entity container (element 21)");
    };
    let spawner_abs = offset_in(spawner_blob, data);

    let spawner_table = parse_raw_container_table(spawner_blob, 0, false)?;
    let spawner = extract_slices_from_table(spawner_blob, &spawner_table);
    let Some((_, _, entity_blob)) = spawner.iter().find(|(id, _, _)| *id == 20) else {
        bail!("OMP entity container has no entity table");
    };
    let entity_abs = spawner_abs + offset_in(entity_blob, spawner_blob);

    // The entity blob carries a small header before its real table.
    let mut entity_table = None;
    for offset in 0..entity_blob.len().min(256) {
        if let Ok(table) = parse_raw_container_table(entity_blob, offset, true)
            && (400..=1000).contains(&table.entries.len())
        {
            entity_table = Some(table);
            break;
        }
    }
    let Some(entity_table) = entity_table else {
        bail!("cannot locate the OMP entity table");
    };
    let entities = extract_slices_from_table(entity_blob, &entity_table);
    let mut output = data.to_vec();

    for (id, _, chunk) in entities {
        let Some(position) = positions.get(&id) else {
            continue;
        };
        let (_, fields) = parse_typed_container(chunk)?;
        let Some(field) = fields
            .iter()
            .find(|(fid, bytes)| *fid == 20 && bytes.len() >= 12)
            .map(|(_, bytes)| bytes.as_slice())
        else {
            bail!("entity {id} has no position field 20");
        };
        // `parse_typed_container` returns owned field bytes, so locate the
        // field inside its entity chunk before converting to an absolute offset.
        let rel_in_chunk = chunk
            .windows(field.len())
            .position(|window| window == field)
            .ok_or_else(|| anyhow::anyhow!("entity {id}: field 20 not found in chunk"))?;
        let start = entity_abs + offset_in(chunk, entity_blob) + rel_in_chunk;
        for (axis, value) in position.iter().enumerate() {
            output[start + axis * 4..start + axis * 4 + 4].copy_from_slice(&value.to_le_bytes());
        }
    }
    Ok(output)
}

fn offset_in(slice: &[u8], whole: &[u8]) -> usize {
    slice.as_ptr() as usize - whole.as_ptr() as usize
}

/// Rebuild an OMP with new entities, removed entities and renamed names.
///
/// This repacks the entity, spawner and master containers because the
/// length-prefixed names and entity count change their sizes. All other
/// fields, element ids and the OMP prefix are preserved. `names` only needs
/// the entities whose name actually changed. An added entity clones the first
/// remaining entity record, then overwrites its name and position.
pub fn pack_omp_with_entity_edits(
    data: &[u8],
    names: &HashMap<u32, String>,
    added: &[(u32, String, [f32; 3])],
    removed: &[u32],
) -> Result<Vec<u8>> {
    use std::collections::HashSet;
    use treovl_base::build_chunk_from_elements_with_endian;
    use treovl_base::format::write_length_prefixed_string;

    if names.is_empty() && added.is_empty() && removed.is_empty() {
        return Ok(data.to_vec());
    }
    let removed: HashSet<u32> = removed.iter().copied().collect();
    let master_offset = find_omp_master_table_offset(data);
    let master_table = parse_raw_container_table(data, master_offset, true)?;
    let master = extract_slices_from_table(data, &master_table);
    let Some((_, _, spawner_blob)) = master.iter().find(|(id, _, _)| *id == 21) else {
        bail!("OMP has no entity container (element 21)");
    };
    let spawner_table = parse_raw_container_table(spawner_blob, 0, false)?;
    let spawner = extract_slices_from_table(spawner_blob, &spawner_table);
    let Some((_, _, entity_blob)) = spawner.iter().find(|(id, _, _)| *id == 20) else {
        bail!("OMP entity container has no entity table");
    };
    // The entity blob carries a small header before its real table.
    let mut entity_table = None;
    let mut entity_table_offset = 0usize;
    for offset in 0..entity_blob.len().min(256) {
        if let Ok(table) = parse_raw_container_table(entity_blob, offset, true)
            && (400..=1000).contains(&table.entries.len())
        {
            entity_table_offset = offset;
            entity_table = Some(table);
            break;
        }
    }
    let Some(entity_table) = entity_table else {
        bail!("cannot locate the OMP entity table");
    };
    let header = &entity_blob[..entity_table_offset];
    let entity_endian = entity_table.endian;
    let entities = extract_slices_from_table(entity_blob, &entity_table);

    let mut new_entities: Vec<(u32, bool, Vec<u8>)> = Vec::with_capacity(entities.len());
    let mut donor: Option<Vec<u8>> = None;
    for (id, is_large, chunk) in entities {
        if removed.contains(&id) {
            continue;
        }
        let Some(name) = names.get(&id) else {
            new_entities.push((id, is_large, chunk.to_vec()));
            donor.get_or_insert_with(|| chunk.to_vec());
            continue;
        };
        let (type_id, mut fields) = parse_typed_container(chunk)?;
        let encoded = write_length_prefixed_string(name);
        match fields.iter_mut().find(|(fid, _)| *fid == 60) {
            Some((_, bytes)) => *bytes = encoded,
            None => fields.push((60, encoded)),
        }
        let rebuilt = treovl_base::build_typed_container_with_endian(type_id, &fields, entity_endian);
        donor.get_or_insert_with(|| rebuilt.clone());
        new_entities.push((id, is_large, rebuilt));
    }
    for (id, name, position) in added {
        let Some(source) = &donor else {
            bail!("cannot add entity {id}: the map has no entity to clone");
        };
        let (type_id, mut fields) = parse_typed_container(source)?;
        match fields
            .iter_mut()
            .find(|(fid, bytes)| *fid == 20 && bytes.len() >= 12)
        {
            Some((_, bytes)) => {
                for (axis, value) in position.iter().enumerate() {
                    bytes[axis * 4..axis * 4 + 4].copy_from_slice(&value.to_le_bytes());
                }
            }
            None => {
                let mut bytes = Vec::with_capacity(12);
                for value in position {
                    bytes.extend_from_slice(&value.to_le_bytes());
                }
                fields.retain(|(fid, _)| *fid != 20);
                fields.push((20, bytes));
            }
        }
        let encoded = write_length_prefixed_string(name);
        match fields.iter_mut().find(|(fid, _)| *fid == 60) {
            Some((_, bytes)) => *bytes = encoded,
            None => fields.push((60, encoded)),
        }
        let rebuilt = treovl_base::build_typed_container_with_endian(type_id, &fields, entity_endian);
        new_entities.push((*id, true, rebuilt));
    }
    let elements: Vec<_> = new_entities
        .iter()
        .map(|(id, _, data)| (*id, data.clone()))
        .collect();
    let new_entity_payload =
        build_chunk_from_elements_with_endian(entity_table.has_magic, &elements, entity_endian);
    let mut new_entity_blob = header.to_vec();
    new_entity_blob.extend_from_slice(&new_entity_payload);

    let mut new_spawner: Vec<(u32, Vec<u8>)> = Vec::with_capacity(spawner.len());
    for (id, _, chunk) in &spawner {
        if *id == 20 {
            new_spawner.push((*id, new_entity_blob.clone()));
        } else {
            new_spawner.push((*id, chunk.to_vec()));
        }
    }
    let new_spawner_blob = build_chunk_from_elements_with_endian(
        spawner_table.has_magic,
        &new_spawner,
        spawner_table.endian,
    );

    let mut new_master: Vec<(u32, Vec<u8>)> = Vec::with_capacity(master.len());
    for (id, _, chunk) in &master {
        if *id == 21 {
            new_master.push((*id, new_spawner_blob.clone()));
        } else {
            new_master.push((*id, chunk.to_vec()));
        }
    }
    let new_master_payload =
        build_chunk_from_elements_with_endian(master_table.has_magic, &new_master, master_table.endian);

    let mut output = Vec::with_capacity(master_offset + new_master_payload.len());
    output.extend_from_slice(&data[..master_offset]);
    output.extend_from_slice(&new_master_payload);
    Ok(output)
}

/// Rename entities without adding or removing any.
pub fn pack_omp_with_names(data: &[u8], names: &HashMap<u32, String>) -> Result<Vec<u8>> {
    pack_omp_with_entity_edits(data, names, &[], &[])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::assets::world::map::parse_omp_spawners;

    #[test]
    fn empty_edit_map_is_byte_exact() {
        let root = treovl_base::data::test_game_root();
        let Ok(data) = std::fs::read(root.join("Maps/PlayerMap.omp")) else {
            return;
        };
        let packed = pack_omp_with_positions(&data, &HashMap::new()).expect("no-op pack");
        assert_eq!(packed, data);
    }

    #[test]
    fn name_edit_repacks_and_parses() {
        let root = treovl_base::data::test_game_root();
        let Ok(data) = std::fs::read(root.join("Maps/PlayerMap.omp")) else {
            return;
        };
        let before = parse_omp_spawners(&data);
        let Some(target) = before.iter().find(|s| !s.name.is_empty()) else {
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
    fn added_entity_is_cloned_and_removed_entity_disappears() {
        let root = treovl_base::data::test_game_root();
        let Ok(data) = std::fs::read(root.join("Maps/PlayerMap.omp")) else {
            return;
        };
        let before = parse_omp_spawners(&data);
        let Some(victim) = before.first().map(|s| s.id) else {
            return;
        };
        let new_id = before.iter().map(|s| s.id).max().unwrap_or(0) + 1;
        let added = vec![(new_id, "ADDED_ENTITY".to_string(), [4.0, 5.0, 6.0])];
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
        let added = after
            .iter()
            .find(|s| s.id == new_id)
            .expect("added entity");
        assert_eq!(added.name, "ADDED_ENTITY");
        assert_eq!(added.position, [4.0, 5.0, 6.0]);
    }

    #[test]
    fn position_edit_preserves_every_other_byte() {
        let root = treovl_base::data::test_game_root();
        let Ok(data) = std::fs::read(root.join("Maps/PlayerMap.omp")) else {
            return;
        };
        let before = parse_omp_spawners(&data);
        let id = before
            .iter()
            .find(|s| s.position != [0.0; 3])
            .map(|s| s.id)
            .unwrap_or_default();
        let mut edits = HashMap::new();
        edits.insert(id, [1.0, 2.0, 3.0]);
        let packed = pack_omp_with_positions(&data, &edits).expect("position pack");
        assert_eq!(packed.len(), data.len());
        let differences = packed
            .iter()
            .zip(data.iter())
            .filter(|(a, b)| a != b)
            .count();
        assert!(differences > 0 && differences <= 12);
        let after = parse_omp_spawners(&packed);
        assert!(
            after
                .iter()
                .any(|s| s.id == id && s.position == [1.0, 2.0, 3.0])
        );
    }
}
