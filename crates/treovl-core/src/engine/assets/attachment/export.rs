//! Export of the item / weapon attachment container into the JSON model.
//!
//! The container comes in two shapes: a direct typed container and a wrapped one. Both
//! carry the same payload chunks, so the chunk id handling lives in one place
//! ([AttachmentExport::apply]) and the two paths only differ in how they find the
//! payload.

use anyhow::{Context, Result, bail};

use super::transform::parse_transform_offset;
use super::triggers::parse_item_trigger_actions;
use super::types::*;
use crate::engine::assets::socket::{ItemSocketConfigJson, parse_socket_data};
use crate::engine::assets::{parse_chunk_elements, parse_typed_container};
use crate::engine::format::{parse_f32_safe, read_length_prefixed_string};

/// Everything the export pulls out of the container.
pub(super) struct AttachmentExport {
    pub resource_tag: String,
    pub item_name: String,
    pub internal_model_slot: String,
    pub mesh_package: String,
    pub submesh_name: String,
    pub sound_bank: String,
    pub drop_sound: Option<String>,
    pub impact_sound: Option<String>,
    pub hold_offset: [f32; 3],
    pub item_type_id: u32,
    pub is_direct_container: bool,
    pub flags: ItemFlagsJson,
    pub socket: ItemSocketConfigJson,
    pub physics: ItemPhysicsConfigJson,
    pub equip: ItemEquipmentConfigJson,
    pub has_equip_data: bool,
    pub weapon: ItemWeaponConfigJson,
    pub has_weapon_data: bool,
    pub breakable: ItemBreakableConfigJson,
    pub has_breakable_data: bool,
    pub unmapped_properties: Vec<RawAttachmentProp>,
}

impl AttachmentExport {
    fn new() -> Self {
        Self {
            item_name: String::from("Item"),
            item_type_id: 0x0046200D,
            flags: ItemFlagsJson {
                is_pickable: true,
                cast_shadows: true,
                drop_physics: true,
                raw_mask_hex: "0x21400000".into(),
                raw_mask: crate::engine::assets::raw_decode::decode_hex_flags("0x21400000"),
            },
            socket: ItemSocketConfigJson {
                mount_point: "Right_Hand_Carry".into(),
                primary_slot: 40,
                secondary_slot: Some(43),
            },
            physics: ItemPhysicsConfigJson {
                category_id: 5633,
                world_collision: true,
                is_buoyant: false,
                damage_on_throw: true,
            },
            resource_tag: String::new(),
            internal_model_slot: String::new(),
            mesh_package: String::new(),
            submesh_name: String::new(),
            sound_bank: String::new(),
            drop_sound: None,
            impact_sound: None,
            hold_offset: [0.0, 0.0, 0.0],
            is_direct_container: false,
            equip: ItemEquipmentConfigJson::default(),
            has_equip_data: false,
            weapon: ItemWeaponConfigJson::default(),
            has_weapon_data: false,
            breakable: ItemBreakableConfigJson::default(),
            has_breakable_data: false,
            unmapped_properties: Vec::new(),
        }
    }

