use super::helpers::*;
use super::types::*;
use crate::engine::assets::{build_typed_container, parse_typed_container};
use anyhow::{Result, bail};

pub fn extract_lua_bytecode(chunk_data: &[u8]) -> Result<Vec<u8>> {
    if chunk_data.starts_with(LUA_MAGIC) {
        validate_lua_50_header(chunk_data)?;
        return Ok(chunk_data.to_vec());
    }

    if let Ok((_, elements)) = parse_typed_container(chunk_data)
        && let Some((_, bytecode)) = elements.iter().find(|(id, _)| *id == 23)
        && validate_lua_50_header(bytecode).is_ok()
    {
        return Ok(bytecode.clone());
    }

    if let Some(pos) = chunk_data.windows(4).position(|w| w == LUA_MAGIC) {
        if pos >= 4 {
            let declared_len =
                u32::from_le_bytes(chunk_data[pos - 4..pos].try_into().unwrap_or_default())
                    as usize;
            if declared_len > 12 && pos + declared_len <= chunk_data.len() {
                let bytecode = &chunk_data[pos..pos + declared_len];
                if validate_lua_50_header(bytecode).is_ok() {
                    return Ok(bytecode.to_vec());
                }
            }
        }

        let bytecode = &chunk_data[pos..];
        if validate_lua_50_header(bytecode).is_ok() {
            return Ok(bytecode.to_vec());
        }
    }

    bail!("No valid Lua 5.0.2 bytecode found in this chunk.")
}

pub fn replace_lua_bytecode(chunk_data: &[u8], new_bytecode: &[u8]) -> Result<Vec<u8>> {
    validate_lua_50_header(new_bytecode)?;

    if chunk_data.starts_with(LUA_MAGIC) {
        return Ok(new_bytecode.to_vec());
    }

    if let Some(pos) = chunk_data.windows(4).position(|w| w == LUA_MAGIC) {
        if pos >= 4 {
            let declared_len =
                u32::from_le_bytes(chunk_data[pos - 4..pos].try_into().unwrap_or_default())
                    as usize;

            if pos + declared_len <= chunk_data.len() {
                let mut new_chunk = chunk_data[..pos - 4].to_vec();
                new_chunk.extend_from_slice(&(new_bytecode.len() as u32).to_le_bytes());
                new_chunk.extend_from_slice(new_bytecode);
                new_chunk.extend_from_slice(&chunk_data[pos + declared_len..]);
                return Ok(new_chunk);
            }
        }

        let mut new_chunk = chunk_data[..pos].to_vec();
        new_chunk.extend_from_slice(new_bytecode);
        return Ok(new_chunk);
    }

    let new_len = new_bytecode.len() as u32;
    if let Ok((type_id, mut elements)) = parse_typed_container(chunk_data) {
        let mut found_bytecode = false;
        for (id, data) in elements.iter_mut() {
            if *id == 22 {
                *data = new_len.to_le_bytes().to_vec();
            } else if *id == 23 {
                *data = new_bytecode.to_vec();
                found_bytecode = true;
            }
        }
        if !found_bytecode {
            elements.push((22, new_len.to_le_bytes().to_vec()));
            elements.push((23, new_bytecode.to_vec()));
            elements.sort_by_key(|e| e.0);
        }
        return Ok(build_typed_container(type_id, &elements));
    }

    bail!("Could not find Lua bytecode to replace");
}
