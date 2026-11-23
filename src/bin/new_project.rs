//! Create an empty PRP project from scratch (no baseline archive).
//! Usage: new_project <dir> [--name NAME] [--major N] [--minor N] [--big-endian] [--no-footer]
use std::path::Path;
use treovl_core::engine::container::authoring::{NewProjectOptions, new_project};
use treovl_core::engine::format::Endian;
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let dir = Path::new(args.get(1).expect("usage: new_project <dir> [options]"));
    let mut o = NewProjectOptions::default();
    let mut i = 2;
    while i < args.len() {
        match args[i].as_str() {
            "--name" => {
                o.name = args.get(i + 1).cloned().unwrap_or_default();
                i += 2
            }
            "--major" => {
                o.major = args
                    .get(i + 1)
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(o.major);
                i += 2
            }
            "--minor" => {
                o.minor = args
                    .get(i + 1)
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(o.minor);
                i += 2
            }
            "--big-endian" => {
                o.endian = Endian::Big;
                i += 1
            }
            "--no-footer" => {
                o.has_footer = false;
                i += 1
            }
            _ => {
                eprintln!("unknown option: {}", args[i]);
                std::process::exit(2)
            }
        }
    }
    match new_project(dir, &o) {
        Ok(m) => println!(
            "created {} v{}.{} '{}' at {}",
            m.header.magic,
            m.header.major_version,
            m.header.minor_version,
            o.name,
            dir.display()
        ),
        Err(e) => {
            eprintln!("[!] {e}");
            std::process::exit(1)
        }
    }
}
