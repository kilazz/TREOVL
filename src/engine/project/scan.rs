//! Scanning of the workspace for editable chunks.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::engine::assets::sniffer::{AssetKind, sniff_asset};
use crate::engine::container::sync::calculate_crc32;

/// A chunk of the workspace together with everything the asset list needs to show it.
#[derive(Clone)]
pub struct ScannedAsset {
    /// Human readable name of the asset.
    pub display_name: String,
    /// The sniffed asset type.
    pub kind: AssetKind,
    /// Human readable name of the asset type.
    pub kind_name: &'static str,
    /// Icon of the asset type.
    pub icon: &'static str,
    /// Absolute path of the chunk.
    pub path: PathBuf,
    /// Size of the chunk in bytes.
    pub size_bytes: u64,
    /// Whether the chunk differs from the vanilla baseline.
    pub is_modified: bool,
    /// Lower cased haystack used by the search filter.
    pub search_token: String,
}

/// Returns the directory the editable chunks live in.
pub fn chunks_dir_of(project_dir: &Path) -> PathBuf {
    let working = project_dir.join("chunks");
    if working.exists() {
        working
    } else {
        project_dir.join("chunks_vanilla")
    }
}

/// Reads the modification flags that were recorded by the last sync.
fn read_modification_cache(project_dir: &Path) -> HashMap<String, bool> {
    let cache_file = project_dir.join(".asset_cache.json");
    let Ok(content) = fs::read_to_string(cache_file) else {
        return HashMap::new();
    };
    let Ok(cache) =
        serde_json::from_str::<crate::engine::container::sync::AssetSyncCache>(&content)
    else {
        return HashMap::new();
    };
    cache
        .entries
        .values()
        .map(|e| (e.chunk_rel_path.clone(), e.is_modified))
        .collect()
}

/// Lists every editable chunk of the project.
pub fn scan_project_assets(project_dir: &Path) -> Vec<ScannedAsset> {
    let chunks_dir = chunks_dir_of(project_dir);
    let cache_map = read_modification_cache(project_dir);
    let vanilla_dir = project_dir.join("chunks_vanilla");

    let mut assets = Vec::new();

    let Ok(entries) = fs::read_dir(&chunks_dir) else {
        return assets;
    };

    let mut sorted_entries: Vec<_> = entries.filter_map(|e| e.ok()).collect();
    sorted_entries.sort_by_key(|e| e.file_name());

    for entry in sorted_entries {
        let path = entry.path();
        if !path.is_file() || !path.extension().is_some_and(|e| e == "bin") {
            continue;
        }

        let filename = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        let bytes = fs::read(&path).unwrap_or_default();
        let sniffed = sniff_asset(&bytes, &filename);

        let rel_key = format!("chunks/{}", filename);
        let is_modified = cache_map.get(&rel_key).copied().unwrap_or_else(|| {
            let vanilla_file = vanilla_dir.join(&filename);
            if vanilla_file.exists()
                && let Ok(v_bytes) = fs::read(vanilla_file)
            {
                calculate_crc32(&v_bytes) != calculate_crc32(&bytes)
            } else {
                false
            }
        });

        let path_str = path.to_string_lossy().to_string();
        let search_token = format!(
            "{} {} {}",
            sniffed.display_name, sniffed.kind_name, path_str
        )
        .to_lowercase();

        assets.push(ScannedAsset {
            display_name: sniffed.display_name,
            kind: sniffed.kind,
            kind_name: sniffed.kind_name,
            icon: sniffed.icon,
            path,
            size_bytes: bytes.len() as u64,
            is_modified,
            search_token,
        });
    }

    assets
}
