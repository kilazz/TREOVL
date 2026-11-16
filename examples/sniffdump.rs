//! Diagnostic: sniffs every chunk of a project and prints what it was recognised as.
//!
//! Usage: cargo run --example sniffdump -- <project_dir>

use TREOVL::engine::assets::sniffer::sniff_asset;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let dir = std::path::Path::new(&args[1]).join("chunks");

    let mut paths: Vec<_> = std::fs::read_dir(&dir)
        .expect("chunks dir")
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "bin"))
        .collect();
    paths.sort();

    for p in paths {
        let Ok(bytes) = std::fs::read(&p) else {
            continue;
        };
        let stem = p
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        let sniffed = sniff_asset(&bytes, &stem);
        println!(
            "{:<24} {:<14} {:<44} {}",
            stem,
            format!("{:?}", sniffed.kind),
            sniffed.kind_name,
            sniffed.display_name
        );
    }
}
