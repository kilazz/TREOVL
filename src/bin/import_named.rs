//! Print canonical, chunk, key, category, and leaf-path details for a named/canonical path.
//! Usage: import_named <project_dir> <canonical_path>
use std::path::Path;
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let project = Path::new(
        args.get(1)
            .expect("usage: import_named <project> <canonical_path>"),
    );
    let key = args.get(2).expect("canonical path").replace('\\', "/");
    let map: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(project.join("named_map.json")).expect("map"),
    )
    .unwrap();
    let Some(e) = map["entries"][&*key].as_object() else {
        eprintln!("not found: {key}");
        std::process::exit(1)
    };
    println!("canonical={key}");
    println!("chunk={}", e["chunk"].as_str().unwrap_or(""));
    println!("key={}", e["key"].as_str().unwrap_or(""));
    println!("category={}", e["category"].as_str().unwrap_or(""));
    println!("leaf_path={}", e["leaf_path"].as_str().unwrap_or(""));
}
