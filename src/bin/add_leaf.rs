//! Add a raw binary leaf (or an empty container) to a scratch project.
//! Usage:
//!   add_leaf <project> <bin_file> [--parent 0/23] [--id 0x64]
//!   add_leaf <project> --container [--parent 0/23] [--id 0x64]
use std::path::Path;
use treovl_core::engine::container::authoring::{add_container, add_leaf};
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let project = Path::new(
        args.get(1)
            .expect("usage: add_leaf <project> <bin|--container> [--parent path] [--id hex]"),
    );
    let container = args.iter().any(|a| a == "--container");
    let src = args.get(2).map(|s| Path::new(s.as_str()));
    let mut parent = "0".to_string();
    let mut id = None;
    let mut i = 2;
    while i < args.len() {
        match args[i].as_str() {
            "--parent" => {
                parent = args.get(i + 1).cloned().unwrap_or_else(|| "0".into());
                i += 2
            }
            "--id" => {
                id = args
                    .get(i + 1)
                    .and_then(|s| u32::from_str_radix(s.trim_start_matches("0x"), 16).ok());
                i += 2
            }
            "--container" => i += 1,
            _ => i += 1,
        }
    }
    let r = if container {
        add_container(project, &parent, id)
    } else {
        let p = src.unwrap_or_else(|| {
            eprintln!("missing bin file");
            std::process::exit(2)
        });
        add_leaf(project, p, &parent, id)
    };
    match r {
        Ok(path) => println!("added leaf at {path}"),
        Err(e) => {
            eprintln!("[!] {e}");
            std::process::exit(1)
        }
    }
}
