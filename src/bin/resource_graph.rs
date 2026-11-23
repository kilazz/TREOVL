//! Build and dump the identity-aware resource graph for a project.
//!
//! Usage:
//!   resource_graph <project_dir> [--json <out.json>] [--key <tag20>] [--stem <name>]
use std::path::Path;
use treovl_core::engine::analysis::resource_graph::ResourceGraph;
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let project = Path::new(
        args.get(1)
            .expect("usage: resource_graph <project> [--json out] [--key key] [--stem name]"),
    );
    let g = ResourceGraph::build(project).expect("build graph");
    println!(
        "nodes={} edges={} keys={}",
        g.nodes.len(),
        g.edges.len(),
        g.by_key.len()
    );
    if let Some(i) = args.iter().position(|a| a == "--key") {
        let k = &args[i + 1];
        if let Some(n) = g.resolve_key(k) {
            println!(
                "KEY {k} -> chunk={} canon={} edit={}",
                n.chunk, n.canonical, n.edit_path
            )
        } else {
            println!("KEY {k} -> NOT FOUND")
        }
    }
    if let Some(i) = args.iter().position(|a| a == "--stem") {
        let s = &args[i + 1];
        for (label, target, cat) in g.compat_links_for_stem(s) {
            println!("LINK [{cat}] {label} -> {target}")
        }
    }
    if let Some(i) = args.iter().position(|a| a == "--json") {
        let out = &args[i + 1];
        std::fs::write(out, serde_json::to_string_pretty(&g).unwrap()).unwrap();
        println!("wrote {out}");
    }
}
