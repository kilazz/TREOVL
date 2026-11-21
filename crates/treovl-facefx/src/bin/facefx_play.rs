//! FaceFX playback demo: state machine + blending + bone poses, no DLL.
//!
//! Build: cargo build --release -p treovl-facefx --bin facefx_play
//! Usage:
//!   facefx_play <animation_set.fxe> <face_graph.fxe|fxa> <clip> [steps]
use treovl_facefx::facefx_archive::parse_facefx_name_table;
use treovl_facefx::facefx_graph_eval::{
    parse_anim_clips, parse_bone_modifiers, parse_compiled_face_graph,
};
use treovl_facefx::facefx_sdk::runtime::{FxActorInstance, FxAnimSet};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 4 {
        eprintln!("usage: facefx_play <animation_set.fxe> <face_graph.fxe|fxa> <clip> [steps]");
        std::process::exit(2);
    }
    let steps: usize = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(5);

    let anim_data = std::fs::read(&args[1]).expect("read animation set");
    let (names, _) = parse_facefx_name_table(&anim_data).expect("name table");
    let clips = parse_anim_clips(&anim_data, &names);
    let clip = clips
        .iter()
        .find(|c| c.name == args[3])
        .unwrap_or_else(|| panic!("clip {:?} not found ({} clips)", args[3], clips.len()));

    let graph_data = std::fs::read(&args[2]).expect("read face graph");
    let graph = parse_compiled_face_graph(&graph_data).expect("parse graph");
    let modifiers = parse_bone_modifiers(&graph_data, graph.names.len() as u32);
    let set = FxAnimSet::new(vec![clip.clone()]);

    let mut actor = FxActorInstance::new(graph, set, modifiers);
    assert!(actor.play(&args[3]), "play failed");
    println!(
        "playing {:?} ({} curves), {} modifiers",
        clip.name,
        clip.curves.len(),
        actor.modifiers.len()
    );
    for _step in 0..steps {
        actor.update(0.2);
        let values = actor.evaluate();
        let poses = actor.bone_poses(&values);
        let sample: Vec<_> = values
            .iter()
            .filter(|(_, v)| v.abs() > 1e-4)
            .take(4)
            .collect();
        println!(
            "t={:.1}s values_active={} poses={} sample={:?}",
            actor.time(),
            sample.len(),
            poses.len(),
            sample
        );
    }
}
