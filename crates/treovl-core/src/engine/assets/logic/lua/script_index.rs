//! Port of TowerHeart `script_index.cpp` `chunkNames`: classifies string
//! constants of a Lua chunk as globals (read/written via GetGlobal/SetGlobal)
//! or plain strings.

use crate::engine::assets::logic::lua::model::{LuaFunction, decode_instruction};
use crate::engine::assets::logic::lua::types::LuaConstant;

#[derive(Debug, Clone, Default)]
pub struct ChunkNames {
    pub globals: Vec<String>,
    pub strings: Vec<String>,
}

pub fn chunk_names(function: &LuaFunction) -> ChunkNames {
    let mut is_global = vec![false; function.constants.len()];
    for &word in &function.code {
        let inst = decode_instruction(word);
        // opcodes: GetGlobal/SetGlobal. TREOVL OpCode names?
        // We compare by discriminant string via Debug to avoid exact enum names.
        let op = format!("{:?}", inst.op());
        if !op.contains("GetGlobal") && !op.contains("SetGlobal") {
            continue;
        }
        if (inst.bx as usize) < is_global.len() {
            is_global[inst.bx as usize] = true;
        }
    }
    let mut out = ChunkNames::default();
    for (i, c) in function.constants.iter().enumerate() {
        if let LuaConstant::String(s) = c {
            if s.is_empty() {
                continue;
            }
            if is_global[i] {
                if !out.globals.contains(s) {
                    out.globals.push(s.clone());
                }
            } else if !out.strings.contains(s) {
                out.strings.push(s.clone());
            }
        }
    }
    // globals win: drop strings that are also globals
    out.strings.retain(|s| !out.globals.contains(s));
    for child in &function.children {
        let child_names = chunk_names(child);
        for g in child_names.globals {
            if !out.globals.contains(&g) {
                out.globals.push(g);
            }
        }
        for s in child_names.strings {
            if !out.strings.contains(&s) && !out.globals.contains(&s) {
                out.strings.push(s);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::assets::logic::lua::model::LuaFunction;

    #[test]
    fn empty_chunk() {
        let f = LuaFunction::default();
        let n = chunk_names(&f);
        assert!(n.globals.is_empty());
        assert!(n.strings.is_empty());
    }
}
