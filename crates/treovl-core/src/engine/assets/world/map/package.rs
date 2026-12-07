use anyhow::{Context, Result, bail};
use byteorder::{LittleEndian, ReadBytesExt};
use std::io::Cursor;

use super::cutscenes::*;
use super::entities::*;
use super::model::*;
use super::quests::*;
use super::script_index::parse_map_scripts;
use super::types::*;
use crate::engine::assets::{parse_chunk_elements, parse_typed_container};
use crate::engine::format::{parse_raw_container_table, read_length_prefixed_string};
use crate::engine::math::Vector3;

/// Dynamically locates the true Master Map Container Table offset, supporting both
/// outdoor terrain grids and interior map packages (such as The Tower).
pub fn find_omp_master_table_offset(data: &[u8]) -> usize {
    if data.len() >= 8 {
        let hdr_size = u32::from_le_bytes(data[4..8].try_into().unwrap_or([36, 0, 0, 0])) as usize;
        if (24..=128).contains(&hdr_size)
            && data.len() > hdr_size
            && let Ok(table) = parse_raw_container_table(data, hdr_size, true)
            && (table.entries.iter().any(|e| e.is_large)
                || table.entries.iter().any(|e| e.id == 20 || e.id == 21))
        {
            return hdr_size;
        }
    }

    if data.len() > 56
        && let Ok(table) = parse_raw_container_table(data, 56, true)
        && table.entries.iter().any(|e| e.is_large)
        && table.entries.iter().any(|e| e.id == 20)
    {
        return 56;
    }

    for offset in 36..data.len().min(512) {
        if let Ok(table) = parse_raw_container_table(data, offset, true) {
            let has_large = table.entries.iter().any(|e| e.is_large);
            let has_nodes = table.entries.iter().any(|e| e.id == 20 || e.id == 21);
            if has_large && has_nodes {
                return offset;
            }
        }
    }
    36
}

