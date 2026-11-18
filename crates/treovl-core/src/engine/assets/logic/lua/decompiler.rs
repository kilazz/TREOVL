use super::helpers::read_lua_string;
use super::helpers::*;
use super::types::*;
use anyhow::{Result, bail};
use byteorder::{LittleEndian, ReadBytesExt};
use std::collections::HashMap;
use std::io::{Cursor, Write};
use std::process::Command;
use tempfile::Builder;

pub fn decompile_lua_bytecode(bytecode: &[u8]) -> Result<String> {
    validate_lua_50_header(bytecode)?;

    if let Some(luadec) = find_luadec_executable()
        && let Ok(mut temp_file) = Builder::new()
            .prefix("ovl_lua_decomp_")
            .suffix(".luac")
            .tempfile()
        && temp_file.write_all(bytecode).is_ok()
    {
        let output = Command::new(&luadec).arg(temp_file.path()).output();
        if let Ok(out) = output
            && out.status.success()
        {
            let code = String::from_utf8_lossy(&out.stdout).to_string();
            if !code.trim().is_empty() {
                return Ok(code);
            }
        }
    }

    let mut cur = Cursor::new(&bytecode[22..]);
    let mut out = String::new();
    out.push_str("-- [WARNING: Built-in AST-less pseudocode generator]\n");
    out.push_str(
        "-- [Branch instructions (JMP/IF) are marked with comments and will NOT recompile directly]\n",
    );
    out.push_str(
        "-- [To enable full reversible decompilation, place 'luadec50.exe' into the 'bin/' folder]\n\n",
    );
    decompile_scope(&mut cur, &mut out, 0)?;
    Ok(out)
}

