//! Chunk arms for the animation states, AI, sockets, transformations and morphing.

use super::{CharacterExport, ExportContext};
use crate::engine::assets::character::actor::*;

pub(super) fn apply(out: &mut CharacterExport, ctx: &ExportContext, id: u32, chunk: &[u8]) {
    match id {
        70 if ctx.type_id == 0x0046300D => {
            if out.animation_states.is_empty() {
                out.animation_states = parse_animation_graph(chunk);
            }
        }

        86 | 128 => {
            let mut sockets = parse_actor_attachments(chunk);
            out.socket_offsets.append(&mut sockets);
        }

        88 => {
            let parsed = parse_ai_actions_detailed(chunk);
            out.ai_actions = parsed.actions;
            out.ai_actions_discarded = parsed.discarded;
        }

        112 => {
            out.ai_behaviors = parse_ai_behaviors(chunk);
        }

        50 => {
            out.animation_states = parse_animation_graph(chunk);
        }

        117 => {
            let (lf, grapples, receptors) = parse_all_effect_receptors(chunk);
            out.lifeforce_color = lf;
            out.minion_grapple_bones = grapples;
            out.effect_receptors = receptors;
        }

        146 => {
            out.transformations = parse_transformation_container(chunk);
        }

        149 => {
            let (duration, scale) = parse_morph_parameters(chunk);
            out.morph_params.morph_duration_sec = duration;
            out.morph_params.blend_scale = scale;
        }
        _ => {}
    }
}
