use crate::engine::assets::sniffer::AssetKind;
pub use crate::engine::format::calculate_crc32;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct AssetSyncEntry {
    /// Path of the leaf file, e.g. `data/chunk_0657_id0x20.bin`.
    pub chunk_rel_path: String,
    /// Structural path of the same leaf in the archive tree, e.g. `0/26/32`.
    #[serde(default)]
    pub leaf_path: String,
    pub asset_kind: AssetKind,
    /// CRC32 of the asset file at export time; a mismatch means "user edited".
    pub source_crc32: u32,
    #[serde(default)]
    pub is_modified: bool,
}

#[derive(Serialize, Deserialize, Default, Debug)]
pub struct AssetSyncCache {
    pub entries: HashMap<String, AssetSyncEntry>,
}

/// Single sync-state file: asset path -> owning chunk, kind and source hash.
pub const STATE_FILE: &str = "state.json";

pub fn read_state(project_dir: &std::path::Path) -> anyhow::Result<Option<AssetSyncCache>> {
    let path = project_dir.join(STATE_FILE);
    if !path.is_file() {
        return Ok(None);
    }
    Ok(Some(serde_json::from_str(&std::fs::read_to_string(path)?)?))
}

pub fn write_state(
    project_dir: &std::path::Path,
    cache: &AssetSyncCache,
) -> anyhow::Result<()> {
    std::fs::write(
        project_dir.join(STATE_FILE),
        serde_json::to_string_pretty(cache)?,
    )?;
    Ok(())
}

/// Marks the asset owning a leaf as unchanged, with its current source CRC.
/// Used when a leaf is edited directly (native byte editor, shader import) so
/// the next `pack` does not rebuild it from the pristine baseline.
pub fn mark_leaf_custom(
    project_dir: &std::path::Path,
    chunk_rel_path: &str,
) -> anyhow::Result<()> {
    let Some(mut cache) = read_state(project_dir)? else {
        return Ok(());
    };
    for (rel, entry) in cache.entries.iter_mut() {
        if entry.chunk_rel_path == chunk_rel_path {
            let asset = project_dir.join(rel);
            let bytes = std::fs::read(&asset).unwrap_or_default();
            entry.source_crc32 = calculate_crc32(&bytes);
            entry.is_modified = false;
        }
    }
    write_state(project_dir, &cache)
}

pub fn sanitize_filename(name: &str) -> String {
    let clean: String = name
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '[' | ']' => '_',
            _ => c,
        })
        .collect();
    clean.trim_matches('_').to_string()
}

pub fn build_asset_filename(display_name: &str, stem: &str, ext: &str) -> String {
    let clean_title = sanitize_filename(display_name);
    let clean_title = clean_title
        .split('(')
        .next()
        .unwrap_or(&clean_title)
        .trim()
        .trim_matches('_');
    if clean_title.is_empty() || clean_title == stem {
        format!("{}.{}", stem, ext)
    } else {
        format!("{}_{}.{}", clean_title, stem, ext)
    }
}
