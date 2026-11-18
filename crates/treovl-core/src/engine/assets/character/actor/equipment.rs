use super::config::extract_equipment_string;
use super::properties::{build_model_binding, parse_model_binding};
use super::types::*;
use crate::engine::assets::{
    build_chunk_from_elements_with_endian, build_typed_container_with_endian, parse_chunk_elements,
    parse_typed_container,
};
pub use crate::engine::format::parse_f32_safe;
use crate::engine::format::{Endian, read_length_prefixed_string};

pub fn parse_equipment_definition(
    elements: &[(u32, Vec<u8>)],
    _character_name: &str,
) -> Option<CharacterEquipmentJson> {
    if let Some((_, chunk63)) = elements.iter().find(|(id, _)| *id == 63) {
        let loadout = parse_full_equipment_loadout(chunk63);
        if let Some(item) = loadout.active_item {
            return Some(CharacterEquipmentJson {
                item_name: item,
                mount_socket: "Right_Hand_Carry".to_string(),
                primary_slot: 40,
                support_slot: 43,
                equipped_slot: 40,
            });
        }
    }
    None
}

/// Recursively discovers and parses all TREEquipmentSlot (0x00464010) containers within Chunk 63.
pub fn parse_full_equipment_loadout(chunk63: &[u8]) -> FullEquipmentLoadoutJson {
    let mut slots = Vec::new();
    let mut active_item = None;

    let target_magic = b"\x10\x40\x46\x00";
    let mut pos = 0;

    while pos + 4 <= chunk63.len() {
        if let Some(rel) = chunk63[pos..].windows(4).position(|w| w == target_magic) {
            let start = pos + rel;
            if let Ok((type_id, fields)) = parse_typed_container(&chunk63[start..])
                && type_id == 0x00464010
            {
                let mut slot_name = String::new();
                let mut primary_item = None;
                let mut secondary_item = None;
                let mut tertiary_item = None;
                let mut fallback_item = None;
                let mut model_binding = None;

                for (fid, fdata) in fields {
                    match fid {
                        31 => {
                            if let Some(s) = extract_equipment_string(&fdata) {
                                slot_name = s;
                            }
                        }
                        40 => {
                            if let Some(s) = extract_equipment_string(&fdata) {
                                if slot_name.is_empty()
                                    || slot_name == "dummy"
                                    || slot_name.starts_with("Slot_")
                                {
                                    slot_name = s;
                                } else if primary_item.is_none() {
                                    primary_item = Some(s);
                                }
                            }
                        }
                        41 => {
                            if let Some(mb) = parse_model_binding(&fdata) {
                                model_binding = Some(mb);
                            } else if let Some(s) = extract_equipment_string(&fdata) {
                                if primary_item.is_none() {
                                    primary_item = Some(s);
                                } else if secondary_item.is_none() {
                                    secondary_item = Some(s);
                                }
                            }
                        }
                        42 => {
                            if let Some(s) = extract_equipment_string(&fdata) {
                                secondary_item = Some(s);
                            }
                        }
                        43 => {
                            if let Some(s) = extract_equipment_string(&fdata) {
                                tertiary_item = Some(s);
                            }
                        }
                        64 => {
                            if let Some(s) = extract_equipment_string(&fdata) {
                                fallback_item = Some(s);
                            }
                        }
                        _ => {
                            if model_binding.is_none() {
                                model_binding = parse_model_binding(&fdata);
                            }
                        }
                    }
                }

                if slot_name.is_empty() {
                    if let Some(ref pri) = primary_item {
                        slot_name = pri.clone();
                    } else if secondary_item.is_some() {
                        slot_name = "Overlord Armor & Helmet".to_string();
                    }
                }

                if active_item.is_none() {
                    active_item = secondary_item
                        .clone()
                        .or_else(|| primary_item.clone())
                        .or_else(|| {
                            (!slot_name.is_empty()
                                && slot_name != "dummy"
                                && !slot_name.starts_with("Slot_")
                                && !slot_name.starts_with("Lord"))
                            .then(|| slot_name.clone())
                        });
                }

                if !slot_name.is_empty() || primary_item.is_some() || model_binding.is_some() {
                    slots.push(EquipmentSlotJson {
                        slot_name,
                        primary_item,
                        secondary_item,
                        tertiary_item,
                        fallback_item,
                        model_binding,
                    });
                }
                pos = start + 4;
            } else {
                pos += 1;
            }
        } else {
            break;
        }
    }

    FullEquipmentLoadoutJson { active_item, slots }
}

