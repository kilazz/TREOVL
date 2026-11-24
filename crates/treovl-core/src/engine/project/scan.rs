//! Scanning of the workspace for editable chunks.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::engine::assets::sniffer::{
    AssetKind, IdentityHint, sniff_asset, sniff_asset_with_identity,
};
use crate::engine::container::identity::IdentityMap;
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

/// Human-readable label for a chunk, derived on demand from the binary and
/// `state.json`. No label is stored anywhere, so there is no second source of
/// truth to drift out of sync.
pub fn leaf_label(project_dir: &Path, chunk_rel_path: &str, bytes: &[u8]) -> String {
    if let Some(name) = crate::engine::assets::embedded_name_hint(bytes) {
        return name;
    }
    let stem = Path::new(chunk_rel_path)
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();
    if let Ok(Some(cache)) = crate::engine::container::sync::read_state(project_dir) {
        for (asset, entry) in &cache.entries {
            if entry.chunk_rel_path == chunk_rel_path {
                let raw = Path::new(asset)
                    .file_stem()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string();
                return raw.split("_chunk_").next().unwrap_or(&raw).to_string();
            }
        }
    }
    sniff_asset(bytes, &stem).display_name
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
        let name = Path::new(&entry.chunk_rel_path)
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        modified.insert(name.clone(), entry.is_modified);
        leaves.insert(name, entry.leaf_path.clone());
    }
    (modified, leaves)
}

/// Lists every editable chunk of the project.
pub fn scan_project_assets(project_dir: &Path) -> Vec<ScannedAsset> {
    let (cache_map, leaf_map) = read_sync_meta(project_dir);
    let identity = IdentityMap::load(project_dir).unwrap_or_default();
    let hints: HashMap<String, IdentityHint> = identity
        .entries
        .values()
        .filter_map(|entry| {
            let chunk = entry.get("chunk")?.as_str()?.to_owned();
            let str_field = |key: &str| {
                entry
                    .get(key)
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or_default()
                    .to_owned()
            };
            Some((
                chunk,
                IdentityHint {
                    category: str_field("category"),
                    key: str_field("key"),
                    kind: str_field("kind"),
                },
            ))
        })
        .collect();

    let mut assets = Vec::new();
    let mut paths = crate::engine::container::baseline::data_chunk_files(project_dir);
    paths.sort();

    for path in paths {
        let filename = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        let bytes = fs::read(&path).unwrap_or_default();
        let sniffed = sniff_asset_with_identity(&bytes, &filename, hints.get(&filename));

        let rel_key = filename.clone();
        let is_modified = cache_map.get(&rel_key).copied().unwrap_or_else(|| {
            crate::engine::container::baseline::read_baseline_chunk(project_dir, &filename)
                .is_some_and(|v_bytes| calculate_crc32(&v_bytes) != calculate_crc32(&bytes))
        });

        let path_str = path.to_string_lossy().to_string();
        let leaf_path = leaf_map
            .get(&rel_key)
            .map(String::as_str)
            .unwrap_or_default();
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