pub fn parse_omp_package(data: &[u8]) -> Result<ParsedOmpPackage> {
    if data.len() < 36 || !data.starts_with(OMP_MAGIC) {
        bail!("Data is not a valid Overlord Map Package (.omp)");
    }

    let master_offset = find_omp_master_table_offset(data);

    let mut cur = Cursor::new(&data[..master_offset]);
    cur.set_position(4);
    let header_size = cur
        .read_u32::<LittleEndian>()
        .unwrap_or(master_offset as u32);
    let _ = cur.read_u32::<LittleEndian>().unwrap_or(0);
    let root_chunk_id = cur.read_u32::<LittleEndian>().unwrap_or(20);
    let type_id = cur.read_u32::<LittleEndian>().unwrap_or(0x00460003);

    let (map_width, map_height) = if header_size >= 56 && master_offset >= 56 {
        (
            u32::from_le_bytes(data[48..52].try_into().unwrap_or_default()),
            u32::from_le_bytes(data[52..56].try_into().unwrap_or_default()),
        )
    } else {
        (0, 0)
    };

    let header = OmpHeaderJson {
        magic: "OMP".into(),
        header_size,
        map_width,
        map_height,
        root_chunk_id,
        type_id_hex: format!("{:08X}", type_id),
        raw_header_hex: hex::encode_upper(&data[..master_offset]),
    };

    let payload = &data[master_offset..];
    let dependencies = parse_omp_dependencies(payload);
    let (_, elements) = parse_chunk_elements(payload)
        .context("Failed to parse master container table in OMP payload")?;

    let mut map_name = String::new();
    let mut player_spawn = None;
    let mut spawners = Vec::new();
    let waypoints = Vec::new();
    let mut camera_position = None;
    let mut camera_forward = None;
    let mut camera_up = None;

    if let Some(pos) = payload.windows(4).position(|w| w == b"The ")
        && let Some(title) = read_length_prefixed_string(&payload[pos - 4..])
    {
        map_name = title;
    }

    for (id, chunk) in &elements {
        match *id {
            21 => {
                spawners = parse_omp_spawners(chunk);
            }
            22 if chunk.len() >= 12 => {
                let mut p_cur = Cursor::new(&chunk[0..12]);
                if let (Ok(x), Ok(y), Ok(z)) = (
                    p_cur.read_f32::<LittleEndian>(),
                    p_cur.read_f32::<LittleEndian>(),
                    p_cur.read_f32::<LittleEndian>(),
                ) {
                    player_spawn = Some([x, y, z]);
                    camera_position = Some([x, y, z]);
                }
            }
            23 if chunk.len() >= 12 => {
                let mut p_cur = Cursor::new(&chunk[0..12]);
                if let (Ok(x), Ok(y), Ok(z)) = (
                    p_cur.read_f32::<LittleEndian>(),
                    p_cur.read_f32::<LittleEndian>(),
                    p_cur.read_f32::<LittleEndian>(),
                ) {
                    camera_forward = Some([x, y, z]);
                }
            }
            24 if chunk.len() >= 12 => {
                // Main item 24 is the camera up vector (TowerHeart
                // kCameraUp), not a waypoint list: the old reader treated its
                // twelve bytes as one waypoint on every map.
                let mut p_cur = Cursor::new(&chunk[0..12]);
                if let (Ok(x), Ok(y), Ok(z)) = (
                    p_cur.read_f32::<LittleEndian>(),
                    p_cur.read_f32::<LittleEndian>(),
                    p_cur.read_f32::<LittleEndian>(),
                ) {
                    camera_up = Some([x, y, z]);
                }
            }
            34 if map_name.is_empty() => {
                if let Some(s) = read_length_prefixed_string(chunk) {
                    map_name = s;
                }
            }
            _ => {}
        }
    }

    if map_name.is_empty() {
        map_name = String::from("The Tower");
    }

    if player_spawn.is_none()
        && let Some(p1) = spawners.iter().find(|s| s.name.contains("Player"))
    {
        player_spawn = Some(p1.position);
    }

    let camera_shot = match (camera_position, camera_forward) {
        (Some(position), Some(forward)) => Some(MapCameraShot {
            position,
            forward,
            up: camera_up.unwrap_or([0.0, 1.0, 0.0]),
        }),
        _ => None,
    };

    let cutscenes = extract_all_cutscenes(payload);
    let quests = extract_quest_logic(payload);

    // Small master-table elements carry the environment presets and a second,
    // structured copy of the dependency list (field 0x17 is the index here).
    let mut environment = OmpEnvironment::default();
    for (id, chunk) in &elements {
        match *id {
            26 | 27 | 28 | 31 => {
                if let Ok((_, subs)) = parse_chunk_elements(chunk) {
                    let name = subs
                        .iter()
                        .find(|(fid, _)| *fid == 20)
                        .and_then(|(_, data)| read_length_prefixed_string(data));
                    let preset_id = subs
                        .iter()
                        .find(|(fid, _)| *fid == 19)
                        .and_then(|(_, data)| data.get(0..4))
                        .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
                        .filter(|preset| *preset != u32::MAX && *preset != 0);
                    match *id {
                        26 => environment.terrain_textures = name,
                        27 => {
                            environment.day_preset = name;
                            environment.day_preset_id = preset_id;
                        }
                        28 => {
                            environment.night_preset = name;
                            environment.night_preset_id = preset_id;
                        }
                        _ => {
                            environment.global_preset = name;
                            environment.global_preset_id = preset_id;
                        }
                    }
                }
            }
            32 => {
                if let Ok((_, records)) = parse_chunk_elements(chunk) {
                    for (_, record) in records {
                        let Ok((type_id, fields)) = parse_typed_container(&record) else {
                            continue;
                        };
                        if type_id != 0x0400001E {
                            continue;
                        }
                        let mut index = 0;
                        let mut display_name = String::new();
                        let mut rpk_filename = String::new();
                        for (fid, data) in fields {
                            match fid {
                                23 if data.len() >= 4 => {
                                    index = u32::from_le_bytes(
                                        data[0..4].try_into().unwrap_or_default(),
                                    );
                                }
                                31 => {
                                    if let Some(s) = read_length_prefixed_string(&data) {
                                        display_name = s;
                                    }
                                }
                                32 => {
                                    if let Some(s) = read_length_prefixed_string(&data) {
                                        rpk_filename = s;
                                    }
                                }
                                _ => {}
                            }
                        }
                        if !rpk_filename.is_empty() {
                            environment.dependency_table.push(OmpDependency {
                                index,
                                display_name,
                                rpk_filename,
                            });
                        }
                    }
                }
            }
            _ => {}
        }
    }

    let manifest = OmpLevelManifest {
        map_name,
        player_spawn,
        spawner_count: spawners.len(),
        waypoint_count: waypoints.len(),
        dependency_count: dependencies.len(),
        cutscene_count: cutscenes.len(),
        extracted_script_count: quests.len(),
    };

    Ok(ParsedOmpPackage {
        header,
        manifest,
        dependencies,
        spawners,
        waypoints,
        cutscenes,
        quests,
        environment,
        raw_payload: payload.to_vec(),
        camera_shot,
    })
}

pub fn parse_omp_map(chunk_data: &[u8]) -> Result<MapInfo> {
    let pkg = parse_omp_package(chunk_data)?;
    let player_spawn = pkg
        .manifest
        .player_spawn
        .map(|[x, y, z]| Vector3 { x, y, z });
    let entities = pkg
        .spawners
        .iter()
        .map(|s| MapEntity {
            name: s.name.clone(),
            index: s.id,
        })
        .collect();

    Ok(MapInfo {
        map_name: pkg.manifest.map_name,
        entity_count: pkg.manifest.spawner_count,
        player_spawn,
        entities,
        waypoints: pkg.waypoints,
    })
}