pub(super) fn decompile_scope(
    cur: &mut Cursor<&[u8]>,
    out: &mut String,
    level: usize,
) -> Result<()> {
    let indent = "    ".repeat(level);
    let source = read_lua_string(cur)?.unwrap_or_default();
    let _line = cur.read_u32::<LittleEndian>()?;
    let _nups = cur.read_u8()?;
    let num_params = cur.read_u8()?;
    let _is_vararg = cur.read_u8()?;
    let _max_stack = cur.read_u8()?;

    let remaining_before_lines = cur.get_ref().len().saturating_sub(cur.position() as usize);

    let num_lines = cur.read_u32::<LittleEndian>()? as usize;
    if num_lines > remaining_before_lines / 4 {
        bail!("Corrupted line info table count: {}", num_lines);
    }
    for _ in 0..num_lines {
        let _ = cur.read_u32::<LittleEndian>()?;
    }

    let num_locvars = cur.read_u32::<LittleEndian>()? as usize;
    if num_locvars > 65_536 {
        bail!("Corrupted local variables count: {}", num_locvars);
    }
    let mut locvars = Vec::with_capacity(num_locvars.min(1024));
    for _ in 0..num_locvars {
        let varname = read_lua_string(cur)?.unwrap_or_default();
        let startpc = cur.read_u32::<LittleEndian>()?;
        let endpc = cur.read_u32::<LittleEndian>()?;
        locvars.push((varname, startpc, endpc));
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
    for _ in 0..num_constants {
        let k_type = cur.read_u8()?;
        let c = match k_type {
            0 => LuaConstant::Nil,
            1 => LuaConstant::Bool(cur.read_u8()? != 0),
            3 => LuaConstant::Number(cur.read_f64::<LittleEndian>()?),
            4 => LuaConstant::String(read_lua_string(cur)?.unwrap_or_default()),
            _ => bail!("Unknown constant tag: {}", k_type),
        };
        constants.push(c);
    }

    let num_nested = cur.read_u32::<LittleEndian>()? as usize;
    if num_nested > 1024 {
        bail!("Corrupted nested prototypes count: {}", num_nested);
    }
    let mut nested_functions = Vec::new();
    for _ in 0..num_nested {
        let mut nested_out = String::new();
        decompile_scope(cur, &mut nested_out, level + 1)?;
        nested_functions.push(nested_out);
    }

    let remaining_before_code = cur.get_ref().len().saturating_sub(cur.position() as usize);
    let num_code = cur.read_u32::<LittleEndian>()? as usize;
    if num_code > remaining_before_code / 4 {
        bail!("Corrupted bytecode instructions count: {}", num_code);
    }
    let mut code_instructions = Vec::with_capacity(num_code);
    for _ in 0..num_code {
        code_instructions.push(cur.read_u32::<LittleEndian>()?);
    }

    let fn_name = if source.is_empty() || source == "anonymous" {
        if level == 0 {
            "main".to_string()
        } else {
            format!("func_level_{}", level)
        }
    } else {
        source.clone()
    };

    let params: Vec<String> = (0..num_params)
        .map(|i| {
            locvars
                .get(i as usize)
                .map(|(name, _, _)| name.clone())
                .unwrap_or_else(|| format!("arg_{}", i))
        })
        .collect();

    if level > 0 || num_params > 0 {
        out.push_str(&format!(
            "{indent}function {}({})\n",
            fn_name,
            params.join(", ")
        ));
    }

    let mut registers: HashMap<usize, String> = HashMap::new();
    for (i, p) in params.iter().enumerate() {
        registers.insert(i, p.clone());
    }

    for (pc, &inst) in code_instructions.iter().enumerate() {
        let opcode = (inst & 0x3F) as usize;
        let c = ((inst >> 6) & 0x1FF) as usize;
        let b = ((inst >> 15) & 0x1FF) as usize;
        let a = ((inst >> 24) & 0xFF) as usize;
        let bx = ((inst >> 6) & 0x3FFFF) as usize;
        let sbx = (bx as i32) - 131071;

        let op_name = OP_NAMES.get(opcode).copied().unwrap_or("UNKNOWN");

        match op_name {
            "MOVE" => {
                let val = registers
                    .get(&b)
                    .cloned()
                    .unwrap_or_else(|| format!("r{}", b));
                registers.insert(a, val);
            }
            "LOADK" => {
                let val_str = match constants.get(bx) {
                    Some(LuaConstant::String(s)) => format!("\"{}\"", s),
                    Some(LuaConstant::Number(n)) => format!("{}", n),
                    Some(LuaConstant::Bool(b)) => format!("{}", b),
                    Some(LuaConstant::Nil) => "nil".into(),
                    None => format!("K[{}]", bx),
                };
                registers.insert(a, val_str);
            }
            "LOADBOOL" => {
                registers.insert(a, (b != 0).to_string());
            }
            "LOADNIL" => {
                for r in a..=b {
                    registers.insert(r, "nil".into());
                }
            }
            "GETGLOBAL" => {
                let gname = match constants.get(bx) {
                    Some(LuaConstant::String(s)) => s.clone(),
                    _ => format!("G_{}", bx),
                };
                registers.insert(a, gname);
            }
            "SETGLOBAL" => {
                let gname = match constants.get(bx) {
                    Some(LuaConstant::String(s)) => s.clone(),
                    _ => format!("G_{}", bx),
                };
                let val = registers.get(&a).cloned().unwrap_or_else(|| "nil".into());
                out.push_str(&format!("{indent}{} = {}\n", gname, val));
            }
            "GETTABLE" => {
                let table = registers
                    .get(&b)
                    .cloned()
                    .unwrap_or_else(|| format!("r{}", b));
                let key = registers
                    .get(&c)
                    .cloned()
                    .unwrap_or_else(|| format!("r{}", c));
                registers.insert(a, format!("{}[{}]", table, key));
            }
            "SETTABLE" => {
                let table = registers
                    .get(&a)
                    .cloned()
                    .unwrap_or_else(|| format!("r{}", a));
                let key = registers
                    .get(&b)
                    .cloned()
                    .unwrap_or_else(|| format!("r{}", b));
                let val = registers
                    .get(&c)
                    .cloned()
                    .unwrap_or_else(|| format!("r{}", c));
                out.push_str(&format!("{indent}{}[{}] = {}\n", table, key, val));
            }
            "CALL" => {
                let func = registers
                    .get(&a)
                    .cloned()
                    .unwrap_or_else(|| format!("func_{}", a));
                let num_args = b.saturating_sub(1);
                let mut call_args = Vec::new();
                for arg_i in 1..=num_args {
                    let reg_idx = a + arg_i;
                    let arg_val = registers
                        .get(&reg_idx)
                        .cloned()
                        .unwrap_or_else(|| format!("r{}", reg_idx));
                    call_args.push(arg_val);
                }

                let num_results = c.saturating_sub(1);
                let call_str = format!("{}({})", func, call_args.join(", "));

                if let Some((vname, _, _)) = locvars.iter().find(|(_, start, _)| {
                    let s = *start as usize;
                    pc + 1 == s || pc == s
                }) {
                    out.push_str(&format!("{indent}local {} = {}\n", vname, call_str));
                    registers.insert(a, vname.clone());
                } else if num_results == 1 || c == 2 {
                    registers.insert(a, call_str);
                } else {
                    out.push_str(&format!("{indent}{}\n", call_str));
                }
            }
            "RETURN" => {
                let count = b.saturating_sub(1);
                if count > 0 && level > 0 {
                    let ret_val = registers.get(&a).cloned().unwrap_or_else(|| "nil".into());
                    out.push_str(&format!("{indent}return {}\n", ret_val));
                }
            }
            "JMP" => {
                let target = (pc as i32) + sbx + 2;
                out.push_str(&format!(
                    "{indent}-- [Branch] goto instruction {}\n",
                    target
                ));
            }
            _ => {}
        }
    }

    if level > 0 || num_params > 0 {
        out.push_str(&format!("{indent}end\n\n"));
    }

    for nested in nested_functions {
        out.push_str(&nested);
    }

    Ok(())
}
