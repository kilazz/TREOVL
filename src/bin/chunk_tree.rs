//! Print a readable archive tree derived from `project.json`, `state.json` and
//! the chunk bytes. Nothing new is written to the project.
//!
//! Usage: chunk_tree <project_dir> [filter]
use std::path::Path;

use treovl_core::engine::container::node::PrpNode;
use treovl_core::engine::container::project::ProjectManifest;
use treovl_core::engine::project::scan::leaf_label;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("usage: chunk_tree <project_dir> [filter]");
        std::process::exit(2);
    }
    let project = Path::new(&args[1]);
    let filter = args.get(2).map(|s| s.to_lowercase());
    let text = match std::fs::read_to_string(project.join("project.json")) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    };
    let manifest: ProjectManifest = match serde_json::from_str(&text) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    };

    let state = treovl_core::engine::container::sync::read_state(project)
        .ok()
        .flatten();
    let mut shown = 0usize;
    print_node(
        &manifest.root,
        0,
        project,
        filter.as_deref(),
        state.as_ref(),
        &mut shown,
    );
    println!("--- {shown} matching leaves ---");
}

fn print_node(
    node: &PrpNode,
    depth: usize,
    project: &Path,
    filter: Option<&str>,
    state: Option<&treovl_core::engine::container::sync::AssetSyncCache>,
    shown: &mut usize,
) {
    let indent = "    ".repeat(depth);
    if node.is_container {
        if filter.is_some()
            && !node
                .children
                .iter()
                .any(|c| node_has_match(c, project, filter.unwrap()))
        {
            return;
        }
        println!("{indent}[{:02X}] +{}", node.id, node.children.len());
        for child in &node.children {
            print_node(child, depth + 1, project, filter, state, shown);
        }
        return;
    }
    let Some(file_path) = &node.file_path else {
        return;
    };
    let bytes = std::fs::read(project.join(file_path)).unwrap_or_default();
    let label = leaf_label(project, file_path, &bytes);
    let modified = state
        .and_then(|s| {
            s.entries
                .values()
                .find(|e| e.chunk_rel_path == *file_path)
                .map(|e| e.is_modified)
        })
        .unwrap_or(false);
    let haystack = format!("{label} {file_path}").to_lowercase();
    if filter.is_some_and(|f| !haystack.contains(f)) {
        return;
    }
    let mark = if modified { " [MOD]" } else { "" };
    println!(
        "{indent}[{:02X}] {label}  ({}, {} bytes){mark}",
        node.id,
        file_path.rsplit('/').next().unwrap_or(file_path),
        bytes.len()
    );
    *shown += 1;
}

fn node_has_match(node: &PrpNode, project: &Path, filter: &str) -> bool {
    if node.is_container {
        return node
            .children
            .iter()
            .any(|c| node_has_match(c, project, filter));
    }
    let Some(path) = &node.file_path else {
        return false;
    };
    let bytes = std::fs::read(project.join(path)).unwrap_or_default();
    let label = leaf_label(project, path, &bytes);
    format!("{label} {path}").to_lowercase().contains(filter)
}
