//! Extract compiled shaders from an RPK archive (e.g. `Resources\System.psp`).
//!
//! Build: cargo build --release --bin extract_shaders
//! Usage: extract_shaders <archive.rpk|psp> <out_dir>
//!
//! `System.psp` is an RPK container holding 149 shaders, including the
//! vertex-lighting family (`VS\DefaultVL.fva`, `VS\ReflectiveVL.fva`).
use std::path::Path;
use treovl_core::engine::assets::shader::{ShaderType, extract_shaders_from_archive};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 3 {
        eprintln!("usage: extract_shaders <archive.rpk|psp> <out_dir>");
        std::process::exit(2);
    }
    let data = std::fs::read(&args[1]).expect("read archive");
    let out = Path::new(&args[2]);
    std::fs::create_dir_all(out).expect("create out dir");
    let shaders = extract_shaders_from_archive(&data);
    for (count, shader) in shaders.iter().enumerate() {
        let tag = match shader.kind {
            ShaderType::VertexDXBC => "vs",
            ShaderType::PixelDXBC => "ps",
            ShaderType::InternalHLSL => "hlsl",
        };
        let safe: String = shader
            .name
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '.' || c == '_' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let path = out.join(format!("{:04}_{}_{}.bin", count, tag, safe));
        let _ = std::fs::write(&path, &shader.bytes);
        if count < 12 {
            println!(
                "{:?} {:32} {} bytes -> {}",
                shader.kind,
                shader.name,
                shader.bytes.len(),
                path.display()
            );
        }
    }
    println!("extracted {} shaders to {}", shaders.len(), out.display());
}
