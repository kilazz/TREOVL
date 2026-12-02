use super::types::*;
use anyhow::{Context, Result, bail};
use byteorder::{LittleEndian, ReadBytesExt};
use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::process::Command;
use tempfile::Builder;

pub fn find_luac_executable() -> Option<PathBuf> {
    let candidates = [
        PathBuf::from("bin/lua/luac50.exe"),
        PathBuf::from("bin/luac50.exe"),
        PathBuf::from("bin/win32/luac50.exe"),
        PathBuf::from("bin/luac.exe"),
        PathBuf::from("luac50.exe"),
        PathBuf::from("luac.exe"),
    ];

    for c in &candidates {
        if c.exists() {
            return Some(c.clone());
        }
    }

    if let Ok(exe) = std::env::current_exe()
        && let Some(parent) = exe.parent()
    {
        for c in &candidates {
            let p = parent.join(c);
            if p.exists() {
                return Some(p);
            }
        }
    }

    if Command::new("luac50").arg("-v").output().is_ok() {
        return Some(PathBuf::from("luac50"));
    }
    if Command::new("luac").arg("-v").output().is_ok() {
        return Some(PathBuf::from("luac"));
    }

    None
}

pub fn find_luadec_executable() -> Option<PathBuf> {
    let candidates = [
        PathBuf::from("bin/lua/luadec50.exe"),
        PathBuf::from("bin/luadec50.exe"),
        PathBuf::from("bin/win32/luadec50.exe"),
        PathBuf::from("bin/luadec.exe"),
        PathBuf::from("luadec50.exe"),
        PathBuf::from("luadec.exe"),
    ];

    for c in &candidates {
        if c.exists() {
            return Some(c.clone());
        }
    }

    if let Ok(exe) = std::env::current_exe()
        && let Some(parent) = exe.parent()
    {
        for c in &candidates {
            let p = parent.join(c);
            if p.exists() {
                return Some(p);
            }
        }
    }

    if Command::new("luadec50").output().is_ok() {
        return Some(PathBuf::from("luadec50"));
    }
    if Command::new("luadec").output().is_ok() {
        return Some(PathBuf::from("luadec"));
    }

    None
}

pub fn compile_lua_script(source_path: &Path) -> Result<Vec<u8>> {
    let compiler = find_luac_executable().context(
        "Lua 5.0 compiler (luac50.exe) not found! Please place luac50.exe into the root folder, 'bin/' or 'bin/lua/'.",
    )?;

    let temp_file = Builder::new()
        .prefix("ovl_lua_compile_")
        .suffix(".luac")
        .tempfile()
        .context("Failed to allocate secure temporary file for Lua compilation")?;
    let temp_out = temp_file.path().to_path_buf();

    let output = Command::new(&compiler)
        .arg("-o")
        .arg(&temp_out)
        .arg(source_path)
        .output()
        .with_context(|| format!("Failed to execute Lua compiler: {:?}", compiler))?;

    if !output.status.success() {
        let err_msg = String::from_utf8_lossy(&output.stderr);
        bail!(
            "Lua 5.0 Compilation Error in {:?}:\n{}",
            source_path.file_name().unwrap_or_default(),
            err_msg.trim()
        );
    }

    let bytecode = fs::read(&temp_out)
        .with_context(|| format!("Failed to read compiled bytecode from {:?}", temp_out))?;

    validate_lua_50_header(&bytecode)?;
    Ok(bytecode)
}

pub fn validate_lua_50_header(bytecode: &[u8]) -> Result<()> {
    if bytecode.len() < 22 {
        bail!("Bytecode is too short to be valid Lua 5.0.");
    }
    if &bytecode[0..4] != LUA_MAGIC {
        bail!("Missing '\\x1bLua' signature. Engine requires compiled bytecode.");
    }
    if bytecode[4] != LUA_VERSION_50 {
        bail!(
            "Incompatible Lua version (0x{:02X}). Overlord requires Lua 5.0.2 (0x50).",
            bytecode[4]
        );
    }
    Ok(())
}

pub(super) fn read_lua_string(cur: &mut Cursor<&[u8]>) -> Result<Option<String>> {
    let len = cur.read_u32::<LittleEndian>()? as usize;
    if len == 0 {
        return Ok(None);
    }
    if len > 65_536 {
        bail!(
            "Lua string length ({}) exceeds safe memory limit (64 KB)",
            len
        );
    }
    let pos = cur.position() as usize;
    let data = cur.get_ref();
    if pos + len > data.len() {
        bail!("Unexpected EOF while reading Lua string");
    }
    let mut raw = &data[pos..pos + len];
    if raw.ends_with(b"\x00") {
        raw = &raw[..raw.len() - 1];
    }
    let s = String::from_utf8_lossy(raw).to_string();
    cur.set_position((pos + len) as u64);
    Ok(Some(s))
}
