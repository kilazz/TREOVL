//! Mass validation of every shipped FaceFX file + semantic-channel census.
//!
//! Build: cargo build --release -p treovl-facefx --bin facefx_validate
//! Usage: facefx_validate [resources_dir]
//!
//! For every face graph (.fxa / *_face.fxe) checks decompile → compile →
//! serialize byte-exactness. For every animation-set .fxe checks full
//! structured parse → reserialize byte-exactness. Also counts semantic
//! channels (morph targets / phonemes / material params) across all graphs.
use treovl_facefx::facefx_archive::{
    parse_clip_segments, parse_facefx_name_table,
};
use treovl_facefx::facefx_container::{
    FxAnim, FxKeyframe, minimal_animation_classes, write_animation_fxe, write_facefx_container,
};
use treovl_facefx::facefx_graph_eval::{
    parse_compiled_face_graph, serialize_node_array,
};
use treovl_facefx::facefx_sdk::editable::{compile, decompile};
use treovl_facefx::facefx_sdk::lipsync::{
    PhonemeEvent, VisemeMap, build_viseme_curves,
};
use treovl_facefx::facefx_semantics::SemanticGraph;

fn main() {
    let dir = std::env::args().nth(1).unwrap_or_else(|| {
        r"E:\Games\SteamLibrary\steamapps\common\Overlord II\Resources\FaceFX".into()
    });
    let entries = match std::fs::read_dir(&dir) {
        Ok(e) => e,
        Err(e) => {
            eprintln!("cannot read {dir}: {e}");
            std::process::exit(2);
        }
    };

    let mut graphs = 0usize;
    let mut graph_fail = Vec::new();
    let mut sets = 0usize;
    let mut set_fail = Vec::new();
    let mut morph_total = 0usize;
    let mut phoneme_total = 0usize;
    let mut material_total = 0usize;
    let mut viseme_curves = 0usize;

    for entry in entries.flatten() {
        let path = entry.path();
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();
        let Ok(data) = std::fs::read(&path) else {
            continue;
        };
        if data.len() < 8 || &data[..4] != b"FACE" {
            continue;
        }

        let is_graph = name.ends_with(".fxa") || (name.ends_with(".fxe") && name.contains("_face"));
        if is_graph {
            let Some(original) = parse_compiled_face_graph(&data) else {
                graph_fail.push(format!("{name}: parse failed"));
                continue;
            };
            let semantic = SemanticGraph::from_graph(&original);
            morph_total += semantic.morph_targets.len();
            phoneme_total += semantic.phonemes.len();
            material_total += semantic.material_params.len();
            // Drive one viseme curve per phoneme to prove the lip-sync path.
            let events: Vec<PhonemeEvent> = semantic
                .phonemes
                .iter()
                .filter_map(|&i| {
                    semantic.nodes.get(i).map(|n| PhonemeEvent {
                        label: n.name.clone(),
                        time: 0.0,
                        duration: 0.2,
                    })
                })
                .collect();
            viseme_curves +=
                build_viseme_curves(&events, 1.0, &VisemeMap::default(), 0.02, 0.02).len();

            let Ok(rebuilt) = compile(&decompile(&original)) else {
                graph_fail.push(format!("{name}: compile failed"));
                continue;
            };
            if serialize_node_array(&original) != serialize_node_array(&rebuilt) {
                graph_fail.push(format!("{name}: node array differs"));
            }
            graphs += 1;
        } else if name.ends_with(".fxe") {
            let ver = u32::from_le_bytes(data[4..8].try_into().unwrap());
            if ver != 1700 && ver != 1720 {
                continue;
            }
            let Some((names, _)) = parse_facefx_name_table(&data) else {
                continue;
            };
            let clips = parse_clip_segments(&data, names.len());
            if clips.is_empty() {
                continue;
            }
            let u32at = |o: usize| u32::from_le_bytes(data[o..o + 4].try_into().unwrap());
            let prefix = write_facefx_container(
                ver,
                "Triumph Studios",
                "Overlord II",
                &minimal_animation_classes(),
                &names,
            );
            let mut anims = Vec::new();
            for c in &clips {
                let mut curves = Vec::new();
                for (ci, &name_idx) in c.curve_name_indices.iter().enumerate() {
                    let count = c.per_curve_counts[ci] as usize;
                    let base =
                        c.keys_off + c.per_curve_counts[..ci].iter().sum::<u32>() as usize * 16;
                    let keys = (0..count)
                        .map(|k| {
                            let o = base + k * 16;
                            FxKeyframe {
                                time: f32::from_le_bytes(data[o..o + 4].try_into().unwrap()),
                                value: f32::from_le_bytes(data[o + 4..o + 8].try_into().unwrap()),
                                in_tan: f32::from_le_bytes(data[o + 8..o + 12].try_into().unwrap()),
                                out_tan: f32::from_le_bytes(
                                    data[o + 12..o + 16].try_into().unwrap(),
                                ),
                            }
                        })
                        .collect();
                    curves.push((name_idx, keys));
                }
                anims.push(FxAnim {
                    name_idx: c.name_idx,
                    curves,
                });
            }
            let rebuilt = write_animation_fxe(
                ver,
                "Triumph Studios",
                "Overlord II",
                &names,
                u32at(prefix.len()),
                u32at(prefix.len() + 4),
                &anims,
            );
            if rebuilt.as_slice() != data.as_slice() {
                set_fail.push(format!("{name}: differs ({} clips)", clips.len()));
            }
            sets += 1;
        }
    }

    println!("graphs:   {graphs:3} checked, {} failed", graph_fail.len());
    println!("anim sets:{sets:3} checked, {} failed", set_fail.len());
    println!("semantic channels across all graphs:");
    println!("  morph targets : {morph_total}");
    println!("  phonemes      : {phoneme_total}");
    println!("  material params: {material_total}  <-- zero => no renderer material wiring needed");
    println!("  viseme curves generated from phonemes: {viseme_curves}");
    for f in graph_fail.iter().chain(set_fail.iter()) {
        println!("FAIL {f}");
    }
    if !graph_fail.is_empty() || !set_fail.is_empty() {
        std::process::exit(1);
    }
}
