//! Import an edited shader back into a TREOVL project directory.
//!
//! Input may be a compiled `.bin` (bytecode) or an edited `.hlsl`, which is
//! compiled with the Windows SDK `fxc.exe`. The shader name is inferred from
//! the file name (`0005_vs_VS_DefaultVL.fva.hlsl` -> `VS\DefaultVL.fva`) or
//! given explicitly with `--name`.
//!
//! Usage:
//!   import_shader <input.hlsl|input.bin> <project_dir> [--name <shader_name>]
use std::path::{Path, PathBuf};
use treovl_core::engine::assets::shader::{
    compile_hlsl, find_shader_profile, import_shader_bytecode, shader_name_from_filename,
};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!(
            "usage: import_shader <input.hlsl|input.bin> <project_dir> [--name <shader_name>]"
        );
        std::process::exit(2);
    }
    let input = PathBuf::from(&args[1]);
    let project = PathBuf::from(&args[2]);
    let explicit = args
        .iter()
        .position(|a| a == "--name")
        .and_then(|i| args.get(i + 1));
    let name = explicit.cloned().or_else(|| {
        input
            .file_name()
            .and_then(|n| n.to_str())
            .and_then(shader_name_from_filename)
    });
    let Some(name) = name else {
        eprintln!(
            "could not infer shader name from {:?}; pass --name",
            input.file_name()
        );
        std::process::exit(2);
    };

    let bytecode = if input.extension().and_then(|e| e.to_str()) == Some("hlsl") {
        let profile = match find_shader_profile(&project, &name) {
            Ok(p) => p.to_string(),
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        };
        let tmp = std::env::temp_dir().join(format!("treovl_import_{}.fxc", std::process::id()));
        if let Err(e) = compile_hlsl(&input, &tmp, &profile) {
            eprintln!("{e}");
            std::process::exit(1);
        }
        let bytes = std::fs::read(&tmp).unwrap_or_default();
        let _ = std::fs::remove_file(&tmp);
        println!(
            "[+] compiled {:?} -> {} bytes ({profile})",
            input.file_name(),
            bytes.len()
        );
        bytes
    } else {
        match std::fs::read(&input) {
            Ok(b) => b,
            Err(e) => {
                eprintln!("read {:?}: {e}", input);
                std::process::exit(1);
            }
        }
    };
    if bytecode.is_empty() {
        eprintln!("empty shader bytecode");
        std::process::exit(1);
    }

    match import_shader_bytecode(&project, &name, &bytecode) {
        Ok(results) => {
            for (chunk, old, new) in results {
                println!(
                    "[+] patched {} in {}: {} -> {} bytes",
                    name,
                    Path::new(&chunk)
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy(),
                    old,
                    new
                );
            }
            println!("[+] now run: pack <project_dir> <output.prp>");
        }
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    }
}
