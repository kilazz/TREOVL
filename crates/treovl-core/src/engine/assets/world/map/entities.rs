use byteorder::{LittleEndian, ReadBytesExt};
use std::collections::HashMap;
use std::io::Cursor;

use super::types::*;
use crate::engine::assets::{parse_chunk_elements, parse_typed_container};
use crate::engine::format::{
    extract_elements_from_table, parse_raw_container_table, read_length_prefixed_string,
};

pub(super) fn extract_fields_from_entry(chunk: &[u8]) -> (u32, Vec<(u32, Vec<u8>)>) {
    if let Ok((t, f)) = parse_typed_container(chunk) {
        return (t, f);
    }
    if let Ok((_, f)) = parse_chunk_elements(chunk) {
        return (0, f);
    }
    for offset in 1..chunk.len().min(8) {
        if let Ok((t, f)) = parse_typed_container(&chunk[offset..]) {
            return (t, f);
        }
    }
    (0, Vec::new())
}

/// A real OMP entity table can be small: a stripped test map keeps only 8
/// records. Validate the elements structurally instead of relying on a count
/// threshold, so small tables are not mistaken for unrelated nested containers.
fn plausible_entity_table(elements: &[(u32, Vec<u8>)]) -> bool {
    if elements.len() < 2 {
        return false;
    }
    let typed = elements
        .iter()
        .filter(|(_, data)| {
            let (type_id, fields) = extract_fields_from_entry(data);
            (type_id & 0xFFFF0000) == 0x00460000 && !fields.is_empty()
        })
        .count();
    typed >= 2 && typed * 2 >= elements.len()
}

fn find_largest_entry_table(slice: &[u8]) -> Vec<(u32, Vec<u8>)> {
    let base_marker = b"BASE\x01\x01\x00";
    if let Some(pos) = slice
        .windows(base_marker.len())
        .position(|w| w == base_marker)
    {
        let container_start = pos + 4;
        if let Ok(table) = parse_raw_container_table(slice, container_start, true) {
            let elements = extract_elements_from_table(slice, &table);
            if plausible_entity_table(&elements) {
                return elements;
            }
        }
    }

    let magic = b"\x01\x01\x00";
    let mut scan_pos = 0;
    while let Some(rel) = slice[scan_pos..].windows(3).position(|w| w == magic) {
        let abs_pos = scan_pos + rel;
        if let Ok(table) = parse_raw_container_table(slice, abs_pos, true) {
            let elements = extract_elements_from_table(slice, &table);
            if plausible_entity_table(&elements) {
                return elements;
            }
        }
        scan_pos = abs_pos + 3;
    }

    if let Ok((_, table)) = parse_chunk_elements(slice) {
        if table.len() > 50 {
            return table;
        }
        for (_, sub_data) in &table {
            let inner = find_largest_entry_table(sub_data);
            if inner.len() > 50 {
                return inner;
            }
        }
    }

    if let Ok((_, fields)) = parse_typed_container(slice) {
        if fields.len() > 50 {
            return fields;
        }
        for (_, field_data) in &fields {
            let inner = find_largest_entry_table(field_data);
            if inner.len() > 50 {
                return inner;
            }
        }
    }

    Vec::new()
}