pub fn build_full_equipment_loadout(loadout: &FullEquipmentLoadoutJson, endian: Endian) -> Vec<u8> {
    let mut slot_chunks = Vec::new();

    for (i, slot) in loadout.slots.iter().enumerate() {
        let mut slot_fields = Vec::new();

        slot_fields.push((31, endian.write_length_prefixed_string(&slot.slot_name)));

        if let Some(ref primary) = slot.primary_item {
            slot_fields.push((40, endian.write_length_prefixed_string(primary)));
        } else {
            slot_fields.push((40, endian.write_length_prefixed_string(&slot.slot_name)));
        }

        if let Some(ref mb) = slot.model_binding {
            slot_fields.push((
                41,
                build_model_binding(&mb.object_path, &mb.model_name, endian),
            ));
        }

        if let Some(ref sec) = slot.secondary_item {
            let sub = vec![
                (19, vec![0x94, 0x01, 0x00, 0x00]),
                (20, endian.write_length_prefixed_string(sec)),
            ];
            slot_fields.push((
                42,
                build_chunk_from_elements_with_endian(false, &sub, endian),
            ));
        }

        if let Some(ref tert) = slot.tertiary_item {
            let sub = vec![
                (19, vec![0x90, 0x01, 0x00, 0x00]),
                (20, endian.write_length_prefixed_string(tert)),
            ];
            slot_fields.push((
                43,
                build_chunk_from_elements_with_endian(false, &sub, endian),
            ));
        }

        if let Some(ref fb) = slot.fallback_item {
            slot_fields.push((64, endian.write_length_prefixed_string(fb)));
        }

        let slot_blob = build_typed_container_with_endian(0x00464010, &slot_fields, endian);
        slot_chunks.push((i as u32, slot_blob));
    }

    let inner_container = build_chunk_from_elements_with_endian(true, &slot_chunks, endian);
    let root_sub = vec![(20, inner_container)];
    build_chunk_from_elements_with_endian(false, &root_sub, endian)
}

pub fn parse_armor_tier_customizations(chunk303: &[u8]) -> Vec<ArmorTierMeshBindingJson> {
    let mut customizations = Vec::new();

    let mut str_list = Vec::new();
    let mut i = 0;
    while i + 4 <= chunk303.len() {
        if let Some(s) = read_length_prefixed_string(&chunk303[i..]) {
            if !s.is_empty() {
                str_list.push(s.clone());
            }
            i += 4 + s.len();
        } else {
            i += 1;
        }
    }

    let mut idx = 0;
    while idx + 1 < str_list.len() {
        let path = &str_list[idx];
        let part = &str_list[idx + 1];

        if path.starts_with('[') && path.contains("OBJ\\") {
            let tier = if path.contains("MINION") {
                "Minion".to_string()
            } else if path.contains("STEEL") {
                "Steel".to_string()
            } else if path.contains("ARCADIUM") {
                "Arcanium".to_string()
            } else {
                "Standard".to_string()
            };

            customizations.push(ArmorTierMeshBindingJson {
                tier_name: tier,
                object_path: path.clone(),
                part_name: part.clone(),
            });
            idx += 2;
        } else {
            idx += 1;
        }
    }

    customizations
}

pub fn parse_armor_tint_palette(chunk304: &[u8]) -> Vec<String> {
    let mut palette = Vec::new();
    if let Ok((_, elements)) = parse_chunk_elements(chunk304) {
        for (_, d) in elements {
            if d.len() >= 3 {
                palette.push(format!("#{:02X}{:02X}{:02X}", d[0], d[1], d[2]));
            }
        }
    }
    palette
}

pub fn build_armor_tint_palette(palette: &[String], endian: Endian) -> Vec<u8> {
    let mut elements = Vec::new();
    for (i, hex_str) in palette.iter().enumerate() {
        let clean = hex_str.trim_start_matches('#');
        let val = u32::from_str_radix(clean, 16).unwrap_or(0);
        let color_bytes = vec![(val >> 16) as u8, (val >> 8) as u8, val as u8, 0];
        elements.push(((40 + i) as u32, color_bytes));
    }
    build_chunk_from_elements_with_endian(false, &elements, endian)
}
