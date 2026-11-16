//! Chunk arms for the name, tags, entity handle, flags and identity fields.

use super::{CharacterExport, ExportContext};
use crate::engine::assets::character::actor::*;
use crate::engine::assets::handle::parse_entity_handle;
use crate::engine::format::read_length_prefixed_string;

pub(super) fn apply(out: &mut CharacterExport, ctx: &ExportContext, id: u32, chunk: &[u8]) {
    match id {
        20 => {
            if let Some(s) = read_length_prefixed_string(chunk) {
                out.resource_tag = Some(s);
            }
        }

        21 => {
            if out.character_name == "Unnamed_Character"
                && let Some(s) = read_length_prefixed_string(chunk)
            {
                out.character_name = s;
            }
        }

        25 => {
            if let Some(s) = read_length_prefixed_string(chunk) {
                out.character_name = s;
            }
        }

        22 if chunk.len() >= 4 => {
            let mask = u32::from_le_bytes(chunk[0..4].try_into().unwrap_or_default());
            out.entity_handle = parse_entity_handle(mask);
            out.flags = CharacterFlagsJson {
                casts_dynamic_shadows: (mask & 0x2000_0000) != 0,
                can_be_targeted: (mask & 0x0100_0000) != 0,
                ragdoll_on_death: (mask & 0x0040_0000) != 0,
                is_civilian: if ctx.is_breakable {
                    None
                } else {
                    Some((mask & 0x0000_0002) != 0)
                },
            };
            out.raw_flags_hex_val = Some(format!("0x{:08X}", mask));
        }

        23 if !chunk.is_empty() => {
            out.attributes.is_enabled = Some(chunk[0] != 0);
        }

        26 if chunk.len() >= 4 => {
            out.attributes.archetype_id = Some(u32::from_le_bytes(
                chunk[0..4].try_into().unwrap_or_default(),
            ));
        }

        28 if !chunk.is_empty() => {
            out.state_and_rewards.stance_id = Some(chunk[0]);
        }

        95 if !chunk.is_empty() => {
            out.attributes.behavior_state_flags = Some(hex::encode_upper(chunk));
        }

        100 if chunk.len() >= 4 => {
            out.attributes.threat_level = Some(u32::from_le_bytes(
                chunk[0..4].try_into().unwrap_or_default(),
            ));
        }

        101 if !chunk.is_empty() => {
            out.attributes.is_elite_or_boss = Some(chunk[0] != 0);
        }

        74 if chunk.len() >= 4 => {
            out.attributes.faction_id = Some(u32::from_le_bytes(
                chunk[0..4].try_into().unwrap_or_default(),
            ));
        }

        77 if !chunk.is_empty() => {
            out.attributes.is_active_on_spawn = Some(chunk[0] != 0);
        }

        162 if !chunk.is_empty() => {
            out.is_baby = Some(chunk[0] != 0);
        }
        _ => {}
    }
}
