//! Chunk arms for the equipment, model binding, armor tiers and hold offset.

use super::{CharacterExport, ExportContext};
use crate::engine::assets::character::actor::*;

pub(super) fn apply(out: &mut CharacterExport, ctx: &ExportContext, id: u32, chunk: &[u8]) {
    match id {
        29 | 63 => {
            if ctx.is_breakable {
                out.brk_can_be_carried = chunk.len() >= 4 && chunk[0] != 0;
            } else {
                if out.equipment.is_none() {
                    out.equipment = parse_equipment_definition(ctx.elements, &out.character_name);
                }
                if id == 63 {
                    let loadout = parse_full_equipment_loadout(chunk);
                    if !loadout.slots.is_empty() {
                        out.equipment_loadout = Some(loadout);
                    }
                }
            }
        }

        31 | 37 | 67 => {
            if out.model_binding.is_none()
                && let Some(mb) = parse_model_binding(chunk)
            {
                out.model_binding = Some(mb);
            }
        }

        300 => {
            if let Some(pos) = parse_hold_offset(chunk) {
                if ctx.is_breakable {
                    out.brk_center_offset = pos;
                } else {
                    out.hold_offset = Some(pos);
                }
            }
        }

        303 => {
            out.armor_tier_customizations = parse_armor_tier_customizations(chunk);
        }

        304 => {
            out.armor_tint_palette = parse_armor_tint_palette(chunk);
        }
        _ => {}
    }
}