    /// Applies one payload chunk. Shared by both container layouts.
    fn apply(&mut self, id: u32, chunk: &[u8]) {
        match id {
            21 => {
                if let Some(s) = read_length_prefixed_string(chunk)
                    && self.item_name == "Item"
                {
                    self.item_name = s;
                }
            }

            22 if chunk.len() >= 4 => {
                let mask = u32::from_le_bytes(chunk[0..4].try_into().unwrap_or_default());
                self.flags = ItemFlagsJson {
                    is_pickable: (mask & 0x01) != 0,
                    cast_shadows: (mask & 0x08) != 0,
                    drop_physics: (mask & 0x0040_0000) != 0,
                    raw_mask_hex: format!("0x{:08X}", mask & !(0x01 | 0x08 | 0x0040_0000)),
                    raw_mask: crate::engine::assets::raw_decode::decode_hex_flags(&format!(
                        "0x{:08X}",
                        mask & !(0x01 | 0x08 | 0x0040_0000)
                    )),
                };
            }

            26 if chunk.len() >= 4 => {
                self.equip.power_rating = Some(u32::from_le_bytes(
                    chunk[0..4].try_into().unwrap_or_default(),
                ));
                self.has_equip_data = true;
            }

            29 => {
                self.socket = parse_socket_data(chunk);
            }

            30 => {
                if let Ok((_, m_elems)) = parse_chunk_elements(chunk) {
                    for (mid, mdata) in m_elems {
                        if mid == 20
                            && let Some(s) = read_length_prefixed_string(&mdata)
                        {
                            self.mesh_package = s;
                        } else if mid == 21
                            && let Some(s) = read_length_prefixed_string(&mdata)
                        {
                            self.submesh_name = s;
                        }
                    }
                }
            }

            34 if !chunk.is_empty() => {
                self.equip.equipment_category = Some(chunk[0]);
                self.has_equip_data = true;
            }

            35 if chunk.len() >= 4 => {
                self.physics.category_id =
                    u32::from_le_bytes(chunk[0..4].try_into().unwrap_or_default());
            }

            40 => {
                if self.item_type_id == 0x0046203F && chunk.len() >= 4 {
                    self.breakable.base_health = parse_f32_safe(chunk);
                    self.has_breakable_data = true;
                } else if !chunk.is_empty() {
                    self.weapon.is_two_handed = Some(chunk[0] != 0);
                    self.has_weapon_data = true;
                }
            }

            41 => {
                if self.item_type_id == 0x0046203F {
                    self.breakable.break_sound = parse_embedded_string(chunk);
                    self.has_breakable_data = true;
                } else {
                    self.weapon.impact_actions = parse_item_trigger_actions(chunk);
                    self.has_weapon_data = true;
                }
            }

            42 if self.item_type_id == 0x0046203F => {
                self.breakable.fuse_sound = parse_embedded_string(chunk);
                self.has_breakable_data = true;
            }

            43 if self.item_type_id == 0x0046203F && chunk.len() >= 4 => {
                self.breakable.physics_material_id = Some(u32::from_le_bytes(
                    chunk[0..4].try_into().unwrap_or_default(),
                ));
                self.has_breakable_data = true;
            }

            44 if self.item_type_id == 0x0046203F && !chunk.is_empty() => {
                self.breakable.spawn_particles = Some(chunk[0] != 0);
                self.has_breakable_data = true;
            }

            45 if self.item_type_id == 0x0046203F => {
                self.breakable.impact_sound_alt = parse_embedded_string(chunk);
                self.has_breakable_data = true;
            }

            48 if self.item_type_id == 0x0046203F => {
                self.breakable.fuse_actions = parse_item_trigger_actions(chunk);
                self.has_breakable_data = true;
            }

            49 if self.item_type_id == 0x0046203F => {
                self.breakable.break_actions = parse_item_trigger_actions(chunk);
                self.has_breakable_data = true;
            }

            50 if self.item_type_id == 0x0046203F => {
                self.breakable.debris_config_hex = Some(hex::encode_upper(chunk));
                self.breakable.debris_config = serde_json::to_value(
                    crate::engine::container::schema::parse_single_value(chunk),
                )
                .ok();
                self.has_breakable_data = true;
            }

            51 if self.item_type_id == 0x0046203F && !chunk.is_empty() => {
                self.breakable.auto_fuse = Some(chunk[0] != 0);
                self.has_breakable_data = true;
            }

            70 if chunk.len() >= 4 => {
                self.weapon.damage_multiplier = parse_f32_safe(chunk);
                self.has_weapon_data = true;
            }

            71 if !chunk.is_empty() => {
                let flag_val = if chunk.len() >= 4 {
                    u32::from_le_bytes(chunk[0..4].try_into().unwrap_or_default())
                } else {
                    chunk[0] as u32
                };
                self.weapon.weapon_flags = Some(flag_val);
                self.has_weapon_data = true;
            }

            72 if chunk.len() >= 4 => {
                self.weapon.speed_modifier = parse_f32_safe(chunk);
                self.has_weapon_data = true;
            }

            74 if chunk.len() >= 4 => {
                self.weapon.attack_range = parse_f32_safe(chunk);
                self.has_weapon_data = true;
            }

            83 if self.item_type_id == 0x0046200B && chunk.len() >= 4 => {
                self.equip.armor_value = Some(u32::from_le_bytes(
                    chunk[0..4].try_into().unwrap_or_default(),
                ));
                self.has_equip_data = true;
            }

            137 if !chunk.is_empty() => {
                self.physics.world_collision = chunk[0] != 0;
            }

            138 if !chunk.is_empty() => {
                self.physics.is_buoyant = chunk[0] != 0;
            }

            139 if !chunk.is_empty() => {
                self.physics.damage_on_throw = chunk[0] != 0;
            }

            143 => {
                if let Some(pos) = parse_transform_offset(chunk) {
                    self.hold_offset = pos;
                }
            }

            _ => {
                if let Some(s) = read_length_prefixed_string(chunk) {
                    if s.starts_with("Drop ") {
                        self.drop_sound = Some(s);
                        return;
                    } else if s.contains("Impact") || s.contains("Hit") {
                        self.impact_sound = Some(s);
                        return;
                    }
                }
                if ![23, 28, 36, 75, 81, 140, 141, 19, 1].contains(&id) {
                    self.unmapped_properties.push(RawAttachmentProp {
                        id,
                        hex: hex::encode_upper(chunk),
                        decoded: serde_json::to_value(
                            crate::engine::container::schema::parse_single_value(chunk),
                        )
                        .ok(),
                    });
                }
            }
        }
    }
}

