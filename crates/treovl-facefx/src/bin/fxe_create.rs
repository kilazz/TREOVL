//! Create a brand-new animation-set FXE from scratch (no template, no DLL).
//!
//! Build: cargo build --release -p treovl-facefx --bin fxe_create
//! Usage:
//!   fxe_create <output.fxe> [app] [project]
//!
//! Writes a minimal v1720 FACE archive: header + 7-class registry + name table
//! (four built-in example names) + one FxAnimSet with one clip containing two
//! curves (three + two keyframes). Use library API `write_animation_fxe`
//! directly to supply your own names/keyframes.
use treovl_facefx::facefx_container::{FxAnim, FxKeyframe, write_animation_fxe};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("usage: fxe_create <output.fxe> [app] [project]");
        std::process::exit(2);
    }
    let output = &args[1];
    let app = args.get(2).map(String::as_str).unwrap_or("Triumph Studios");
    let project = args.get(3).map(String::as_str).unwrap_or("Overlord II");

    let names: Vec<String> = vec![
        "NewActor".into(),
        "my_clip".into(),
        "Jaw".into(),
        "Eyebrow_Inner_L".into(),
    ];
    let anims = vec![FxAnim {
        name_idx: 1, // "my_clip"
        curves: vec![
            (
                2,
                vec![
                    FxKeyframe {
                        time: 0.0,
                        value: 0.0,
                        in_tan: 0.0,
                        out_tan: 0.0,
                    },
                    FxKeyframe {
                        time: 0.5,
                        value: 1.0,
                        in_tan: 0.0,
                        out_tan: 0.0,
                    },
                    FxKeyframe {
                        time: 1.0,
                        value: 0.0,
                        in_tan: 0.0,
                        out_tan: 0.0,
                    },
                ],
            ),
            (
                3,
                vec![
                    FxKeyframe {
                        time: 0.0,
                        value: 0.2,
                        in_tan: 0.0,
                        out_tan: 0.0,
                    },
                    FxKeyframe {
                        time: 1.0,
                        value: 0.8,
                        in_tan: 0.0,
                        out_tan: 0.0,
                    },
                ],
            ),
        ],
    }];

    let bytes = write_animation_fxe(1720, app, project, &names, 1, 0, &anims);
    std::fs::write(output, &bytes).expect("write FXE");
    println!(
        "wrote {output}: {} bytes, {} names, {} anim(s)",
        bytes.len(),
        names.len(),
        anims.len()
    );
}