pub fn parse_omp_spawners(chunk_data: &[u8]) -> Vec<OmpSpawner> {
    let mut spawners = Vec::new();
    let entity_table = find_largest_entry_table(chunk_data);

    if entity_table.is_empty() {
        return spawners;
    }

    let mut spawner_groups: HashMap<u32, String> = HashMap::new();

    for (e_idx, e_chunk) in &entity_table {
        let (type_id, fields) = extract_fields_from_entry(e_chunk);

        if type_id == 0x00460013 || type_id == 0x00460015 || type_id == 0x0046001F {
            for (fid, fdata) in &fields {
                if (*fid == 60 || *fid == 62 || *fid == 31 || *fid == 32)
                    && let Some(name) = read_length_prefixed_string(fdata)
                    && !name.is_empty()
                {
                    spawner_groups.insert(*e_idx, name);
                    break;
                }
            }
        }
    }

    for (e_idx, e_chunk) in &entity_table {
        let (type_id, fields) = extract_fields_from_entry(e_chunk);

        let mut name = String::new();
        let mut category = match type_id {
            0x0046500E => String::from("SpawnerNode"),
            0x00465012 => String::from("TowerBlockMechanism"),
            0x0046501B => String::from("TriggerZone"),
            0x00464016 => String::from("ActorNode"),
            0x00464026 => String::from("DwarfActor"),
            0x0046401A => String::from("EnemyActor"),
            0x00460013 => String::from("EnemyGroup"),
            0x00460015 => String::from("ZoneMarker"),
            0x0046001F => String::from("PlayerSpawnGroup"),
            0x0046200A | 0x0046200C | 0x00462010 | 0x0046201A | 0x00462036 => {
                String::from("PropObject")
            }
            0x00464620 | 0x00464626 | 0x00464638 | 0x0046465E => String::from("PlacementObject"),
            0x00463010 | 0x00463015 | 0x00465004 | 0x0046300A => String::from("Mechanism"),
            0x00462104 | 0x00462107 | 0x00462102 | 0x0046210A => String::from("LightMarker"),
            _ => String::from("Entity"),
        };

        let mut position = [0.0f32; 3];
        let mut rotation_raw = None;
        let mut radius = None;
        let mut group_id = None;
        let mut mesh_ref_ids = None;
        let mut template_ref = None;
        let mut tag22 = None;
        let mut tag23 = None;

        for (fid, fdata) in &fields {
            match *fid {
                20 if fdata.len() >= 12 => {
                    let mut cur = Cursor::new(&fdata[0..12]);
                    let x = cur.read_f32::<LittleEndian>().unwrap_or(0.0);
                    let y = cur.read_f32::<LittleEndian>().unwrap_or(0.0);
                    let z = cur.read_f32::<LittleEndian>().unwrap_or(0.0);
                    if x.is_finite() && y.is_finite() && z.is_finite() {
                        position = [x, y, z];
                    }
                }
                21 if fdata.len() >= 16 => {
                    let mut cur = Cursor::new(&fdata[0..16]);
                    let qx = cur.read_f32::<LittleEndian>().unwrap_or(0.0);
                    let qy = cur.read_f32::<LittleEndian>().unwrap_or(0.0);
                    let qz = cur.read_f32::<LittleEndian>().unwrap_or(0.0);
                    let qw = cur.read_f32::<LittleEndian>().unwrap_or(1.0);
                    if qx.is_finite() && qy.is_finite() && qz.is_finite() && qw.is_finite() {
                        let norm_sq = qx * qx + qy * qy + qz * qz + qw * qw;
                        if (norm_sq - 1.0).abs() < 0.15 {
                            rotation_raw = Some([qx, qy, qz, qw]);
                        }
                    }
                }
                22 if fdata.len() >= 4 => {
                    tag22 = Some(u32::from_le_bytes(fdata[0..4].try_into().unwrap()));
                }
                23 if fdata.len() >= 4 => {
                    tag23 = Some(u32::from_le_bytes(fdata[0..4].try_into().unwrap()));
                }
                11 if fdata.len() >= 4 => {
                    let value = Cursor::new(fdata).read_u32::<LittleEndian>().unwrap_or(0);
                    if value != 0 && value != u32::MAX {
                        // High word: (dependency index) << 6. Low word: object index.
                        template_ref = Some((value >> 22, value & 0xFFFF));
                    }
                }
                12 | 31 | 32 | 62 => {
                    if let Some(s) = read_length_prefixed_string(fdata)
                        && name.is_empty()
                    {
                        name = s;
                    }
                }
                60 => {
                    if let Some(s) = read_length_prefixed_string(fdata)
                        && name.is_empty()
                    {
                        name = s;
                    } else if fdata.len() >= 4
                        && radius.is_none()
                        && let Ok(r) = Cursor::new(fdata).read_f32::<LittleEndian>()
                        && r.is_finite()
                        && !r.is_subnormal()
                        && (0.05..=50_000.0).contains(&r)
                    {
                        radius = Some(r);
                    } else if fdata.len() >= 12
                        && mesh_ref_ids.is_none()
                        && let Ok(a) = Cursor::new(&fdata[0..4]).read_u32::<LittleEndian>()
                        && let Ok(b) = Cursor::new(&fdata[4..8]).read_u32::<LittleEndian>()
                        && let Ok(c) = Cursor::new(&fdata[8..12]).read_u32::<LittleEndian>()
                    {
                        // Placed entities store a resource id triple here.
                        mesh_ref_ids = Some([a, b, c]);
                    }
                }
                42 | 61 if fdata.len() >= 4 => {
                    let gid = Cursor::new(fdata).read_u32::<LittleEndian>().ok();
                    if group_id.is_none() && gid.is_some() {
                        group_id = gid;
                        if let Some(gid_val) = gid
                            && let Some(gname) = spawner_groups.get(&gid_val)
                        {
                            category = gname.clone();
                        }
                    }
                }
                _ => {}
            }
        }

        if name.is_empty() {
            if let Some(gid) = group_id
                && let Some(gname) = spawner_groups.get(&gid)
            {
                if category == *gname {
                    name = format!("{}_{}", gname, e_idx);
                } else {
                    name = format!("{}_{}_{}", gname, category, e_idx);
                }
            } else {
                name = format!("{}_{}", category, e_idx);
            }
        }

        if position != [0.0, 0.0, 0.0] || !name.is_empty() {
            spawners.push(OmpSpawner {
                id: *e_idx,
                name,
                category,
                position,
                rotation_raw,
                radius,
                group_id,
                mesh_ref_ids,
                template_ref,
                tag22,
                tag23,
                group_name: group_id.and_then(|gid| spawner_groups.get(&gid).cloned()),
            });
        }
    }

    spawners
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::assets::{build_chunk_from_elements, build_typed_container};
    use crate::engine::format::write_length_prefixed_string;

    fn record(type_id: u32, group: u32, name: Option<&str>, pos: Option<[f32; 3]>) -> Vec<u8> {
        let mut fields = vec![
            (10, group.to_le_bytes().to_vec()),
            (11, u32::MAX.to_le_bytes().to_vec()),
        ];
        if let Some(name) = name {
            fields.push((60, write_length_prefixed_string(name)));
        }
        if let Some(pos) = pos {
            let bytes: Vec<u8> = pos.iter().flat_map(|v| v.to_le_bytes()).collect();
            fields.push((20, bytes));
        }
        fields.push((61, group.to_le_bytes().to_vec()));
        build_typed_container(type_id, &fields)
    }

    #[test]
    fn small_entity_table_is_parsed_instead_of_falling_back_to_nested_data() {
        let mut records = vec![
            (0, record(0x00460015, 0, Some("Player 1"), None)),
            (1, record(0x0046001F, 0, Some("Player 1"), None)),
        ];
        for id in 2..8 {
            records.push((
                id,
                record(0x0046500E, 0, None, Some([id as f32 * 10.0, 2.0, 3.0])),
            ));
        }
        let table = build_chunk_from_elements(true, &records);
        let chunk = build_typed_container(
            0x00460009,
            &[
                (0x1F, b"\x04\x00\x00\x00BASE".to_vec()),
                (0x20, table),
            ],
        );

        let spawners = parse_omp_spawners(&chunk);
        assert_eq!(spawners.len(), 8);
        assert_eq!(spawners[2].name, "Player 1_2");
        assert_eq!(spawners[7].position, [70.0, 2.0, 3.0]);
    }
}
