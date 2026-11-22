//! Rename `edit/` assets from `Name_chunk_NNNN.ext` to `Name.ext` using
//! `named_map.json` for the canonical display name. Storage layout and the
//! `<kind>/` folders are preserved: GUI and processors keep working.
//!
//! Collisions are resolved by keeping the chunk id suffix only for the
//! conflicting subset. `state.json` keys are rewritten to the new paths.
//!
//! Usage: migrate_edit_names <project_dir> [--dry-run]
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use treovl_core::engine::container::sync::{read_state, write_state, AssetSyncCache, AssetSyncEntry};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let project = Path::new(args.get(1).expect("usage: migrate_edit_names <project> [--dry-run]"));
    let dry = args.iter().any(|a| a == "--dry-run");

    let map_json: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(project.join("named_map.json")).expect("named_map.json"),
    ).expect("parse named_map.json");
    let entries = map_json["entries"].as_object().expect("entries object");

    // chunk filename -> display label from the canonical path's final segment
    let mut label: HashMap<String, String> = HashMap::new();
    for v in entries.values() {
        let Some(chunk) = v["chunk"].as_str() else { continue };
        let Some(canon) = v["category"].as_str() else { continue };
        let name = v["name"].as_str().unwrap_or("");
        let base = if name.is_empty() {
            Path::new(v["chunk"].as_str().unwrap_or("x"))
                .file_stem().unwrap_or_default().to_string_lossy().to_string()
        } else {
            name.to_string()
        };
        let clean: String = base.chars().map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            _ => c,
        }).collect::<String>().trim_matches('_').to_string();
        let _ = canon;
        label.insert(chunk.to_string(), clean);
    }

    let cache: AssetSyncCache = read_state(project).unwrap().unwrap();
    let modified = cache.entries.values().filter(|e| e.is_modified).count();
    if modified > 0 && !dry {
        eprintln!("[*] {modified} modified assets; files are renamed in place (content preserved)");
    }

    let mut new_entries: HashMap<String, AssetSyncEntry> = HashMap::new();
    let mut renamed = 0usize;
    let mut kept = 0usize;
    // Windows paths are case-insensitive: track lowercased targets as well.
    let mut seen: HashSet<String> = HashSet::new();
    let mut lower_seen: HashSet<String> = HashSet::new();
    // Pre-compute how many entries want each case-folded target.
    let mut folded_counts: HashMap<String, usize> = HashMap::new();
    for key in cache.entries.keys() {
        let old_path = project.join(key);
        let ext = old_path.extension().and_then(|e| e.to_str()).unwrap_or("json");
        let folder = old_path.parent().unwrap_or(project)
            .strip_prefix(project).unwrap_or(Path::new(""))
            .to_string_lossy().to_string();
        let chunk = Path::new(&cache.entries[key].chunk_rel_path)
            .file_name().unwrap_or_default().to_string_lossy().to_string();
        if let Some(l) = label.get(&chunk) {
            let folded = format!("{}/{}.{}", folder, l, ext).to_lowercase();
            *folded_counts.entry(folded).or_default() += 1;
        }
    }

    for (old_key, entry) in &cache.entries {
        let old_path = project.join(old_key);
        let ext = old_path.extension().and_then(|e| e.to_str()).unwrap_or("json");
        let folder = old_path.parent().unwrap_or(project)
            .strip_prefix(project).unwrap_or(Path::new(""))
            .to_string_lossy().to_string();
        let chunk = Path::new(&entry.chunk_rel_path)
            .file_name().unwrap_or_default().to_string_lossy().to_string();

        let target_rel = if let Some(l) = label.get(&chunk) {
            let plain = format!("{}.{}", l, ext);
            let folded = if folder.is_empty() { plain.clone() } else { format!("{folder}/{plain}") }.to_lowercase();
            let count = folded_counts.get(&folded).copied().unwrap_or(1);
            let file = if count > 1 {
                // Disambiguate EVERY case-insensitively colliding asset.
                let stem = old_path.file_stem().unwrap_or_default().to_string_lossy();
                let suffix = stem.rsplit_once("_chunk_").map(|(_, s)| s).unwrap_or(&stem);
                format!("{l}_chunk_{suffix}.{ext}")
            } else {
                plain
            };
            if folder.is_empty() { file } else { format!("{folder}/{file}") }
        } else {
            old_key.clone()
        };

        let target_path: PathBuf = project.join(&target_rel);
        if target_path != old_path {
            if !dry && old_path.exists() && !target_path.exists() {
                if let Some(parent) = target_path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                std::fs::rename(&old_path, &target_path)
                    .unwrap_or_else(|e| panic!("rename {} -> {}: {}", old_key, target_rel, e));
            }
            renamed += 1;
        } else {
            kept += 1;
        }
        if !seen.insert(target_rel.clone()) || !lower_seen.insert(target_rel.to_lowercase()) {
            eprintln!("[!] duplicate target: {target_rel}");
        }
        new_entries.insert(target_rel, entry.clone());
    }

    if !dry {
        write_state(project, &AssetSyncCache { entries: new_entries }).expect("write state.json");
    }
    println!("{} {renamed} renamed, {kept} kept", if dry { "DRY-RUN:" } else { "MIGRATED:" });
}
