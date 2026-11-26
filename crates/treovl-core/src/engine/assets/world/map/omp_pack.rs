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
