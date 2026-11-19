use anyhow::{Context, Result};
use serde_json::Value;

use crate::engine::container::schema::elements_from_json;

use super::sub_spell::rebuild_sub_spell_link;
use super::triggers::{rebuild_projectile_trigger_actions, rebuild_projectile_trigger_events};
use super::types::*;
use crate::engine::assets::socket::build_socket_data;
use crate::engine::assets::{
    build_chunk_from_elements_with_endian, build_typed_container_with_endian,
};
use crate::engine::format::{Endian, serialize_container_payload_with_endian};
pub fn import_projectile_from_json(json_str: &str, endian: Endian) -> Result<Vec<u8>> {
    let json_value: Value =
        serde_json::from_str(json_str).context("Syntax error in Projectile JSON format")?;
    let version = json_value
        .get("format_version")
        .and_then(Value::as_u64)
        .unwrap_or(1);
    if version >= 2
        && let Some(mut elements) = elements_from_json(&json_value)
        && let Some(type_id_hex) = json_value
            .get("_engine_metadata")
            .and_then(|m| m.get("type_id_hex"))
            .and_then(Value::as_str)
    {
        let type_id =
            u32::from_str_radix(type_id_hex.trim_start_matches("0x"), 16).unwrap_or(0x00463006);

        let semantic = json_value.get("semantic_view");
        let get_node = |path: &[&str]| -> Option<&Value> {
            let mut node = semantic;
            for key in path {
                node = node.and_then(|n| n.get(*key));
            }
            node
        };
        let set_bytes = |elements: &mut Vec<(u32, bool, Vec<u8>)>, tag: u32, data: Vec<u8>| {
            if let Some(entry) = elements.iter_mut().find(|(id, _, _)| *id == tag) {
                entry.2 = data;
            } else {
                elements.push((tag, false, data));
            }
        };

        if let Some(s) = get_node(&["identity", "projectile_name", "value"]).and_then(Value::as_str)
        {
            set_bytes(&mut elements, 21, endian.write_length_prefixed_string(s));
        }
        if let Some(s) = get_node(&["identity", "resource_tag", "value"]).and_then(Value::as_str) {
            set_bytes(&mut elements, 20, endian.write_length_prefixed_string(s));
        }
        for (tag, sub_tag, path) in [(30u32, 20u32, "object_path"), (31, 21, "model_name")] {
            let Some(text) = get_node(&["model_binding", path, "value"]).and_then(Value::as_str)
            else {
                continue;
            };
            if let Some(entry) = elements.iter_mut().find(|(id, _, _)| *id == tag)
                && let Some(patched) = crate::engine::container::schema::patch_nested_string(
                    &entry.2, sub_tag, text, endian,
                )
            {
                entry.2 = patched;
            }
        }
        if let Some(u) =
            get_node(&["identity", "raw_flags", "value", "u32"]).and_then(Value::as_u64)
        {
            set_bytes(&mut elements, 22, endian.u32_to_bytes(u as u32).to_vec());
        }
        for (group, field, tag, is_float) in [
            ("hazard_config", "impact_force", 33u32, true),
            ("physics", "collision_type", 32, false),
            ("physics", "damage_scale", 36, true),
            ("physics", "penetration_count", 37, false),
            ("physics", "flight_speed", 38, true),
            ("physics", "flight_duration_sec", 42, true),
            ("physics", "hitbox_radius", 43, true),
            ("physics", "gravity_scale", 46, true),
            ("physics", "max_range", 47, true),
            ("hazard_config", "damage_per_sec", 250, true),
            ("hazard_config", "tick_interval_sec", 251, true),
            ("hazard_config", "inner_radius", 253, true),
            ("hazard_config", "outer_radius", 254, true),
        ] {
            let Some(node) = get_node(&[group, field, "value"]) else {
                continue;
            };
            let data = if is_float {
                node.get("f32")
                    .and_then(Value::as_f64)
                    .map(|v| endian.f32_to_bytes(v as f32).to_vec())
            } else {
                node.get("u32")
                    .and_then(Value::as_u64)
                    .map(|v| endian.u32_to_bytes(v as u32).to_vec())
            };
            if let Some(data) = data {
                set_bytes(&mut elements, tag, data);
            }
        }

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

    let parsed: ProjectileJson =
        serde_json::from_str(json_str).context("Syntax error in Projectile JSON format")?;

    let clean_type_id = parsed
        ._engine_metadata
        .type_id_hex
        .trim()
        .trim_start_matches("0x")
        .trim_start_matches("0X");
    let type_id = u32::from_str_radix(clean_type_id, 16).unwrap_or(0x00463006);

    let mut elements = Vec::new();

    for block in &parsed._engine_metadata.unmapped_raw_blocks {
        if let Ok(chunk_bytes) = hex::decode(&block.hex) {
            elements.push((block.id, chunk_bytes));
        }
    }

    if let Some(ref tag) = parsed.resource_tag {
        elements.push((20, endian.write_length_prefixed_string(tag)));
    }
    elements.push((
        21,
        endian.write_length_prefixed_string(&parsed.projectile_name),
    ));

    let mask = if let Some(ref handle) = parsed.entity_handle {
        let tag_byte = handle
            .domain_tag
            .as_bytes()
            .first()
            .copied()
            .unwrap_or(b'M');
        (tag_byte as u32) << 24 | (handle.uid & 0x00FF_FFFF)
    } else if let Some(ref raw_h) = parsed._engine_metadata.raw_flags_hex {
        let clean = raw_h
            .trim()
            .trim_start_matches("0x")
            .trim_start_matches("0X");
        u32::from_str_radix(clean, 16).unwrap_or(0x0580000C)
    } else {
        0x0580000C
    };
    elements.push((22, endian.u32_to_bytes(mask).to_vec()));

    let en = parsed.is_enabled.unwrap_or(true);
    elements.push((23, vec![if en { 1 } else { 0 }]));

    if let Some(fmode) = parsed.firing_mode {
        elements.push((28, vec![fmode]));
    } else {
        elements.push((28, vec![0u8]));
    }

    if let Some(ref sock) = parsed.socket_config {
        elements.push((29, build_socket_data(sock)));
    } else {
        elements.push((29, vec![1, 40, 0, 2, 40, 0, 43, 4, 1, 1, 0, 0, 0]));
    }

    if let Some(ref mb) = parsed.model_binding {
        let sub_elems = vec![
            (20, endian.write_length_prefixed_string(&mb.object_path)),
            (21, endian.write_length_prefixed_string(&mb.model_name)),
        ];
        let mb_blob = build_chunk_from_elements_with_endian(false, &sub_elems, endian);
        let mb_id = if type_id == 0x00463028 { 31 } else { 30 };
        elements.push((mb_id, mb_blob));
    } else {
        let mb_id = if type_id == 0x00463028 { 31 } else { 30 };
        elements.push((mb_id, vec![0u8]));
    }

    if let Some(ref phys) = parsed.physics {
        if let Some(col) = phys.collision_type {
            elements.push((32, endian.u32_to_bytes(col).to_vec()));
        }
        if let Some(dmg) = phys.damage_scale {
            elements.push((36, endian.f32_to_bytes(dmg).to_vec()));
        }
        if let Some(pen) = phys.penetration_count {
            elements.push((37, endian.u32_to_bytes(pen).to_vec()));
        } else {
            elements.push((37, vec![0, 0, 0, 0]));
        }
        if let Some(spd) = phys.flight_speed {
            elements.push((38, endian.f32_to_bytes(spd).to_vec()));
        }
        if let Some(desp) = phys.despawn_mode {
            elements.push((39, vec![desp as u8]));
        }
        if let Some(dur) = phys.flight_duration_sec {
            elements.push((42, endian.f32_to_bytes(dur).to_vec()));
        }
        if let Some(rad) = phys.hitbox_radius {
            elements.push((43, endian.f32_to_bytes(rad).to_vec()));
        }
        if let Some(grav) = phys.gravity_scale {
            elements.push((46, endian.f32_to_bytes(grav).to_vec()));
        }
        if let Some(range) = phys.max_range {
            let mut blk47 = vec![1u8, 35, 0];
            let _ = endian.write_f32(&mut blk47, range);
            elements.push((47, blk47));
        }
        if let Some(pierce) = phys.pierces_targets {
            elements.push((48, vec![if pierce { 1 } else { 0 }]));
        }
        if let Some(homing) = phys.homing_enabled {
            elements.push((49, vec![if homing { 1 } else { 0 }]));
        }
        if let Some(aoe) = phys.aoe_explosion_radius {
            elements.push((54, endian.f32_to_bytes(aoe).to_vec()));
        }
    }

    if let Some(ref haz) = parsed.hazard_config {
        if let Some(imp) = haz.impact_force {
            elements.push((33, endian.f32_to_bytes(imp).to_vec()));
        }
        if let Some(act) = haz.is_active {
            elements.push((43, vec![if act { 1 } else { 0 }]));
        }
        if let Some(cue) = haz.sound_cue_id {
            elements.push((201, endian.u32_to_bytes(cue).to_vec()));
        } else if !elements.iter().any(|(id, _)| *id == 201) {
            elements.push((201, vec![1, 0x16, 0, 0]));
        }
        if let Some(trig) = haz.trigger_on_contact {
            elements.push((202, vec![if trig { 1 } else { 0 }, 1, 0, 0]));
        }
        if let Some(part) = haz.spawn_particles {
            elements.push((203, vec![if part { 1 } else { 0 }, 1, 0, 0]));
        }
        if let Some(dps) = haz.damage_per_sec {
            elements.push((250, endian.f32_to_bytes(dps).to_vec()));
        }
        if let Some(interval) = haz.tick_interval_sec {
            elements.push((251, endian.f32_to_bytes(interval).to_vec()));
        }
        if let Some(inner) = haz.inner_radius {
            elements.push((253, endian.f32_to_bytes(inner).to_vec()));
        }
        if let Some(outer) = haz.outer_radius {
            let mut blk254 = vec![1u8, 0x1E, 0];
            let _ = endian.write_f32(&mut blk254, outer);
            elements.push((254, blk254));
        }
    }

    if let Some(ho) = parsed.hold_offset {
        let mut blk300 = vec![1u8, 20, 0];
        let _ = endian.write_f32(&mut blk300, ho[0]);
        let _ = endian.write_f32(&mut blk300, ho[1]);
        let _ = endian.write_f32(&mut blk300, ho[2]);
        elements.push((300, blk300));
    }

    if let Some(ref vfx) = parsed.impact_vfx {
        let s_bytes = endian.write_length_prefixed_string(vfx);
        let mut blk44 = vec![1u8, 20, 0, 2, 19, 0, 20, 4, 0xEC, 0, 0, 0];
        blk44.extend_from_slice(&s_bytes);
        elements.push((44, blk44));
    } else if type_id != 0x00463028 {
        elements.push((44, vec![1u8, 20, 0, 0]));
    }

    if let Some(ref svfx) = parsed.secondary_vfx {
        let s_bytes = endian.write_length_prefixed_string(svfx);
        let mut blk45 = vec![1u8, 20, 0];
        blk45.extend_from_slice(&s_bytes);
        elements.push((45, blk45));
    } else if type_id != 0x00463028 {
        elements.push((45, vec![1u8, 20, 0, 0]));
    }

    if !parsed.trigger_events.is_empty() {
        elements.push((
            50,
            rebuild_projectile_trigger_events(&parsed.trigger_events, endian)?,
        ));
    } else if type_id != 0x00463028 {
        elements.push((50, vec![1, 1, 0, 0]));
    }

    if !parsed.trigger_actions.is_empty() {
        let act_blob = rebuild_projectile_trigger_actions(&parsed.trigger_actions, endian)?;
        let act_id = if type_id == 0x00463028 { 41 } else { 52 };
        elements.push((act_id, act_blob));
    } else if type_id != 0x00463028 {
        elements.push((52, vec![1, 1, 0, 0]));
    }

    if let Some(ref sub_spell) = parsed.sub_spell_link {
        elements.push((53, rebuild_sub_spell_link(sub_spell, endian)?));
    } else if type_id != 0x00463028 {
        elements.push((53, vec![1, 1, 0, 0]));
    }

    if let Some(destr) = parsed.destroy_on_impact {
        elements.push((56, vec![if destr { 1 } else { 0 }]));
    }

    if type_id == 0x00463028 {
        if !elements.iter().any(|(id, _)| *id == 70) {
            elements.push((
                70,
                vec![
                    8, 0x28, 0, 0x29, 0x1C, 0x2A, 0x38, 0x2B, 0x54, 0x2C, 0x70, 0x2D, 0x8C, 0x2E,
                    0xA8, 0x2F, 0xC4,
                ],
            ));
        }
        if !elements.iter().any(|(id, _)| *id == 71) {
            elements.push((
                71,
                vec![
                    13, 0x29, 0, 0x2A, 7, 0x2B, 8, 0x2C, 9, 0x2D, 10, 0x64, 11, 0x65, 24, 0x66, 37,
                    0x67, 50, 0x68, 63, 0x69, 76, 0x6A, 89, 0x6B, 102, 1, 10, 0, 0, 0, 0, 0, 0, 0,
                    0, 0,
                ],
            ));
        }
        if !elements.iter().any(|(id, _)| *id == 200) {
            elements.push((
                200,
                vec![
                    7, 0x0C, 0, 0x0D, 4, 0x0E, 5, 0x10, 6, 0x13, 7, 0x16, 8, 0x17, 9, 1, 0x0A, 0,
                    0xBF, 0, 0, 0, 0, 0, 0,
                ],
            ));
        }
        if !elements.iter().any(|(id, _)| *id == 301) {
            elements.push((301, vec![0u8]));
        }
    }

    elements.push((19, vec![0xFF, 0xFF, 0xFF, 0xFF]));
    elements.push((1, vec![0u8]));

    elements.sort_by_key(|&(id, _)| id);
    Ok(build_typed_container_with_endian(
        type_id, &elements, endian,
    ))
}
