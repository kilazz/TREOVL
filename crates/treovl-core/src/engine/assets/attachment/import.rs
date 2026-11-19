use anyhow::{Context, Result};
use serde_json::Value;

use crate::engine::container::schema::elements_from_json;

use super::transform::build_transform_offset;
use super::triggers::rebuild_item_trigger_actions;
use super::types::*;
use crate::engine::assets::socket::build_socket_data;
use crate::engine::assets::{
    build_chunk_from_elements_with_endian, build_typed_container_with_endian,
};
use crate::engine::format::{Endian, serialize_container_payload_with_endian};
pub fn import_attachment_from_json(json_str: &str) -> Result<Vec<u8>> {
    import_attachment_from_json_with_endian(json_str, Endian::Little)
}

pub fn import_attachment_from_json_with_endian(json_str: &str, endian: Endian) -> Result<Vec<u8>> {
    let json_value: Value =
        serde_json::from_str(json_str).context("Syntax error in Item Attachment JSON format")?;
    let version = json_value
        .get("format_version")
        .and_then(Value::as_u64)
        .unwrap_or(1);
    if version >= 2
        && let Some(elements) = elements_from_json(&json_value)
        && let Some(type_id_hex) = json_value
            .get("_engine_metadata")
            .and_then(|m| m.get("type_id_hex"))
            .and_then(Value::as_str)
    {
        let type_id =
            u32::from_str_radix(type_id_hex.trim_start_matches("0x"), 16).unwrap_or(0x0046200D);
        let mut out = Vec::new();
        let _ = endian.write_u32(&mut out, type_id);
        out.extend(serialize_container_payload_with_endian(
            elements
                .iter()
                .map(|(id, large, data)| (*id, *large, data.as_slice())),
            endian,
        ));
        return Ok(out);
    }

    let parsed: ItemAttachmentJson =
        serde_json::from_str(json_str).context("Syntax error in Item Attachment JSON format")?;

    let type_id = u32::from_str_radix(
        parsed
            ._engine_metadata
            .type_id_hex
            .trim()
            .trim_start_matches("0x"),
        16,
    )
    .unwrap_or(0x0046200D);

    let mut item_sub = Vec::new();
    item_sub.push((
        20,
        endian.write_length_prefixed_string(&parsed.internal_model_slot),
    ));
    item_sub.push((21, endian.write_length_prefixed_string(&parsed.item_name)));

    let raw_hex = parsed
        .flags
        .raw_mask_hex
        .trim()
        .trim_start_matches("0x")
        .trim_start_matches("0X");
    let mut flag_bits = u32::from_str_radix(raw_hex, 16).unwrap_or(0x21400000);

    if parsed.flags.is_pickable {
        flag_bits |= 0x01;
    }
    if parsed.flags.cast_shadows {
        flag_bits |= 0x08;
    }
    if parsed.flags.drop_physics {
        flag_bits |= 0x0040_0000;
    }
    item_sub.push((22, endian.u32_to_bytes(flag_bits).to_vec()));

    item_sub.push((23, vec![1u8]));
    item_sub.push((28, vec![0u8]));
    item_sub.push((29, build_socket_data(&parsed.socket)));

    let mesh_elems = vec![
        (
            20,
            endian.write_length_prefixed_string(&parsed.mesh_package),
        ),
        (
            21,
            endian.write_length_prefixed_string(&parsed.submesh_name),
        ),
    ];
    item_sub.push((
        30,
        build_chunk_from_elements_with_endian(false, &mesh_elems, endian),
    ));

    item_sub.push((35, endian.u32_to_bytes(parsed.physics.category_id).to_vec()));
    item_sub.push((36, vec![1u8, 1, 0, 0]));
    item_sub.push((
        137,
        vec![
            if parsed.physics.world_collision {
                1u8
            } else {
                0u8
            },
            1,
            0,
            0,
        ],
    ));
    item_sub.push((138, vec![if parsed.physics.is_buoyant { 1u8 } else { 0u8 }]));
    item_sub.push((
        139,
        vec![
            if parsed.physics.damage_on_throw {
                1u8
            } else {
                0u8
            },
            1,
            0,
            0,
        ],
    ));
    item_sub.push((140, vec![1u8, 1, 0, 0]));
    item_sub.push((141, vec![1u8, 1, 0, 0]));

    item_sub.push((143, build_transform_offset(parsed.hold_offset, endian)));

    if let Some(ref e) = parsed.equipment_config {
        if let Some(pr) = e.power_rating {
            item_sub.push((26, endian.u32_to_bytes(pr).to_vec()));
        }
        if let Some(cat) = e.equipment_category {
            item_sub.push((34, vec![cat]));
        }
        if let Some(av) = e.armor_value {
            item_sub.push((83, endian.u32_to_bytes(av).to_vec()));
        }
    }

    if let Some(ref w) = parsed.weapon_config {
        if let Some(t2h) = w.is_two_handed {
            item_sub.push((40, vec![if t2h { 1 } else { 0 }]));
        }
        if !w.impact_actions.is_empty() {
            item_sub.push((
                41,
                rebuild_item_trigger_actions(&w.impact_actions, endian).unwrap_or_default(),
            ));
        }
        if let Some(dmg) = w.damage_multiplier {
            item_sub.push((70, endian.f32_to_bytes(dmg).to_vec()));
        }
        if let Some(wf) = w.weapon_flags {
            if wf <= 0xFF {
                item_sub.push((71, vec![wf as u8]));
            } else {
                item_sub.push((71, endian.u32_to_bytes(wf).to_vec()));
            }
        }
        if let Some(spd) = w.speed_modifier {
            item_sub.push((72, endian.f32_to_bytes(spd).to_vec()));
        }
        if let Some(rng) = w.attack_range {
            item_sub.push((74, endian.f32_to_bytes(rng).to_vec()));
        }
    }

    if let Some(ref b) = parsed.breakable_config {
        if let Some(h) = b.base_health {
            item_sub.push((40, endian.f32_to_bytes(h).to_vec()));
        }
        if let Some(ref s) = b.break_sound {
            item_sub.push((41, build_embedded_string(s, endian)));
        }
        if let Some(ref s) = b.fuse_sound {
            item_sub.push((42, build_embedded_string(s, endian)));
        }
        if let Some(id) = b.physics_material_id {
            item_sub.push((43, endian.u32_to_bytes(id).to_vec()));
        }
        if let Some(sp) = b.spawn_particles {
            item_sub.push((44, vec![if sp { 1 } else { 0 }]));
        }
        if let Some(ref s) = b.impact_sound_alt {
            item_sub.push((45, build_embedded_string(s, endian)));
        }
        if !b.fuse_actions.is_empty() {
            item_sub.push((
                48,
                rebuild_item_trigger_actions(&b.fuse_actions, endian).unwrap_or_default(),
            ));
        }
        if !b.break_actions.is_empty() {
            item_sub.push((
                49,
                rebuild_item_trigger_actions(&b.break_actions, endian).unwrap_or_default(),
            ));
        }
        if let Some(ref hex) = b.debris_config_hex
            && let Ok(bytes) = hex::decode(hex)
        {
            item_sub.push((50, bytes));
        }
        if let Some(af) = b.auto_fuse {
            item_sub.push((51, vec![if af { 1 } else { 0 }]));
        }
    }

    if matches!(
        type_id,
        0x00462011 | 0x00462015 | 0x00462017 | 0x0046201B | 0x00462021
    ) && !item_sub.iter().any(|(id, _)| *id == 75)
    {
        item_sub.push((75, vec![1, 1, 0, 0]));
    }
    if type_id == 0x0046200B && !item_sub.iter().any(|(id, _)| *id == 81) {
        item_sub.push((81, vec![1, 1, 0, 0]));
    }

    for prop in parsed._engine_metadata.unmapped_properties {
        if let Ok(b) = hex::decode(&prop.hex) {
            item_sub.push((prop.id, b));
        }
    }

    item_sub.push((19, vec![0xFF, 0xFF, 0xFF, 0xFF]));
    item_sub.push((1, vec![0u8]));
    item_sub.sort_by_key(|&(id, _)| id);

    let item_resource_blob = build_typed_container_with_endian(type_id, &item_sub, endian);

    if parsed._engine_metadata.is_direct_container {
        return Ok(item_resource_blob);
    }

    let sound_elems = vec![
        (10, endian.write_length_prefixed_string(&parsed.sound_bank)),
        (11, vec![0, 0, 0, 0]),
    ];
    let sound_blob = build_typed_container_with_endian(0x0400_0057, &sound_elems, endian);

    let mut prefix_21 = Vec::new();
    let slot_tag = parsed
        .internal_model_slot
        .split('\\')
        .next()
        .unwrap_or("9872")
        .trim_start_matches('[')
        .trim_end_matches(']');
    prefix_21.extend_from_slice(&endian.write_length_prefixed_string(slot_tag));
    prefix_21.extend_from_slice(&item_resource_blob);

    let root_elements = vec![
        (
            20,
            endian.write_length_prefixed_string(&parsed._engine_metadata.resource_tag),
        ),
        (21, prefix_21),
        (30, sound_blob),
    ];

    Ok(build_chunk_from_elements_with_endian(
        false,
        &root_elements,
        endian,
    ))
}
