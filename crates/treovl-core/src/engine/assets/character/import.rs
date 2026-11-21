//! Import of the JSON model back into the character actor container.

use anyhow::{Context, Result};
use serde_json::Value;
use std::path::Path;

use crate::engine::container::schema::elements_from_json;

use super::actor::attachments::build_actor_attachments;
use super::actor::config::{build_alert_distance, build_collision_filter, build_ragdoll_config};
use super::actor::embedded::{
    rebuild_embedded_facefx, rebuild_lua_component, update_lifeforce_color,
};
use super::actor::equipment::{build_armor_tint_palette, build_full_equipment_loadout};

use super::actor::types::*;
use super::breakable::build_breakable_blocks;
use crate::engine::assets::{
    build_chunk_from_elements_with_endian, build_typed_container_with_endian,
};
use crate::engine::format::{Endian, serialize_container_payload_with_endian};

/// Reads every embedded FACE blob file referenced by the JSON. Older JSON
/// only has `embedded_facefx_file`; newer data lists all of them.
fn gather_facefx_blobs(parsed: &CharacterActorJson, project_dir: Option<&Path>) -> Vec<Vec<u8>> {
    let Some(base_dir) = project_dir else {
        return Vec::new();
    };
    let mut paths: Vec<&str> = parsed
        .embedded_facefx_files
        .iter()
        .map(String::as_str)
        .collect();
    if paths.is_empty()
        && let Some(ref single) = parsed.embedded_facefx_file
    {
        paths.push(single);
    }
    paths
        .iter()
        .filter_map(|rel| std::fs::read(base_dir.join(rel)).ok())
        .collect()
}

pub fn import_character_from_json(json_str: &str) -> Result<Vec<u8>> {
    import_character_from_json_with_externals(json_str, None, None, Endian::Little, None)
}

pub fn import_character_from_json_files(
    json_str: &str,
    project_dir: Option<&Path>,
    endian: Endian,
) -> Result<Vec<u8>> {
    let parsed: CharacterActorJson = serde_json::from_str(json_str)?;

    let external_lua = if let Some(ref script_rel) = parsed.lua_script_file
        && let Some(base_dir) = project_dir
    {
        std::fs::read_to_string(base_dir.join(script_rel)).ok()
    } else {
        None
    };

    let external_facefx = gather_facefx_blobs(&parsed, project_dir);

    import_character_from_json_with_external_blobs(
        json_str,
        external_lua.as_deref(),
        &external_facefx,
        endian,
        None,
    )
}

pub fn import_character_from_json_files_with_baseline(
    json_str: &str,
    project_dir: Option<&Path>,
    endian: Endian,
    baseline: Option<&[u8]>,
) -> Result<Vec<u8>> {
    let parsed: CharacterActorJson = serde_json::from_str(json_str)?;

    let external_lua = if let Some(ref script_rel) = parsed.lua_script_file
        && let Some(base_dir) = project_dir
    {
        std::fs::read_to_string(base_dir.join(script_rel)).ok()
    } else {
        None
    };

    let external_facefx = gather_facefx_blobs(&parsed, project_dir);

    import_character_from_json_with_external_blobs(
        json_str,
        external_lua.as_deref(),
        &external_facefx,
        endian,
        baseline,
    )
}

pub fn import_character_from_json_with_externals(
    json_str: &str,
    external_lua: Option<&str>,
    external_facefx: Option<&[u8]>,
    endian: Endian,
    baseline: Option<&[u8]>,
) -> Result<Vec<u8>> {
    let blobs: Vec<Vec<u8>> = external_facefx
        .map(|b| vec![b.to_vec()])
        .unwrap_or_default();
    import_character_from_json_with_external_blobs(json_str, external_lua, &blobs, endian, baseline)
}

