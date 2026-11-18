use crate::engine::assets::m8ld::{
    M8LD_MAGIC, M8ldMetaJson, compile_xml_to_8ld, decompile_8ld_to_xml,
};
use anyhow::{Context, Result};
use std::fs;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;
pub fn decompile_8ld_file(src_path: &Path, dst_path: &Path) -> Result<PathBuf> {
    let data = fs::read(src_path).with_context(|| format!("Failed to read {:?}", src_path))?;
    let (seed, xml_str) = decompile_8ld_to_xml(&data)?;

    let target_file = if dst_path.is_dir() {
        let stem = src_path.file_stem().unwrap_or_default();
        dst_path.join(format!("{}.xml", stem.to_string_lossy()))
    } else {
        dst_path.to_path_buf()
    };

    if let Some(parent) = target_file.parent() {
        fs::create_dir_all(parent)?;
    }

    fs::write(&target_file, xml_str.as_bytes())?;

    let meta_path = target_file.with_extension("meta.json");
    let meta = M8ldMetaJson {
        magic: "M8LD".to_string(),
        crc_or_flags_hex: format!("0x{:02X}", seed),
        original_payload_size: data.len(),
        unmapped_binary_hex: None,
    };
    if let Ok(meta_str) = serde_json::to_string_pretty(&meta) {
        let _ = fs::write(meta_path, meta_str.as_bytes());
    }

    Ok(target_file)
}

pub fn compile_8ld_file(src_path: &Path, dst_path: &Path) -> Result<PathBuf> {
    let xml_text =
        fs::read_to_string(src_path).with_context(|| format!("Failed to read {:?}", src_path))?;

    let target_file = if dst_path.is_dir() {
        let stem = src_path.file_stem().unwrap_or_default();
        dst_path.join(format!("{}.8ld", stem.to_string_lossy()))
    } else {
        dst_path.to_path_buf()
    };

    if let Some(parent) = target_file.parent() {
        fs::create_dir_all(parent)?;
    }

    let meta_path = src_path.with_extension("meta.json");
    let seed = if meta_path.exists()
        && let Ok(meta_str) = fs::read_to_string(&meta_path)
        && let Ok(meta) = serde_json::from_str::<M8ldMetaJson>(&meta_str)
    {
        u32::from_str_radix(meta.crc_or_flags_hex.trim_start_matches("0x"), 16).unwrap_or(0x91)
    } else if target_file.exists()
        && let Ok(old_data) = fs::read(&target_file)
        && old_data.len() >= 5
        && old_data.starts_with(M8LD_MAGIC)
    {
        old_data[4] as u32
    } else {
        0x91
    };

    let binary = compile_xml_to_8ld(&xml_text, seed);
    fs::write(&target_file, binary)?;
    Ok(target_file)
}

pub fn batch_decompile_8ld(src_dir: &Path, dst_dir: &Path) -> Result<usize> {
    fs::create_dir_all(dst_dir)?;
    let mut count = 0;

    for entry in WalkDir::new(src_dir).into_iter().filter_map(|e| e.ok()) {
        let path = entry.path();
        if path.is_file()
            && path.extension().is_some_and(|ext| ext == "8ld")
            && let Ok(rel) = path.strip_prefix(src_dir)
        {
            let out_file = dst_dir.join(rel).with_extension("xml");
            if let Some(parent) = out_file.parent() {
                fs::create_dir_all(parent)?;
            }
            if decompile_8ld_file(path, &out_file).is_ok() {
                count += 1;
            }
        }
    }

    Ok(count)
}

pub fn batch_compile_8ld(src_dir: &Path, dst_dir: &Path) -> Result<usize> {
    fs::create_dir_all(dst_dir)?;
    let mut count = 0;

    for entry in WalkDir::new(src_dir).into_iter().filter_map(|e| e.ok()) {
        let path = entry.path();
        if path.is_file()
            && path.extension().is_some_and(|ext| ext == "xml")
            && let Ok(rel) = path.strip_prefix(src_dir)
        {
            let out_file = dst_dir.join(rel).with_extension("8ld");
            if let Some(parent) = out_file.parent() {
                fs::create_dir_all(parent)?;
            }
            if compile_8ld_file(path, &out_file).is_ok() {
                count += 1;
            }
        }
    }

    Ok(count)
}
