//! Compile an HLSL file into D3D9 shader bytecode with the Windows SDK fxc.exe.
//!
//! Usage: compile_shader <in.hlsl> <out.bin> [profile=vs_2_0|ps_2_0]
use std::path::Path;
use treovl_core::engine::assets::shader::compile_hlsl;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!("usage: compile_shader <in.hlsl> <out.bin> [profile]");
        std::process::exit(2);
    }
    let hlsl = Path::new(&args[1]);
    let out = Path::new(&args[2]);
    let profile = args.get(3).map(String::as_str).unwrap_or("vs_2_0");
    match compile_hlsl(hlsl, out, profile) {
        Ok(()) => println!("compiled {hlsl:?} -> {out:?} ({profile})"),
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    }
}
