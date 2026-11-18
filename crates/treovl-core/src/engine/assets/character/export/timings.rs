//! Chunk arms for the attack, recovery and physics timings.

use super::{CharacterExport, ExportContext};
use crate::engine::assets::character::actor::*;

pub(super) fn apply(out: &mut CharacterExport, _ctx: &ExportContext, id: u32, chunk: &[u8]) {
    match id {
        110 if chunk.len() >= 4 => {
            out.timings.physics_damping = parse_f32_safe(chunk);
        }

        142 if chunk.len() >= 4 => {
            out.timings.stumble_cooldown_sec = parse_f32_safe(chunk);
        }

        143 if chunk.len() >= 4 => {
            out.timings.secondary_cooldown_sec = parse_f32_safe(chunk);
        }

        144 if chunk.len() >= 4 => {
            out.timings.hit_recovery_cooldown_sec = parse_f32_safe(chunk);
        }

        119 if chunk.len() >= 4 => {
            out.timings.stumble_recovery_time_sec = parse_f32_safe(chunk);
        }

        127 if chunk.len() >= 4 => {
            out.timings.attack_windup_time_sec = parse_f32_safe(chunk);
        }

        131 if chunk.len() >= 4 => {
            out.timings.attack_cooldown_time_sec = parse_f32_safe(chunk);
        }

        132 if chunk.len() >= 4 => {
            out.timings.block_window_time_sec = parse_f32_safe(chunk);
        }

        133 if chunk.len() >= 4 => {
            out.timings.invulnerability_time_sec = parse_f32_safe(chunk);
        }
        _ => {}
    }
}
