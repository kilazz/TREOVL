use anyhow::{Context, Result, bail};

use super::helpers::*;
use super::sub_spell::*;
use super::triggers::*;
use super::types::*;

use crate::engine::assets::character::CharacterModelBinding;
use crate::engine::assets::handle::parse_entity_handle;
use crate::engine::assets::socket::parse_socket_data;
use crate::engine::assets::{parse_chunk_elements, parse_typed_container};
use crate::engine::format::{parse_f32_safe, read_length_prefixed_string};
pub fn export_projectile_to_json(data: &[u8], _stem: &str) -> Result<String> {
    if data.len() < 5 {
        bail!("Data too short for TREProjectile container");
    }

    let (type_id, elements) =
        parse_typed_container(data).context("Failed to parse Projectile typed container")?;

    let mut projectile_name = String::from("Unnamed_Projectile");
    let mut resource_tag = None;
    let mut entity_handle = None;
    let mut is_enabled = None;
    let mut firing_mode = None;
    let mut socket_config = None;
    let mut model_binding = None;
    let mut physics_binding = None;
    let mut hold_offset = None;
    let mut raw_flags_hex = None;
    let mut physics = ProjectilePhysicsJson::default();
    let mut has_physics_data = false;
    let mut hazard = HazardZoneConfigJson::default();
    let mut has_hazard_data = false;
    let mut impact_vfx = None;
    let mut secondary_vfx = None;
    let mut destroy_on_impact = None;
    let mut trigger_events = Vec::new();
    let mut trigger_actions = Vec::new();
    let mut sub_spell_link = None;
    let mut unmapped_raw_blocks = Vec::new();

    for (id, chunk) in &elements {
        match *id {
            20 => {
                if let Some(s) = read_length_prefixed_string(chunk) {
                    resource_tag = Some(s);
                }
            }
            21 => {
                if let Some(s) = read_length_prefixed_string(chunk) {
                    projectile_name = s;
                }
            }
            22 if chunk.len() >= 4 => {
                let mask = u32::from_le_bytes(chunk[0..4].try_into().unwrap_or_default());
                entity_handle = parse_entity_handle(mask);
                raw_flags_hex = Some(format!("0x{:08X}", mask));
            }
            23 if !chunk.is_empty() => {
                is_enabled = Some(chunk[0] != 0);
            }
            28 if !chunk.is_empty() => {
                firing_mode = Some(chunk[0]);
            }
            29 => {
                socket_config = Some(parse_socket_data(chunk));
            }
            30 | 31 => {
                if let Ok((_, sub_elems)) = parse_chunk_elements(chunk) {
                    let mut obj_path = String::new();
                    let mut model_name = String::new();
                    for (sid, sdata) in sub_elems {
                        if sid == 20
                            && let Some(s) = read_length_prefixed_string(&sdata)
                        {
                            obj_path = s;
                        } else if sid == 21
                            && let Some(s) = read_length_prefixed_string(&sdata)
                        {
                            model_name = s;
                        }
                    }
                    if !obj_path.is_empty() {
                        model_binding = Some(CharacterModelBinding {
                            object_path: obj_path,
                            model_name,
                        });
                    }
                }
            }
            32 if chunk.len() >= 4 => {
                physics.collision_type = Some(u32::from_le_bytes(
                    chunk[0..4].try_into().unwrap_or_default(),
                ));
                has_physics_data = true;
            }
            33 if chunk.len() >= 4 => {
                hazard.impact_force = parse_f32_safe(chunk);
                has_hazard_data = true;
            }
            36 if chunk.len() >= 4 => {
                physics.damage_scale = parse_f32_safe(chunk);
                has_physics_data = true;
            }
            37 if chunk.len() >= 4 => {
                physics.penetration_count = Some(u32::from_le_bytes(
                    chunk[0..4].try_into().unwrap_or_default(),
                ));
                has_physics_data = true;
            }
            38 if chunk.len() >= 4 => {
                physics.flight_speed = parse_f32_safe(chunk);
                has_physics_data = true;
            }
            39 if !chunk.is_empty() => {
                physics.despawn_mode = Some(chunk[0] as u32);
                has_physics_data = true;
            }
            41 | 52 => {
                let mut acts = parse_projectile_trigger_actions(chunk);
                trigger_actions.append(&mut acts);
            }
            42 => {
                let mut obj_path = String::new();
                let mut model_name = String::new();
                if let Ok((_, sub_elems)) = parse_chunk_elements(chunk) {
                    for (sid, sdata) in sub_elems {
                        let nested: Vec<(u32, Vec<u8>)> = if sid == 30 {
                            parse_chunk_elements(&sdata)
                                .map(|(_, n)| n)
                                .unwrap_or_default()
                        } else {
                            vec![(sid, sdata)]
                        };
                        for (cid, cdata) in nested {
                            if cid == 20
                                && let Some(s) = read_length_prefixed_string(&cdata)
                            {
                                obj_path = s;
                            } else if cid == 21
                                && let Some(s) = read_length_prefixed_string(&cdata)
                            {
                                model_name = s;
                            }
                        }
                    }
                }
                if !obj_path.is_empty() {
                    physics_binding = Some(CharacterModelBinding {
                        object_path: obj_path,
                        model_name,
                    });
                } else if chunk.len() >= 4 {
                    physics.flight_duration_sec = parse_f32_safe(chunk);
                    has_physics_data = true;
                }
            }
            43 => {
                if chunk.len() == 1 {
                    hazard.is_active = Some(chunk[0] != 0);
                    has_hazard_data = true;
                } else if chunk.len() >= 4 {
                    physics.hitbox_radius = parse_f32_safe(chunk);
                    has_physics_data = true;
                }
            }
            44 => {
                if let Some(s) = extract_string_from_raw_block(chunk) {
                    impact_vfx = Some(s);
                }
            }
            45 => {
                if let Some(s) = extract_string_from_raw_block(chunk) {
                    secondary_vfx = Some(s);
                }
            }
            46 if chunk.len() >= 4 => {
                physics.gravity_scale = parse_f32_safe(chunk);
                has_physics_data = true;
            }
            47 => {
                if chunk.len() >= 4 {
                    physics.max_range = parse_f32_from_variable_chunk(chunk);
                    has_physics_data = true;
                }
            }
            48 if !chunk.is_empty() => {
                physics.pierces_targets = Some(chunk[0] != 0);
                has_physics_data = true;
            }
            49 if !chunk.is_empty() => {
                physics.homing_enabled = Some(chunk[0] != 0);
                has_physics_data = true;
            }
            50 => {
                trigger_events = parse_projectile_trigger_events(chunk);
            }
            53 => {
                sub_spell_link = parse_sub_spell_link(chunk);
            }
            54 if chunk.len() >= 4 => {
                physics.aoe_explosion_radius = parse_f32_safe(chunk);
                has_physics_data = true;
            }
            56 if !chunk.is_empty() => {
                destroy_on_impact = Some(chunk[0] != 0);
            }
            201 if chunk.len() >= 4 => {
                hazard.sound_cue_id = Some(u32::from_le_bytes(
                    chunk[0..4].try_into().unwrap_or_default(),
                ));
                has_hazard_data = true;
            }
            202 if !chunk.is_empty() => {
                hazard.trigger_on_contact = Some(chunk[0] != 0);
                has_hazard_data = true;
            }
            203 if !chunk.is_empty() => {
                hazard.spawn_particles = Some(chunk[0] != 0);
                has_hazard_data = true;
            }
            250 if chunk.len() >= 4 => {
                hazard.damage_per_sec = parse_f32_safe(chunk);
                has_hazard_data = true;
            }
            251 if chunk.len() >= 4 => {
                hazard.tick_interval_sec = parse_f32_safe(chunk);
                has_hazard_data = true;
            }
            253 if chunk.len() >= 4 => {
                hazard.inner_radius = parse_f32_safe(chunk);
                has_hazard_data = true;
            }
            254 => {
                hazard.outer_radius = parse_f32_from_variable_chunk(chunk);
                has_hazard_data = true;
            }
            300 => {
                hold_offset = parse_hold_offset(chunk);
            }
            19 | 1 | 70 | 71 | 200 | 301 => {}
            _ => {
                unmapped_raw_blocks.push(RawProjectileBlock {
                    id: *id,
                    hex: hex::encode_upper(chunk),
                    decoded: Some(
                        crate::engine::assets::raw_decode::decode_raw_bytes_with_preference(
                            chunk,
                            crate::engine::assets::codec::scalar_preference_for_property(*id)
                                .unwrap_or("ambiguous"),
                        ),
                    ),
                });
            }
        }
    }

    let engine_class = match type_id {
        0x00463063 => "TRELure".to_string(),
        0x00463065 => "TRESpell".to_string(),
        0x00463028 => "TREDamageDealer".to_string(),
        _ => "TREProjectile".to_string(),
    };

    let metadata = ProjectileMetadataJson {
        type_id_hex: format!("{:08X}", type_id),
        type_id: Some(type_id),
        engine_class,
        raw_flags_hex: raw_flags_hex.clone(),
        raw_flags: raw_flags_hex
            .as_deref()
            .and_then(crate::engine::assets::raw_decode::decode_hex_flags),
        unmapped_raw_blocks,
        terminator_hex: data
            .windows(5)
            .any(|w| w == [0xFF, 0xFF, 0xFF, 0xFF, 0x00])
            .then(|| "FFFFFFFF00".to_string()),
    };

    let proj_json = ProjectileJson {
        _engine_metadata: metadata,
        projectile_name,
        resource_tag,
        entity_handle,
        is_enabled,
        firing_mode,
        socket_config,
        model_binding,
        physics_binding,
        hold_offset,
        physics: if has_physics_data {
            Some(physics)
        } else {
            None
        },
        hazard_config: if has_hazard_data { Some(hazard) } else { None },
        impact_vfx,
        secondary_vfx,
        destroy_on_impact,
        trigger_events,
        trigger_actions,
        sub_spell_link,
    };

    serde_json::to_string_pretty(&proj_json).map_err(|e| anyhow::anyhow!(e))
}