/// Variant of [`import_character_from_json_with_externals`] that rebuilds all
/// embedded FACE blobs (a character chunk can carry 2-7 of them in O2).
pub fn import_character_from_json_with_external_blobs(
    json_str: &str,
    external_lua: Option<&str>,
    external_facefx: &[Vec<u8>],
    endian: Endian,
    baseline: Option<&[u8]>,
) -> Result<Vec<u8>> {
    let json_value: Value =
        serde_json::from_str(json_str).context("Syntax error in Character Actor JSON format")?;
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
            u32::from_str_radix(type_id_hex.trim_start_matches("0x"), 16).unwrap_or(0x00464003);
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
        if let Some(s) = get_node(&["identity", "character_name", "value"]).and_then(Value::as_str)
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
            get_node(&["identity", "entity_handle", "value", "u32"]).and_then(Value::as_u64)
        {
            set_bytes(&mut elements, 22, endian.u32_to_bytes(u as u32).to_vec());
        }
        if let Some(f) =
            get_node(&["combat_attributes", "threat_level", "value", "f32"]).and_then(Value::as_f64)
        {
            set_bytes(&mut elements, 100, endian.f32_to_bytes(f as f32).to_vec());
        }
        if let Some(b) =
            get_node(&["combat_attributes", "is_elite_or_boss", "value"]).and_then(Value::as_bool)
        {
            set_bytes(&mut elements, 101, vec![if b { 1 } else { 0 }]);
        }
        if let Some(sockets) = json_value.get("socket_offsets") {
            for tag in [86u32, 128u32] {
                if let Some(entry) = elements.iter_mut().find(|(id, _, _)| *id == tag)
                    && let Some(patched) = crate::engine::container::schema::patch_socket_offsets(
                        &entry.2, sockets, endian,
                    )
                {
                    entry.2 = patched;
                }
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

    let parsed: CharacterActorJson =
        serde_json::from_str(json_str).context("Syntax error in Character Actor JSON format")?;

    let clean_type_id = parsed
        ._engine_metadata
        .type_id_hex
        .trim()
        .trim_start_matches("0x")
        .trim_start_matches("0X");
    let type_id = u32::from_str_radix(clean_type_id, 16).with_context(|| {
        format!(
            "Invalid TypeID hex: '{}'",
            parsed._engine_metadata.type_id_hex
        )
    })?;

    let is_breakable = type_id == 0x00463018;
    let mut elements = Vec::new();

    let updated_lua = external_lua
        .map(|s| s.to_string())
        .or_else(|| parsed.embedded_lua_script.clone());

    for block in &parsed._engine_metadata.unmapped_raw_blocks {
        if let Ok(chunk_bytes) = hex::decode(&block.hex) {
            let mut final_bytes = chunk_bytes;
            if block.id == 117
                && let Some(ref color) = parsed.lifeforce_color
            {
                final_bytes = update_lifeforce_color(&final_bytes, color);
            }
            elements.push((block.id, final_bytes));
        }
    }

    if let Some(baby) = parsed.is_baby {
        elements.push((162, vec![if baby { 1 } else { 0 }]));
    }

    // Reconstruction of Chunk 22 (Preserving Entity Handle / Map UID)
    let chunk22_val = if let Some(ref handle) = parsed.entity_handle {
        let tag_byte = handle
            .domain_tag
            .as_bytes()
            .first()
            .copied()
            .unwrap_or(b'M');
        (tag_byte as u32) << 24 | (handle.uid & 0x00FF_FFFF)
    } else if let Some(ref raw_h) = parsed._engine_metadata.raw_flags_hex {
        let clean_hex = raw_h
            .trim()
            .trim_start_matches("0x")
            .trim_start_matches("0X");
        u32::from_str_radix(clean_hex, 16).unwrap_or(0x4D00_0000)
    } else if let Some(ref flags) = parsed.actor_flags {
        let mut mask = 0x2140_0000u32;
        if flags.casts_dynamic_shadows {
            mask |= 0x2000_0000;
        }
        if flags.can_be_targeted {
            mask |= 0x0100_0000;
        }
        if flags.ragdoll_on_death {
            mask |= 0x0040_0000;
        }
        if !is_breakable
            && let Some(civilian) = flags.is_civilian
            && civilian
        {
            mask |= 0x0000_0002;
        }
        mask
    } else {
        0x4D00_0001
    };

    elements.push((22, endian.u32_to_bytes(chunk22_val).to_vec()));

    let is_en = parsed
        .combat_attributes
        .as_ref()
        .and_then(|a| a.is_enabled)
        .unwrap_or(true);
    elements.push((23, vec![if is_en { 1 } else { 0 }]));

    if is_breakable {
        let stance_byte = parsed
            .state_and_rewards
            .as_ref()
            .and_then(|sr| sr.stance_id)
            .unwrap_or(0);
        elements.push((28, vec![stance_byte]));

        let base_health = parsed
            .combat_attributes
            .as_ref()
            .and_then(|a| a.base_health);
        let breakable_elems = build_breakable_blocks(
            parsed.breakable_config.as_ref(),
            base_health,
            updated_lua.as_deref(),
            endian,
        );
        elements.extend(breakable_elems);
    } else {
        if let Some(ref sr) = parsed.state_and_rewards {
            if let Some(s) = sr.stance_id {
                elements.push((28, vec![s]));
            }
            if let Some(st) = sr.is_stunned {
                elements.push((120, vec![if st { 1 } else { 0 }]));
            }
            if let Some(deg) = sr.rotation_angle_limit_deg {
                elements.push((122, endian.f32_to_bytes(deg).to_vec()));
            } else if let Some(exp) = sr.experience_reward {
                elements.push((122, endian.u32_to_bytes(exp).to_vec()));
            }
            if let Some(dir) = sr.rotation_direction {
                elements.push((123, endian.f32_to_bytes(dir).to_vec()));
            } else if let Some(loot) = sr.loot_drop_multiplier {
                elements.push((123, endian.u32_to_bytes(loot).to_vec()));
            }
        }

        if let Some(ref attrs) = parsed.combat_attributes {
            if let Some(arch) = attrs.archetype_id {
                elements.push((26, endian.u32_to_bytes(arch).to_vec()));
            }
            if let Some(mat_id) = attrs.physics_material_id {
                elements.push((46, endian.u32_to_bytes(mat_id).to_vec()));
            }
            if let Some(v) = attrs.move_speed_scale {
                elements.push((61, endian.f32_to_bytes(v).to_vec()));
            }
            if let Some(v) = attrs.turn_speed_scale {
                elements.push((62, endian.f32_to_bytes(v).to_vec()));
            }
            if let Some(v) = attrs.perception_radius {
                elements.push((64, endian.f32_to_bytes(v).to_vec()));
            }
            if let Some(v) = attrs.collision_radius {
                elements.push((65, endian.f32_to_bytes(v).to_vec()));
            }
            if let Some(v) = attrs.engagement_distance {
                elements.push((66, endian.f32_to_bytes(v).to_vec()));
            }
            if let Some(fid) = attrs.faction_id {
                elements.push((74, endian.u32_to_bytes(fid).to_vec()));
            }
            if let Some(dist) = attrs.interaction_distance {
                elements.push((75, endian.f32_to_bytes(dist).to_vec()));
            }
            if let Some(v) = attrs.interaction_height {
                elements.push((78, endian.f32_to_bytes(v).to_vec()));
            }
            if let Some(active) = attrs.is_active_on_spawn {
                elements.push((77, vec![if active { 1 } else { 0 }]));
            }
            if let Some(v) = attrs.vision_cone_degrees {
                elements.push((79, endian.f32_to_bytes(v.to_radians()).to_vec()));
            }
            if let Some(v) = attrs.mass {
                elements.push((80, endian.f32_to_bytes(v).to_vec()));
            }
            if let Some(v) = attrs.step_height {
                elements.push((81, endian.f32_to_bytes(v).to_vec()));
            }
            if let Some(v) = attrs.stopping_distance {
                elements.push((82, endian.f32_to_bytes(v).to_vec()));
            }
            if let Some(v) = attrs.base_health {
                elements.push((83, endian.f32_to_bytes(v).to_vec()));
            }
            if let Some(v) = attrs.max_attackers_count {
                elements.push((84, vec![v as u8]));
            }
            if let Some(v) = attrs.aggro_decay_rate {
                elements.push((85, endian.f32_to_bytes(v).to_vec()));
            }
            if let Some(mounted) = attrs.can_be_mounted {
                elements.push((87, vec![if mounted { 1 } else { 0 }]));
            }
            if let Some(v) = attrs.max_chase_distance {
                elements.push((89, endian.f32_to_bytes(v).to_vec()));
            }
            if let Some(v) = attrs.jump_force {
                elements.push((91, endian.f32_to_bytes(v).to_vec()));
            }
            if let Some(ref h) = attrs.behavior_state_flags
                && let Ok(b) = hex::decode(h)
            {
                elements.push((95, b));
            }
            if let Some(tl) = attrs.threat_level {
                elements.push((100, endian.f32_to_bytes(tl).to_vec()));
            }
            if let Some(elite) = attrs.is_elite_or_boss {
                elements.push((101, endian.u32_to_bytes(if elite { 1 } else { 0 }).to_vec()));
            }
            if let Some(dist) = attrs.alert_distance {
                elements.push((114, build_alert_distance(dist, endian)));
            }
            if let Some(v) = attrs.hit_reaction_force {
                elements.push((121, endian.f32_to_bytes(v).to_vec()));
            }
            if let Some(v) = attrs.melee_attack_range {
                elements.push((125, endian.f32_to_bytes(v).to_vec()));
            }
            if let Some(swim) = attrs.can_swim {
                elements.push((126, vec![if swim { 1 } else { 0 }]));
            }
            if let Some(interrupted) = attrs.can_be_interrupted {
                elements.push((134, vec![if interrupted { 1 } else { 0 }]));
            }
            if let Some(v) = attrs.ranged_attack_range {
                elements.push((135, endian.f32_to_bytes(v).to_vec()));
            }
            if let Some(v) = attrs.ranged_cooldown_sec {
                elements.push((136, endian.f32_to_bytes(v).to_vec()));
            }
            if let Some(v) = attrs.explosion_damage {
                elements.push((137, endian.f32_to_bytes(v).to_vec()));
            }
            if let Some(v) = attrs.wander_radius {
                elements.push((138, endian.f32_to_bytes(v).to_vec()));
            }
            if let Some(v) = attrs.aggro_range {
                elements.push((140, endian.f32_to_bytes(v).to_vec()));
            }
            if let Some(radii) = attrs.aura_radii {
                elements.push((305, endian.f32_to_bytes(radii[0]).to_vec()));
                elements.push((306, endian.f32_to_bytes(radii[1]).to_vec()));
                elements.push((307, endian.f32_to_bytes(radii[2]).to_vec()));
                elements.push((308, endian.f32_to_bytes(radii[3]).to_vec()));
            }
            if let Some(aim) = attrs.forward_aim_vector {
                let mut buf = Vec::with_capacity(12);
                let _ = endian.write_f32(&mut buf, aim[0]);
                let _ = endian.write_f32(&mut buf, aim[1]);
                let _ = endian.write_f32(&mut buf, aim[2]);
                elements.push((154, buf));
            }
            if let Some(v) = attrs.damage_multiplier {
                elements.push((155, endian.f32_to_bytes(v).to_vec()));
            }
            if let Some(ik) = attrs.enable_foot_ik {
                elements.push((164, endian.u32_to_bytes(if ik { 1 } else { 0 }).to_vec()));
            }
        }

        if let Some(ref loadout) = parsed.equipment_loadout {
            if !elements.iter().any(|(id, _)| *id == 63) {
                elements.push((63, build_full_equipment_loadout(loadout, endian)));
            }
        } else if let Some(ref eq) = parsed.equipment
            && !elements.iter().any(|(id, _)| *id == 63)
        {
            elements.push((29, vec![1, 40, 0, 2, 40, 0, 43, 4, 1, 1, 0, 0, 0]));
            let item_sub = vec![(20, endian.write_length_prefixed_string(&eq.item_name))];
            let item_blob = build_typed_container_with_endian(0x00464010, &item_sub, endian);
            elements.push((63, item_blob));
        }

        if !parsed.armor_tint_palette.is_empty() && !elements.iter().any(|(id, _)| *id == 304) {
            elements.push((
                304,
                build_armor_tint_palette(&parsed.armor_tint_palette, endian),
            ));
        }

        if let Some(ref hex_str) = parsed.raw_customization_set_hex
            && let Ok(raw_bytes) = hex::decode(hex_str)
            && !elements.iter().any(|(id, _)| *id == 303)
        {
            elements.push((303, raw_bytes));
        }

        if let Some(ref timings) = parsed.timing_parameters {
            if let Some(v) = timings.stumble_recovery_time_sec {
                elements.push((119, endian.f32_to_bytes(v).to_vec()));
            }
            if let Some(v) = timings.attack_windup_time_sec {
                elements.push((127, endian.f32_to_bytes(v).to_vec()));
            }
            if let Some(v) = timings.attack_cooldown_time_sec {
                elements.push((131, endian.f32_to_bytes(v).to_vec()));
            }
            if let Some(v) = timings.block_window_time_sec {
                elements.push((132, endian.f32_to_bytes(v).to_vec()));
            }
            if let Some(v) = timings.invulnerability_time_sec {
                elements.push((133, endian.f32_to_bytes(v).to_vec()));
            }
            if let Some(v) = timings.stumble_cooldown_sec {
                elements.push((142, endian.f32_to_bytes(v).to_vec()));
            }
            if let Some(v) = timings.secondary_cooldown_sec {
                elements.push((143, endian.f32_to_bytes(v).to_vec()));
            }
            if let Some(v) = timings.hit_recovery_cooldown_sec {
                elements.push((144, endian.f32_to_bytes(v).to_vec()));
            }
            if let Some(d) = timings.physics_damping {
                elements.push((110, endian.f32_to_bytes(d).to_vec()));
            }
        }

        if let Some(ref cfg) = parsed.ragdoll_config {
            elements.push((129, build_ragdoll_config(cfg, endian)));
        }

        if let Some(ref f) = parsed.collision_filter {
            elements.push((159, build_collision_filter(f, endian)));
        }

        if !parsed.socket_offsets.is_empty() {
            elements.push((128, build_actor_attachments(&parsed.socket_offsets, endian)));
        }
        if let Some(ho) = parsed.hold_offset
            && !elements.iter().any(|(id, _)| *id == 300)
        {
            let mut b = vec![1u8, 20, 0];
            let _ = endian.write_f32(&mut b, ho[0]);
            let _ = endian.write_f32(&mut b, ho[1]);
            let _ = endian.write_f32(&mut b, ho[2]);
            elements.push((300, b));
        }

        elements.push((72, vec![1, 0x16, 0, 1, 0x14, 0, 0x7E, 0, 0, 0]));
        elements.push((88, vec![1, 1, 0, 0]));
        elements.push((90, endian.u32_to_bytes(3).to_vec()));
        elements.push((92, vec![0, 0, 0, 0]));
        elements.push((93, vec![0]));
        elements.push((94, vec![0]));
        elements.push((96, vec![0]));
        elements.push((97, vec![0]));
        elements.push((98, vec![0]));
        elements.push((102, vec![0, 0, 0, 0]));
        elements.push((105, vec![1, 1, 0, 0]));
        if let Some(ref ds) = parsed.drop_sound {
            let s_sub = vec![(20, endian.write_length_prefixed_string(ds))];
            let s_blob = build_chunk_from_elements_with_endian(false, &s_sub, endian);
            let wrap = vec![(25, vec![1, 0, 0, 0]), (28, vec![1, 0, 0, 0]), (40, s_blob)];
            let trigger = build_typed_container_with_endian(0x00460758, &wrap, endian);
            elements.push((
                106,
                build_chunk_from_elements_with_endian(true, &[(0, trigger)], endian),
            ));
        }
        elements.push((111, vec![0xFF, 0xFF, 0xFF, 0xFF]));
        if !elements.iter().any(|(id, _)| *id == 114) {
            elements.push((114, vec![1, 0x22, 0, 0, 0, 0, 0x40]));
        }
        elements.push((
            118,
            vec![
                5, 0x29, 0, 0x2A, 1, 0x2B, 2, 0x2C, 3, 0x2D, 7, 0, 0, 0, 1, 1, 0, 0, 1, 1, 0, 0,
            ],
        ));
        elements.push((124, vec![0, 0, 0, 0]));
        if !elements.iter().any(|(id, _)| *id == 134) {
            elements.push((134, vec![1]));
        }
        if !elements.iter().any(|(id, _)| *id == 144) {
            elements.push((144, vec![0, 0, 0x80, 0x3F]));
        }
        elements.push((147, vec![1, 0x1F, 0, 2, 0x28, 0, 0x29, 1, 0, 1, 0x29, 0, 0]));
        elements.push((148, vec![1, 0x16, 0, 0]));
        elements.push((152, vec![0]));
        elements.push((153, vec![1, 1, 0, 0]));
        elements.push((161, vec![1, 1, 0, 0]));
        elements.push((167, vec![0]));

        if let Some(ref lua_code) = updated_lua
            && !elements.iter().any(|(id, _)| *id == 115)
        {
            elements.push((115, rebuild_lua_component(&[], lua_code)));
        }
    }

    let _ = is_breakable;

    elements.push((19, vec![0xFF, 0xFF, 0xFF, 0xFF]));
    elements.push((1, vec![0]));

    if let Some(ref fxa) = parsed.facefx_actor {
        elements.push((139, endian.write_length_prefixed_string(fxa)));
    }

    if !external_facefx.is_empty() {
        // The blobs were sliced up to the next FACE magic, so concatenating
        // them reproduces the original element-11 payload (bookkeeping tails
        // included). Rebuild one element 166 carrying all of them.
        let mut combined = Vec::new();
        for blob in external_facefx {
            combined.extend_from_slice(blob);
        }
        elements.push((166, rebuild_embedded_facefx(&[], &combined, endian)));
    }

    // Preserve the elements we do not model, so that nothing is dropped when a
    // character is re-imported. The modelled elements keep their precedence.
    if let Some(baseline) = baseline {
        let owned: std::collections::HashSet<u32> = elements.iter().map(|(id, _)| *id).collect();
        if let Ok((_, baseline_elements)) = crate::engine::assets::parse_typed_container(baseline) {
            for (id, bytes) in &baseline_elements {
                if !owned.contains(id) {
                    elements.push((*id, bytes.clone()));
                }
            }
            // For the elements we do model, prefer the baseline bytes whenever the
            // rebuild shrank them, so that no data is lost on a round trip.
            for (id, baseline_bytes) in &baseline_elements {
                if let Some((_, modelled_bytes)) = elements.iter_mut().find(|(i, _)| *i == *id)
                    && modelled_bytes.len() < baseline_bytes.len()
                {
                    *modelled_bytes = baseline_bytes.clone();
                }
            }
        }
    }

    elements.sort_by_key(|&(id, _)| id);
    Ok(build_typed_container_with_endian(
        type_id, &elements, endian,
    ))
}
