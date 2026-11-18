//! Chunk arms for the movement, perception, combat and physics attributes.

use byteorder::{LittleEndian, ReadBytesExt};
use std::io::Cursor;

use super::{CharacterExport, ExportContext};
use crate::engine::assets::character::actor::*;
use crate::engine::assets::parse_chunk_elements;

pub(super) fn apply(out: &mut CharacterExport, ctx: &ExportContext, id: u32, chunk: &[u8]) {
    match id {
        46 if chunk.len() >= 4 => {
            let val = u32::from_le_bytes(chunk[0..4].try_into().unwrap_or_default());
            if ctx.is_breakable {
                out.brk_material_id = val;
            } else {
                out.attributes.physics_material_id = Some(val);
            }
        }

        75 if chunk.len() >= 4 => {
            out.attributes.interaction_distance = parse_f32_safe(chunk);
        }

        78 if chunk.len() >= 4 => {
            out.attributes.interaction_height = parse_f32_safe(chunk);
        }

        79 if chunk.len() >= 4 => {
            if let Some(rad) = parse_f32_safe(chunk) {
                out.attributes.vision_cone_degrees = Some(rad.to_degrees());
            }
        }

        81 if chunk.len() >= 4 => {
            out.attributes.step_height = parse_f32_safe(chunk);
        }

        82 if chunk.len() >= 4 => {
            out.attributes.stopping_distance = parse_f32_safe(chunk);
        }

        84 if !chunk.is_empty() => {
            out.attributes.max_attackers_count = Some(chunk[0] as u32);
        }

        85 if chunk.len() >= 4 => {
            out.attributes.aggro_decay_rate = parse_f32_safe(chunk);
        }

        87 if !chunk.is_empty() => {
            out.attributes.can_be_mounted = Some(chunk[0] != 0);
        }

        89 if chunk.len() >= 4 => {
            out.attributes.max_chase_distance = parse_f32_safe(chunk);
        }

        91 if chunk.len() >= 4 => {
            out.attributes.jump_force = parse_f32_safe(chunk);
        }

        114 => {
            out.attributes.alert_distance = parse_alert_distance(chunk);
        }

        125 if chunk.len() >= 4 => {
            out.attributes.melee_attack_range = parse_f32_safe(chunk);
        }

        126 if !chunk.is_empty() => {
            out.attributes.can_swim = Some(chunk[0] != 0);
        }

        134 if !chunk.is_empty() => {
            out.attributes.can_be_interrupted = Some(chunk[0] != 0);
        }

        135 if chunk.len() >= 4 => {
            out.attributes.ranged_attack_range = parse_f32_safe(chunk);
        }

        136 if chunk.len() >= 4 => {
            out.attributes.ranged_cooldown_sec = parse_f32_safe(chunk);
        }

        137 if chunk.len() >= 4 => {
            out.attributes.explosion_damage = parse_f32_safe(chunk);
        }

        138 if chunk.len() >= 4 => {
            out.attributes.wander_radius = parse_f32_safe(chunk);
        }

        140 if chunk.len() >= 4 => {
            out.attributes.aggro_range = parse_f32_safe(chunk);
        }

        154 if chunk.len() >= 12 => {
            let mut cur = Cursor::new(chunk);
            if let (Ok(x), Ok(y), Ok(z)) = (
                cur.read_f32::<LittleEndian>(),
                cur.read_f32::<LittleEndian>(),
                cur.read_f32::<LittleEndian>(),
            ) && x.is_finite()
                && y.is_finite()
                && z.is_finite()
            {
                out.attributes.forward_aim_vector = Some([x, y, z]);
            }
        }

        164 if !chunk.is_empty() => {
            out.attributes.enable_foot_ik = Some(chunk[0] != 0);
        }

        305 if chunk.len() >= 4 => {
            if let Some(r) = parse_f32_safe(chunk) {
                let mut radii = out.attributes.aura_radii.unwrap_or([0.0; 4]);
                radii[0] = r;
                out.attributes.aura_radii = Some(radii);
            }
        }

        306 if chunk.len() >= 4 => {
            if let Some(r) = parse_f32_safe(chunk) {
                let mut radii = out.attributes.aura_radii.unwrap_or([0.0; 4]);
                radii[1] = r;
                out.attributes.aura_radii = Some(radii);
            }
        }

        307 if chunk.len() >= 4 => {
            if let Some(r) = parse_f32_safe(chunk) {
                let mut radii = out.attributes.aura_radii.unwrap_or([0.0; 4]);
                radii[2] = r;
                out.attributes.aura_radii = Some(radii);
            }
        }

        308 if chunk.len() >= 4 => {
            if let Some(r) = parse_f32_safe(chunk) {
                let mut radii = out.attributes.aura_radii.unwrap_or([0.0; 4]);
                radii[3] = r;
                out.attributes.aura_radii = Some(radii);
            }
        }

        61 if chunk.len() >= 4 => {
            out.attributes.move_speed_scale = parse_f32_safe(chunk);
        }

        62 if chunk.len() >= 4 => {
            out.attributes.turn_speed_scale = parse_f32_safe(chunk);
        }

        64 if chunk.len() >= 4 => {
            out.attributes.perception_radius = parse_f32_safe(chunk);
        }

        65 if chunk.len() >= 4 => {
            out.attributes.collision_radius = parse_f32_safe(chunk);
        }

        66 if chunk.len() >= 4 => {
            out.attributes.engagement_distance = parse_f32_safe(chunk);
        }

        80 if chunk.len() >= 4 => {
            out.attributes.mass = parse_f32_safe(chunk);
        }

        83 if chunk.len() >= 4 => {
            out.attributes.base_health = parse_f32_safe(chunk);
        }

        116 => {
            if let Ok((_, sub)) = parse_chunk_elements(chunk) {
                for (sid, sdata) in sub {
                    if sid == 21 && sdata.len() >= 4 {
                        out.attributes.target_awareness_range = parse_f32_safe(&sdata);
                    }
                }
            }
        }

        121 if chunk.len() >= 4 => {
            out.attributes.hit_reaction_force = parse_f32_safe(chunk);
        }

        155 if chunk.len() >= 4 => {
            out.attributes.damage_multiplier = parse_f32_safe(chunk);
        }
        _ => {}
    }
}
