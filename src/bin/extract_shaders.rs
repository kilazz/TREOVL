//! Extract compiled shaders from an RPK archive (e.g. `Resources\System.psp`).
//!
//! Build: cargo build --release --bin extract_shaders
//! Usage: extract_shaders <archive.rpk|psp> <out_dir>
//!
//! `System.psp` is an RPK container holding 149 shaders, including the
//! vertex-lighting family (`VS\DefaultVL.fva`, `VS\ReflectiveVL.fva`) whose
//! constant buffers are the subject of the FaceFX/VL investigation.
use std::path::Path;
use treovl_core::engine::assets::shader::{ShaderType, export_shader};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 3 {
        eprintln!("usage: extract_shaders <archive.rpk|psp> <out_dir>");
        std::process::exit(2);
    }
    let data = std::fs::read(&args[1]).expect("read archive");
    let out = Path::new(&args[2]);
    std::fs::create_dir_all(out).expect("create out dir");
    let mut count = 0;
    // Shader containers are nested inside RPK chunks, so raw-scan for the
    // three shader type IDs and try export_shader at each occurrence.
    let mut hits = Vec::new();
    for id in [0x00410002u32, 0x00410003, 0x004100BB] {
        let pat = id.to_le_bytes();
        let mut pos = 0usize;
        while let Some(rel) = data[pos..].windows(4).position(|w| w == pat) {
            let off = pos + rel;
            pos = off + 4;
            hits.push(off);
        }
    }
    hits.sort_unstable();
    for off in hits {
        let Ok((bytes, kind, name)) = export_shader(&data[off..]) else {
            continue;
        };
        let tag = match kind {
            ShaderType::VertexDXBC => "vs",
            ShaderType::PixelDXBC => "ps",
            ShaderType::InternalHLSL => "hlsl",
        };
        let safe: String = name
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
        let _ = std::fs::write(&path, &bytes);
        if count < 12 {
            println!(
                "{:?} {:32} {} bytes -> {}",
                kind,
                name,
                bytes.len(),
                path.display()
            );
        }
        count += 1;
    }
    println!("extracted {} shaders to {}", count, out.display());
}
