//! One-time face-rig rest calibration from shipped DLL dumps (no DLL loaded).
//!
//! Build: cargo build --release -p treovl-facefx --bin facefx_calibrate
//! Usage:
//!   facefx_calibrate <dll_dir> <facefx_dir> [out_name]
//!
//! Reads every `*.facefx.json` in `<dll_dir>`, converts the `bones` rest
//! positions from Z-up to Y-up and writes them as `<out_name>.facebones.json`
//! into `<facefx_dir>` (default name: `dll_calibration`). The dump generator
//! merges all `*.facebones.json` sidecars, so the four face-only bones that are
//! absent from every static PRP/objects bone list finally get real rest data.
//! This is ground truth captured once — FaceFXDLL is never loaded at runtime.
use std::path::Path;
use treovl_facefx::face_rest::calibrate_from_dll_dumps;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!("usage: facefx_calibrate <dll_dir> <facefx_dir> [out_name]");
        std::process::exit(2);
    }
    let bones = calibrate_from_dll_dumps(Path::new(&args[1]));
    if bones.is_empty() {
        eprintln!("no DLL dumps with bones found in {}", args[1]);
        std::process::exit(1);
    }
    let name = args.get(3).map(String::as_str).unwrap_or("dll_calibration");
    let out = Path::new(&args[2]).join(format!("{name}.facebones.json"));
    std::fs::write(
        &out,
        serde_json::to_string_pretty(&bones).expect("serialize"),
    )
    .expect("write sidecar");
    println!(
        "calibrated {} bones from {} -> {}",
        bones.len(),
        args[1],
        out.display()
    );
    for n in [
        "Back_High_Attach",
        "Head25",
        "Lips_Lower_C3",
        "_K_Eye_L_END1",
    ] {
        if let Some(b) = bones.iter().find(|b| b.name == n) {
            println!("  {n:20} {:?}", b.translation);
        }
    }
}