/// Extract placed object instances with transforms, for instanced rendering.
pub fn extract_map_instances(chunk_data: &[u8]) -> Result<Vec<MapInstance>> {
    let pkg = parse_omp_package(chunk_data)?;
    Ok(pkg
        .spawners
        .into_iter()
        .filter(|s| s.position.iter().all(|v| v.is_finite()))
        .map(|s| MapInstance {
            id: s.id,
            mesh_ref: s.name.clone(),
            name: s.name,
            category: s.category,
            position: s.position,
            rotation: s.rotation_raw.unwrap_or([0.0, 0.0, 0.0, 1.0]),
            rotation_present: s.rotation_raw.is_some(),
            radius: s.radius,
            mesh_ref_ids: s.mesh_ref_ids,
            group_name: s.group_name,
            group_index: s.group_id,
            template_ref: s.template_ref,
            template_id: s.template_id,
            tag22: s.tag22,
            tag23: s.tag23,
            flag: s.flag,
            display_name: s.display_name,
            seed: s.seed,
            quarter_turns: s.quarter_turns,
            link_id: s.link_id,
            light: s.light,
            zone_range: s.zone_range,
            scale: 1.0,
        })
        .collect())
}

pub fn parse_omp_dependencies(data: &[u8]) -> Vec<OmpDependency> {
    let mut deps = Vec::new();
    let marker = b"\x1E\x00\x00\x04";
    let mut pos = 0;

    while let Some(rel) = data[pos..].windows(4).position(|w| w == marker) {
        let start = pos + rel;
        if let Ok((type_id, fields)) = parse_typed_container(&data[start..])
            && type_id == 0x0400001E
        {
            let mut index = 0;
            let mut display_name = String::new();
            let mut rpk_filename = String::new();

            for (fid, fdata) in fields {
                match fid {
                    30 if fdata.len() >= 4 => {
                        index = u32::from_le_bytes(fdata[0..4].try_into().unwrap_or_default());
                    }
                    31 => {
                        if let Some(s) = read_length_prefixed_string(&fdata) {
                            display_name = s;
                        }
                    }
                    32 => {
                        if let Some(s) = read_length_prefixed_string(&fdata) {
                            rpk_filename = s;
                        }
                    }
                    _ => {}
                }
            }

            if !rpk_filename.is_empty() {
                deps.push(OmpDependency {
                    index,
                    display_name,
                    rpk_filename,
                });
            }
        }
        pos = start + 4;
    }

    deps.sort_by_key(|d| d.index);
    deps.dedup_by(|a, b| a.rpk_filename == b.rpk_filename);
    deps
}

/// The chunk of one main-list item of an OMP file (or of an already extracted
/// payload), e.g. item 21 (object groups) or item 102 (cameras).
pub fn omp_item_chunk(data: &[u8], item: u32) -> Option<Vec<u8>> {
    if data.starts_with(OMP_MAGIC) {
        let offset = find_omp_master_table_offset(data);
        let (_, elements) = crate::engine::assets::parse_chunk_elements(&data[offset..]).ok()?;
        elements
            .into_iter()
            .find(|(id, _)| *id == item)
            .map(|(_, chunk)| chunk)
    } else {
        Some(data.to_vec())
    }
}

/// Converts an OMP package's placed instances into the minimal `Map` model,
/// keeping the object groups (layers) of the file.
pub fn parse_omp_map_model(chunk_data: &[u8]) -> Result<Map> {
    let omp_groups = parse_omp_groups(chunk_data);
    let mut map = Map {
        scripts: parse_map_scripts(chunk_data),
        ..Default::default()
    };
    for omp_group in omp_groups {
        let mut group = EntityGroup {
            name: omp_group.name,
            entities: Vec::with_capacity(omp_group.entities.len()),
        };
        for inst in &omp_group.entities {
            group.entities.push(Entity {
                id: inst.id,
                template_ref: inst.template_ref,
                script_name: inst.name.clone(),
                display_name: inst
                    .display_name
                    .clone()
                    .unwrap_or_else(|| inst.name.clone()),
                family: inst.family(),
                position: Vector3 {
                    x: inst.position[0],
                    y: inst.position[1],
                    z: inst.position[2],
                },
                rotation: inst
                    .rotation_raw
                    .map(|rotation| crate::engine::math::Vector4 {
                        x: rotation[0],
                        y: rotation[1],
                        z: rotation[2],
                        w: rotation[3],
                    }),
                ..Default::default()
            });
        }
        map.groups.push(group);
    }
    Ok(map)
}
