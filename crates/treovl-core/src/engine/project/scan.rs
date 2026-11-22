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
    /// Whether the chunk differs from the pristine baseline.
    pub is_modified: bool,
    /// Lower cased haystack used by the search filter.
    pub search_token: String,
}

/// Returns the directory the editable chunks live in.
pub fn chunks_dir_of(project_dir: &Path) -> PathBuf {
    project_dir.join("data")
}

/// Reads modification flags and structural leaf paths from `state.json`.
fn read_sync_meta(project_dir: &Path) -> (HashMap<String, bool>, HashMap<String, String>) {
    let Ok(Some(cache)) = crate::engine::container::sync::read_state(project_dir) else {
        return (HashMap::new(), HashMap::new());
    };
    let mut modified = HashMap::new();
    let mut leaves = HashMap::new();
    for entry in cache.entries.values() {
        modified.insert(entry.chunk_rel_path.clone(), entry.is_modified);
        leaves.insert(entry.chunk_rel_path.clone(), entry.leaf_path.clone());
    }
    (modified, leaves)
}

/// Lists every editable chunk of the project.
pub fn scan_project_assets(project_dir: &Path) -> Vec<ScannedAsset> {
    let chunks_dir = chunks_dir_of(project_dir);
    let (cache_map, leaf_map) = read_sync_meta(project_dir);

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

        let rel_key = format!("data/{}", filename);
        let is_modified = cache_map.get(&rel_key).copied().unwrap_or_else(|| {
            crate::engine::container::baseline::read_baseline_chunk(project_dir, &filename)
                .is_some_and(|v_bytes| calculate_crc32(&v_bytes) != calculate_crc32(&bytes))
        });

        let path_str = path.to_string_lossy().to_string();
        let leaf_path = leaf_map.get(&rel_key).map(String::as_str).unwrap_or_default();
        let search_token = format!(
            "{} {} {} {}",
            sniffed.display_name, sniffed.kind_name, path_str, leaf_path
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

/// Scans a workspace that may contain several unpacked packages.
///
/// Returns one entry per package directory that looks like a project (has
/// `data/` or `project.json`), together with its assets.
pub fn scan_workspace(workspace_dir: &Path) -> Vec<(String, Vec<ScannedAsset>)> {
    let mut out = Vec::new();
    if !workspace_dir.exists() {
        return out;
    }

    // A workspace may either be a single project or a folder of projects.
    if workspace_dir.join("data").exists() || workspace_dir.join("project.json").exists() {
        let name = workspace_dir
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        out.push((name, scan_project_assets(workspace_dir)));
        return out;
    }

    if let Ok(entries) = fs::read_dir(workspace_dir) {
        let mut dirs: Vec<_> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect();
        dirs.sort();
        for dir in dirs {
            if dir.join("data").exists() || dir.join("project.json").exists() {
                let name = dir
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string();
                out.push((name, scan_project_assets(&dir)));
            }
        }
    }

    out
}
