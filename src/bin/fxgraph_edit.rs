//! Edit a compiled FaceFX graph (node links) directly in an FXE, without the runtime.
//!
//! Build: cargo build --release --bin fxgraph_edit
//! Usage:
//!   fxgraph_edit <input.fxe> <output.fxe> --retarget <node> <old_src> <new_src>
//!
//! The node array is patched in place; every other byte of the FXE is preserved.
use treovl_core::engine::assets::media::facefx_graph_eval::{
    parse_compiled_face_graph, patch_node_array, retarget_node_links, validate_graph,
};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 7 || args[3] != "--retarget" {
        eprintln!("usage: fxgraph_edit <in.fxe> <out.fxe> --retarget <node> <old_src> <new_src>");
        std::process::exit(2);
    }
    let input = &args[1];
    let output = &args[2];
    let node: usize = args[4].parse().expect("node index");
    let old_src: u32 = args[5].parse().expect("old src");
    let new_src: u32 = args[6].parse().expect("new src");

    let data = std::fs::read(input).expect("read input FXE");
    let mut graph = parse_compiled_face_graph(&data).expect("parse compiled graph");
    println!("nodes={} array=[{:#x}..{:#x}]", graph.nodes.len(), graph.array_offset, graph.array_end);
    let changed = retarget_node_links(&mut graph, node, old_src, new_src);
    println!("retarget node {node}: {old_src} -> {new_src} ({changed} links)");
    if changed == 0 {
        eprintln!("no links changed");
        std::process::exit(1);
    }
    let violations = validate_graph(&graph);
    if !violations.is_empty() {
        eprintln!("validation failed:");
        for v in &violations { eprintln!("  {v}"); }
        std::process::exit(3);
    }
    println!("validation: OK ({} nodes)", graph.nodes.len());
    let patched = patch_node_array(&data, &graph).expect("patch node array");
    std::fs::write(output, patched).expect("write output FXE");
    println!("wrote {output}");
}
