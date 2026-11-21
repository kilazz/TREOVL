//! Chunk arms for the embedded Lua, FaceFX and life-force data.

use super::{CharacterExport, ExportContext};
use crate::engine::assets::character::actor::*;
use crate::engine::assets::character::breakable::extract_collapse_target_from_script;
use crate::engine::assets::parse_chunk_elements;
use crate::engine::format::read_length_prefixed_string;

pub(super) fn apply(out: &mut CharacterExport, _ctx: &ExportContext, id: u32, chunk: &[u8]) {
    match id {
        106 => {
            if let Some(s) = read_length_prefixed_string(chunk) {
                out.drop_sound = Some(s);
            } else if let Ok((_, sub)) = parse_chunk_elements(chunk) {
                for (_, sdata) in sub {
                    if let Some(s) = read_length_prefixed_string(&sdata)
                        && s.starts_with("Drop ")
                    {
                        out.drop_sound = Some(s);
                        break;
                    }
                }
            }
        }

        115 | 200 => {
            if let Some((lua_source, bytecode)) = extract_embedded_lua_and_bytecode(chunk) {
                out.collapse_target_model = extract_collapse_target_from_script(&lua_source);
                out.embedded_lua_script = Some(lua_source);
                out.embedded_lua_bytecode = bytecode;
            }

            if id == 200 {
                for window in chunk.windows(4) {
                    let val = f32::from_le_bytes(window.try_into().unwrap_or_default());
                    if val > 0.0
                        && val <= 50_000.0
                        && val.is_finite()
                        && (val == 5.0 || val == 10.0 || val == 1.0)
                    {
                        out.brk_health = val;
                        break;
                    }
                }
            }
        }

        139 => {
            if let Some(s) = read_length_prefixed_string(chunk) {
                out.facefx_actor = Some(s);
            }
        }

        166 => {
            // A character chunk may carry several FACE archives (57 blobs in
            // 19 O2 .prp files). Preserve all of them, not just the first.
            let blobs = extract_all_embedded_facefx(chunk);
            if !blobs.is_empty() {
                out.embedded_facefx_bytes = blobs;
            }
        }
        _ => {}
    }
}
