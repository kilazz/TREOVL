//! Rename edit paths using `named_map.json` (thin wrapper around the core identity layer).
//! Usage: migrate_edit_names <project_dir> [--dry-run]
use std::path::Path;
use treovl_core::engine::container::identity::IdentityMap;
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let project = Path::new(
        args.get(1)
            .expect("usage: migrate_edit_names <project_dir> [--dry-run]"),
    );
    let dry = args.iter().any(|a| a == "--dry-run");
    let map: IdentityMap = serde_json::from_str(
        &std::fs::read_to_string(project.join("named_map.json")).expect("map"),
    )
    .unwrap();
    if dry {
        println!("DRY-RUN: {} entries would be considered", map.entries.len());
        return;
    }
    let (renamed, kept) = map.migrate_edit_paths(project).expect("migrate");
    println!("MIGRATED: {renamed} renamed, {kept} kept");
}
