//! Dump the semantic channels (morph targets, phonemes/visemes, material
//! params) of a compiled FaceFX graph. No FaceFXDLL needed.
//!
//! Build: cargo build --release -p treovl-facefx --bin facefx_semantics
//! Usage: facefx_semantics <graph.fxe|graph.fxa>
use treovl_facefx::facefx_graph_eval::parse_compiled_face_graph;
use treovl_facefx::facefx_semantics::SemanticGraph;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 2 {
        eprintln!("usage: facefx_semantics <graph.fxe|graph.fxa>");
        std::process::exit(2);
    }
    let data = std::fs::read(&args[1]).expect("read graph");
    let graph = parse_compiled_face_graph(&data).expect("parse compiled graph");
    let semantic = SemanticGraph::from_graph(&graph);

    println!(
        "nodes={} morph_targets={} phonemes={} material_params={} morph_nodes={}",
        semantic.nodes.len(),
        semantic.morph_targets.len(),
        semantic.phonemes.len(),
        semantic.material_params.len(),
        semantic.morph_nodes.len()
    );

    for role in [
        "morph_target",
        "phoneme",
        "material_parameter",
        "morph_node",
    ] {
        let items: Vec<&_> = semantic
            .nodes
            .iter()
            .filter(|n| n.semantic.as_str() == role)
            .collect();
        if !items.is_empty() {
            println!("--- {role} ({}):", items.len());
            for n in items {
                println!("  [{:3}] {}", n.node_index, n.name);
            }
        }
    }
}
