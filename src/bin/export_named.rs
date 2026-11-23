//! Build `named_map.json` for a project (thin wrapper around the core identity layer).
use std::path::Path;
use treovl_core::engine::container::identity::IdentityMap;
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let project = Path::new(args.get(1).expect("usage: export_named <project_dir>"));
    let map = IdentityMap::build(project).expect("build identity map");
    map.save(project).expect("save named_map.json");
    println!(
        "mapped {} leaves -> {}",
        map.entries.len(),
        project.join("named_map.json").display()
    );
}