pub fn export_attachment_to_json(data: &[u8]) -> Result<String> {
    if data.len() < 7 {
        bail!("Data too short for Item / Weapon Attachment");
    }

    let mut out = AttachmentExport::new();

    let direct_type = if data.len() >= 4 {
        u32::from_le_bytes(data[0..4].try_into().unwrap_or_default())
    } else {
        0
    };

    if (direct_type >> 8) == 0x004620 {
        out.is_direct_container = true;
        out.item_type_id = direct_type;

        if let Ok((_, elements)) = parse_typed_container(data) {
            for (id, chunk) in elements {
                if id == 20
                    && let Some(s) = read_length_prefixed_string(&chunk)
                {
                    out.resource_tag = s.clone();
                    if out.internal_model_slot.is_empty() {
                        out.internal_model_slot = s;
                    }
                    continue;
                }
                if id == 25
                    && let Some(s) = read_length_prefixed_string(&chunk)
                {
                    out.item_name = s;
                    continue;
                }
                out.apply(id, &chunk);
            }
        }
    } else {
        let (_, root_elements) =
            parse_chunk_elements(data).context("Failed to parse root Attachment container")?;

        if let Some((_, tag_bytes)) = root_elements.iter().find(|(id, _)| *id == 20)
            && let Some(s) = read_length_prefixed_string(tag_bytes)
        {
            out.resource_tag = s;
        }

        for (root_id, chunk_bytes) in &root_elements {
            if *root_id == 30 {
                continue;
            }

            let payload_opt =
                if chunk_bytes.len() >= 4 && chunk_bytes[2] == 0x46 && chunk_bytes[1] == 0x20 {
                    out.item_type_id =
                        u32::from_le_bytes(chunk_bytes[0..4].try_into().unwrap_or_default());
                    Some(chunk_bytes.as_slice())
                } else if chunk_bytes.starts_with(b"\x01\x01\x00") && chunk_bytes.len() > 6 {
                    Some(&chunk_bytes[6..])
                } else if chunk_bytes.len() >= 8 {
                    // The payload may be prefixed by a length-prefixed slot tag (the wrapped
                    // attachment format stores the item resource blob after the tag name).
                    let tag_len =
                        u32::from_le_bytes(chunk_bytes[0..4].try_into().unwrap_or_default())
                            as usize;
                    if tag_len > 0
                        && tag_len + 4 < chunk_bytes.len()
                        && chunk_bytes[4 + tag_len..].len() >= 4
                        && chunk_bytes[4 + tag_len + 1] == 0x20
                        && chunk_bytes[4 + tag_len + 2] == 0x46
                    {
                        Some(&chunk_bytes[4 + tag_len..])
                    } else {
                        None
                    }
                } else {
                    None
                };

            if let Some(payload) = payload_opt
                && let Ok((type_id, elements)) = parse_typed_container(payload)
            {
                if (type_id >> 8) == 0x004620 {
                    out.item_type_id = type_id;
                }

                for (id, chunk) in elements {
                    out.apply(id, &chunk);
                }
            }
        }

        if let Some((_, snd_bytes)) = root_elements.iter().find(|(id, _)| *id == 30)
            && let Some(pos) = snd_bytes.windows(4).position(|w| w == b"\x57\x00\x00\x04")
            && let Ok((_, s_elements)) = parse_typed_container(&snd_bytes[pos..])
        {
            for (sid, sdata) in s_elements {
                if sid == 10
                    && let Some(s) = read_length_prefixed_string(&sdata)
                {
                    out.sound_bank = s;
                }
            }
        }
    }

    if (out.item_name == "Item" || out.item_name == "noname") && !out.submesh_name.is_empty() {
        out.item_name = out.submesh_name.clone();
    }

    let metadata = AttachmentEngineMetadataJson {
        resource_tag: out.resource_tag,
        type_id_hex: format!("{:08X}", out.item_type_id),
        type_id: Some(out.item_type_id),
        is_direct_container: out.is_direct_container,
        unmapped_properties: out.unmapped_properties,
    };

    let item_json = ItemAttachmentJson {
        _engine_metadata: metadata,
        item_name: out.item_name,
        internal_model_slot: out.internal_model_slot,
        mesh_package: out.mesh_package,
        submesh_name: out.submesh_name,
        sound_bank: out.sound_bank,
        drop_sound: out.drop_sound,
        impact_sound: out.impact_sound,
        hold_offset: out.hold_offset,
        flags: out.flags,
        socket: out.socket,
        physics: out.physics,
        equipment_config: if out.has_equip_data {
            Some(out.equip)
        } else {
            None
        },
        weapon_config: if out.has_weapon_data {
            Some(out.weapon)
        } else {
            None
        },
        breakable_config: if out.has_breakable_data {
            Some(out.breakable)
        } else {
            None
        },
    };

    serde_json::to_string_pretty(&item_json).map_err(|e| anyhow::anyhow!(e))
}
