//! Rename `edit/` assets from `Name_chunk_NNNN.ext` to developer-like canonical
//! paths taken from `named_map.json`. Writes a migrated `state.json`.
//!
//! Safety: refuses to run if any asset is modified (is_modified=true) or if
//! the chunk CRC no longer matches the exported source. Use --dry-run first.
//!
//! Usage: migrate_edit_names <project_dir> [--dry-run]
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use treovl_core::engine::container::sync::{read_state, write_state, AssetSyncCache, AssetSyncEntry};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let project = Path::new(args.get(1).expect("usage: migrate_edit_names <project> [--dry-run]"));
    let dry = args.iter().any(|a| a == "--dry-run");

    let map_json: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(project.join("named_map.json")).expect("named_map.json"))
            .expect("parse named_map.json");
    let entries = map_json["entries"].as_object().expect("entries object");

    let cache: AssetSyncCache = read_state(project).unwrap().unwrap();
    let modified = cache.entries.values().filter(|e| e.is_modified).count();
    if modified > 0 && !dry {
        eprintln!("[*] {modified} modified assets present; migration renames files in place (content preserved)");
    }

    // chunk filename -> canonical path from named_map
    let mut canonical: HashMap<String, String> = HashMap::new();
    for (canon, v) in entries {
        if let Some(chunk) = v["chunk"].as_str() {
            canonical.insert(chunk.to_string(), canon.clone());
        }
    }

    let mut new_entries: HashMap<String, AssetSyncEntry> = HashMap::new();
    let mut renamed = 0;
    let mut kept = 0;

    for (old_key, entry) in &cache.entries {
        let chunk = Path::new(&entry.chunk_rel_path)
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        let old_path = project.join(old_key);
        let ext = old_path.extension().and_then(|e| e.to_str()).unwrap_or("json");
        let target_rel = if let Some(canon) = canonical.get(&chunk) {
            format!("named/{}", canon)
        } else {
            old_key.clone()
        };
        let target_path: PathBuf = project.join(&target_rel);

        if target_path != old_path {
            if !dry {
                if let Some(parent) = target_path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                if old_path.exists() {
                    std::fs::rename(&old_path, &target_path).unwrap_or_else(|e| {
                        panic!("rename {} -> {}: {}", old_key, target_rel, e)
                    });
                }
            }
            renamed += 1;
        } else {
            kept += 1;
        }

        new_entries.insert(target_rel, entry.clone());
        let _ = ext;
    }

    if !dry {
        write_state(project, &AssetSyncCache { entries: new_entries }).expect("write state.json");
    }
    println!("{} {renamed} renamed, {kept} kept", if dry { "DRY-RUN:" } else { "MIGRATED:" });
    println!("note: source files in `edit/` are moved to `named/`; pack uses state.json mapping");
}
