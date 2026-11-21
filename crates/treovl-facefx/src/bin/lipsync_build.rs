//! Build viseme curves from timed phoneme events (JSON → JSON).
//!
//! Build: cargo build --release -p treovl-facefx --bin lipsync_build
//! Usage:
//!   lipsync_build <events.json> <out.json> [end_time]
//!
//! events.json: [{"label":"S","time":0.1,"duration":0.4}, ...]
use treovl_facefx::facefx_sdk::lipsync::{
    PhonemeEvent, VisemeMap, build_viseme_curves,
};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!("usage: lipsync_build <events.json> <out.json> [end_time]");
        std::process::exit(2);
    }
    let events: Vec<PhonemeEvent> =
        serde_json::from_str(&std::fs::read_to_string(&args[1]).expect("read events"))
            .expect("parse events JSON");
    let end_time: f32 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or_else(|| {
        events
            .iter()
            .map(|e| e.time + e.duration)
            .fold(1.0f32, f32::max)
    });
    let curves = build_viseme_curves(&events, end_time, &VisemeMap::default(), 0.04, 0.04);
    std::fs::write(
        &args[2],
        serde_json::to_string_pretty(&curves).expect("serialize"),
    )
    .expect("write output");
    println!(
        "built {} viseme curves from {} phoneme events -> {}",
        curves.len(),
        events.len(),
        args[2]
    );
}
