//! Native leaf editor: dump or replace the raw element table of an archive leaf.
//!
//! Usage:
//!   native_leaf dump <project_dir> <data/0/26/32/chunk_0657_id0x20.bin>
//!   native_leaf save <project_dir> <chunk_rel_path> <edited.json>
use std::path::{Path, PathBuf};
use treovl_core::engine::container::native_edit::{open_leaf, save_leaf};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 4 {
        eprintln!("usage: native_leaf <dump|save> <project_dir> <chunk_rel_path> [edited.json]");
        std::process::exit(2);
    }
    let project = PathBuf::from(&args[2]);
    let rel = &args[3];
    match args[1].as_str() {
        "dump" => match open_leaf(&project, rel) {
            Ok(leaf) => println!("{}", serde_json::to_string_pretty(&leaf).unwrap()),
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        },
        "save" => {
            let Some(json_path) = args.get(4) else {
                eprintln!("save needs an edited JSON file");
                std::process::exit(2);
            };
            let text = match std::fs::read_to_string(json_path) {
                Ok(t) => t,
                Err(e) => {
                    eprintln!("{e}");
                    std::process::exit(1);
                }
            };
            let value: serde_json::Value = match serde_json::from_str(&text) {
                Ok(v) => v,
                Err(e) => {
                    eprintln!("{e}");
                    std::process::exit(1);
                }
            };
            let type_id = value
                .get("type_id")
                .and_then(|v| v.as_u64())
                .map(|v| v as u32);
            let has_magic = value
                .get("has_magic")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let elements = value
                .get("elements")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|e| {
                            let id = e.get("id")?.as_u64()? as u32;
                            let raw = if let Some(hex) = e.get("raw").and_then(|v| v.as_str()) {
                                hex::decode(hex).ok()?
                            } else {
                                let arr = e.get("raw").and_then(|v| v.as_array())?;
                                arr.iter()
                                    .filter_map(|v| v.as_u64().map(|n| n as u8))
                                    .collect::<Vec<_>>()
                            };
                            Some(treovl_core::engine::container::native_edit::NativeElement {
                                id,
                                large: false,
                                raw,
                            })
                        })
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            match save_leaf(
                &project,
                Path::new(rel).to_str().unwrap_or(rel),
                type_id,
                has_magic,
                &elements,
            ) {
                Ok(()) => println!("[+] wrote {rel}"),
                Err(e) => {
                    eprintln!("{e}");
                    std::process::exit(1);
                }
            }
        }
        other => {
            eprintln!("unknown command {other}");
            std::process::exit(2);
        }
    }
}
