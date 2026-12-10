//! Extract every embedded FACE archive from a `.prp` (or any binary) file.
//!
//! Build: cargo build --release -p treovl-facefx --bin facefx_blobs
//! Usage:
//!   facefx_blobs <input.prp> <out_dir>
//!
//! Finds each `FACE` magic followed by a valid version (1700 / 1720) and
//! writes one `<stem>_blob_NNN_vVER.fxe` per archive. A signature scan of all
//! 223 O2 `.prp` files found 19 files with 57 blobs total (2-7 per file).
use std::path::Path;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 3 {
        eprintln!("usage: facefx_blobs <input.prp> <out_dir>");
        std::process::exit(2);
    }
    let data = std::fs::read(&args[1]).expect("read input");
    let out_dir = Path::new(&args[2]);
    std::fs::create_dir_all(out_dir).expect("create out dir");

    let mut positions = Vec::new();
    let mut search = 0usize;
    while search + 4 <= data.len() {
        let Some(rel) = data[search..].windows(4).position(|w| w == b"FACE") else {
            break;
        };
        let i = search + rel;
        search = i + 4;
        if i + 8 <= data.len() {
            let ver = u32::from_le_bytes(data[i + 4..i + 8].try_into().unwrap());
            if ver == 1700 || ver == 1720 {
                positions.push((i, ver));
            }
        }
    }

    let stem = Path::new(&args[1])
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("blobs");
    for (n, &(start, ver)) in positions.iter().enumerate() {
        let end = positions.get(n + 1).map(|x| x.0).unwrap_or(data.len());
        let name = out_dir.join(format!("{}_blob_{:03}_v{}.fxe", stem, n, ver));
        std::fs::write(&name, &data[start..end]).expect("write blob");
        println!(
            "{} @ {:#x}..{:#x} ({} bytes)",
            name.display(),
            start,
            end,
            end - start
        );
    }
    println!(
        "extracted {} FACE blob(s) from {}",
        positions.len(),
        args[1]
    );
}
