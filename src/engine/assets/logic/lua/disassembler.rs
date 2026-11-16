use super::helpers::read_lua_string;
use super::helpers::*;
use super::types::*;
use anyhow::{Result, bail};
use byteorder::{LittleEndian, ReadBytesExt};
use std::io::Cursor;

pub fn disassemble_lua_bytecode(bytecode: &[u8]) -> Result<String> {
    validate_lua_50_header(bytecode)?;
    let mut cur = Cursor::new(&bytecode[22..]);
    let mut out = String::new();
    out.push_str("; ========================================================\n");
    out.push_str("; Disassembled Lua 5.0.2 Bytecode (Overlord Engine)\n");
    disassemble_function_prototype(&mut cur, &mut out, 0)?;
    out.push_str("; ========================================================\n");
    Ok(out)
}

pub(super) fn disassemble_function_prototype(
    cur: &mut Cursor<&[u8]>,
    out: &mut String,
    level: usize,
) -> Result<()> {
    let indent = "  ".repeat(level);
    let source = read_lua_string(cur)?.unwrap_or_else(|| "N/A".into());
    let line_defined = cur.read_u32::<LittleEndian>()?;
    let nups = cur.read_u8()?;
    let num_params = cur.read_u8()?;
    let is_vararg = cur.read_u8()?;
    let max_stack = cur.read_u8()?;

    out.push_str(&format!(
        "\n{indent}; Source: {}\n{indent}; Line: {} | Nups: {} | Params: {} | Vararg: {} | MaxStack: {}\n",
        source, line_defined, nups, num_params, is_vararg, max_stack
    ));

    let remaining = cur.get_ref().len().saturating_sub(cur.position() as usize);
    let num_lines = cur.read_u32::<LittleEndian>()? as usize;
    if num_lines > remaining / 4 {
        bail!("Corrupted lines count: {}", num_lines);
    }
    let mut lines = Vec::with_capacity(num_lines.min(1024));
    for _ in 0..num_lines {
        lines.push(cur.read_u32::<LittleEndian>()?);
    }

    let num_locvars = cur.read_u32::<LittleEndian>()? as usize;
    if num_locvars > 65_536 {
        bail!("Corrupted locvars count: {}", num_locvars);
    }
    out.push_str(&format!("{indent}.locals ({})\n", num_locvars));
    for i in 0..num_locvars {
        let vname = read_lua_string(cur)?.unwrap_or_default();
        let spc = cur.read_u32::<LittleEndian>()?;
        let epc = cur.read_u32::<LittleEndian>()?;
        out.push_str(&format!(
            "{indent}  [{}] \"{}\" (pc {}..{})\n",
            i, vname, spc, epc
        ));
    }

    let num_upvalues = cur.read_u32::<LittleEndian>()? as usize;
    if num_upvalues > 256 {
        bail!("Corrupted upvalues count: {}", num_upvalues);
    }
    for _ in 0..num_upvalues {
        let _ = read_lua_string(cur)?;
    }

    let num_constants = cur.read_u32::<LittleEndian>()? as usize;
    if num_constants > 65_536 {
        bail!("Corrupted constants count: {}", num_constants);
    }
    let mut constants = Vec::with_capacity(num_constants.min(1024));
    out.push_str(&format!("{indent}.constants ({})\n", num_constants));
    for i in 0..num_constants {
        let k_type = cur.read_u8()?;
        let c = match k_type {
            0 => LuaConstant::Nil,
            1 => LuaConstant::Bool(cur.read_u8()? != 0),
            3 => LuaConstant::Number(cur.read_f64::<LittleEndian>()?),
            4 => LuaConstant::String(read_lua_string(cur)?.unwrap_or_default()),
            _ => bail!("Unknown constant type tag: {}", k_type),
        };

        match &c {
            LuaConstant::Nil => out.push_str(&format!("{indent}  [{}] nil\n", i)),
            LuaConstant::Bool(b) => out.push_str(&format!("{indent}  [{}] {}\n", i, b)),
            LuaConstant::Number(n) => out.push_str(&format!("{indent}  [{}] {}\n", i, n)),
            LuaConstant::String(s) => out.push_str(&format!("{indent}  [{}] \"{}\"\n", i, s)),
        }
        constants.push(c);
    }

    let num_nested = cur.read_u32::<LittleEndian>()? as usize;
    if num_nested > 1024 {
        bail!("Corrupted nested prototypes count: {}", num_nested);
    }

    let rem_code = cur.get_ref().len().saturating_sub(cur.position() as usize);
    let num_code = cur.read_u32::<LittleEndian>()? as usize;
    if num_code > rem_code / 4 {
        bail!("Corrupted code count: {}", num_code);
    }
    out.push_str(&format!("{indent}.code ({} instructions)\n", num_code));

    for pc in 0..num_code {
        let inst = cur.read_u32::<LittleEndian>()?;
        let opcode = (inst & 0x3F) as usize;
        let c = ((inst >> 6) & 0x1FF) as usize;
        let b = ((inst >> 15) & 0x1FF) as usize;
        let a = ((inst >> 24) & 0xFF) as usize;
        let bx = ((inst >> 6) & 0x3FFFF) as usize;
        let sbx = (bx as i32) - 131071;

        let op_name = OP_NAMES.get(opcode).copied().unwrap_or("OP_UNKNOWN");
        let line = lines.get(pc).copied().unwrap_or(0);

        let mut comment = String::new();
        if matches!(op_name, "LOADK" | "GETGLOBAL" | "SETGLOBAL") && bx < constants.len() {
            if let Some(k) = constants.get(bx) {
                match k {
                    LuaConstant::String(s) => comment = format!("; \"{}\"", s),
                    LuaConstant::Number(n) => comment = format!("; {}", n),
                    LuaConstant::Bool(v) => comment = format!("; {}", v),
                    LuaConstant::Nil => comment = "; nil".into(),
                }
            }
        } else if matches!(op_name, "JMP" | "FORLOOP" | "TFORLOOP") {
            comment = format!("; to pc={}", (pc as i32 + sbx + 2));
        }

        out.push_str(&format!(
            "{indent}  [{:3}] {:3}: {:<10} A={:<3} B={:<3} C={:<3} Bx={:<5} {}\n",
            line, pc, op_name, a, b, c, bx, comment
        ));
    }

    for i in 0..num_nested {
        out.push_str(&format!(
            "{indent}; --- Nested Closure Prototype [{}] ---\n",
            i
        ));
        disassemble_function_prototype(cur, out, level + 1)?;
    }
    Ok(())
}

pub fn inspect_lua_bytecode(bytecode: &[u8]) -> Result<LuaInfo> {
    validate_lua_50_header(bytecode)?;
    let mut cur = Cursor::new(&bytecode[22..]);
    let script_name = read_lua_string(&mut cur).unwrap_or(None);

    let mut string_constants = Vec::new();
    let mut i = 22;
    while i + 8 <= bytecode.len() {
        let len = u32::from_le_bytes(bytecode[i..i + 4].try_into().unwrap_or_default()) as usize;
        if (3..=120).contains(&len)
            && i + 4 + len <= bytecode.len()
            && let slice = &bytecode[i + 4..i + 4 + len]
            && slice.iter().all(|&b| (0x20..=0x7E).contains(&b) || b == 0)
            && let Ok(s) = std::str::from_utf8(slice)
        {
            let clean = s.trim_matches(char::from(0)).trim();
            if clean.len() >= 3 && !string_constants.contains(&clean.to_string()) {
                string_constants.push(clean.to_string());
            }
        }
        i += 1;
    }

    Ok(LuaInfo {
        is_valid_50: true,
        script_name,
        bytecode_len: bytecode.len(),
        string_constants,
    })
}
