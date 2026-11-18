//! Chunk arms for the stance, rewards, ragdoll, knockback and collision filter.

use super::{CharacterExport, ExportContext};
use crate::engine::assets::character::actor::*;

pub(super) fn apply(out: &mut CharacterExport, _ctx: &ExportContext, id: u32, chunk: &[u8]) {
    match id {
        122 if chunk.len() >= 4 => {
            let u = u32::from_le_bytes(chunk[0..4].try_into().unwrap_or_default());
            let f = f32::from_bits(u);
            if f.is_finite() && !f.is_subnormal() && (f == 360.0 || f == 180.0 || f == 90.0) {
                out.state_and_rewards.rotation_angle_limit_deg = Some(f);
            } else {
                out.state_and_rewards.experience_reward = Some(u);
            }
        }

        123 if chunk.len() >= 4 => {
            let u = u32::from_le_bytes(chunk[0..4].try_into().unwrap_or_default());
            let f = f32::from_bits(u);
            if f.is_finite() && !f.is_subnormal() && (f == -1.0 || f == 1.0) {
                out.state_and_rewards.rotation_direction = Some(f);
            } else {
                out.state_and_rewards.loot_drop_multiplier = Some(u);
            }
        }

        129 => {
            out.ragdoll_config = parse_ragdoll_config(chunk);
        }

        159 => {
            out.collision_filter = parse_collision_filter(chunk);
        }

        120 if !chunk.is_empty() => {
            out.state_and_rewards.is_stunned = Some(chunk[0] != 0);
        }

        130 if chunk.len() >= 26 => {
            let dist = parse_f32_safe(&chunk[18..22]);
            let height = parse_f32_safe(&chunk[22..26]);
            let is_clean = |v: Option<f32>| v.is_some_and(|f| (0.001..=500.0).contains(&f));
            if is_clean(dist) && is_clean(height) {
                out.knockback = Some(CharacterKnockbackJson {
                    knockback_distance: dist,
                    knockback_arc_height: height,
                });
            }
        }
        _ => {}
    }
}
