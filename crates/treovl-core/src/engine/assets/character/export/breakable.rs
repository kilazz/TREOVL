//! Chunk arms for the breakable prop fields.

use super::{CharacterExport, ExportContext};

pub(super) fn apply(out: &mut CharacterExport, ctx: &ExportContext, id: u32, chunk: &[u8]) {
    match id {
        70 if ctx.is_breakable && !chunk.is_empty() => {
            out.brk_debris_count = chunk[0] as usize;
        }

        201 if ctx.is_breakable && chunk.len() >= 10 => {
            out.brk_sound_cue = chunk[6] as u32;
        }

        202 if ctx.is_breakable && !chunk.is_empty() => {
            out.brk_trigger_collapse = chunk[0] != 0;
        }

        203 if ctx.is_breakable && !chunk.is_empty() => {
            out.brk_spawn_particles = chunk[0] != 0;
        }
        _ => {}
    }
}
