//! Editable FaceFX graph authoring tool (property editor + Compile port).
//!
//! Build: cargo build --release -p treovl-facefx --bin fxgraph_author
//!
//! Usage:
//!   fxgraph_author decompile <graph.fxe|fxa> <out.json>
//!   fxgraph_author compile   <in.json> <template.fxe> <out.fxe>
//!   fxgraph_author list      <in.json>
//!   fxgraph_author set-link  <in.json> <out.json> <node> <link> <source> <fn> [params...]
//!   fxgraph_author add-node  <in.json> <out.json> <name> <class>
//!   fxgraph_author remove-node <in.json> <out.json> <name>
//!   fxgraph_author validate  <in.json>
//!
//! Link function names: null linear quadratic cubic sqrt negate inverse
//!   oneclamp constant corrective clampedlinear
use treovl_facefx::facefx_graph_eval::{
    parse_compiled_face_graph, patch_node_array,
};
use treovl_facefx::facefx_sdk::editable::{
    EditableFaceGraph, LinkFn, NodeClass, compile, decompile, from_json, to_json,
};
fn load_json(p: &str) -> EditableFaceGraph {
    from_json(&std::fs::read_to_string(p).expect("read JSON")).expect("parse JSON")
}
fn save_json(p: &str, g: &EditableFaceGraph) {
    std::fs::write(p, to_json(g).expect("serialize JSON")).expect("write JSON");
}
fn parse_class(s: &str) -> NodeClass {
    match s.to_ascii_lowercase().as_str() {
        "combiner" => NodeClass::Combiner,
        "delta" => NodeClass::Delta,
        "currenttime" | "time" => NodeClass::CurrentTime,
        "generictarget" | "target" => NodeClass::GenericTarget,
        "bonepose" | "bone" => NodeClass::BonePose,
        "morphtarget" | "morph" => NodeClass::MorphTarget,
        "material" | "materialparameter" => NodeClass::MaterialParameter,
        _ => panic!("unknown class: {s}"),
    }
}
fn parse_fn(s: &str) -> LinkFn {
    match s.to_ascii_lowercase().as_str() {
        "null" => LinkFn::Null,
        "linear" => LinkFn::Linear,
        "quadratic" => LinkFn::Quadratic,
        "cubic" => LinkFn::Cubic,
        "sqrt" => LinkFn::Sqrt,
        "negate" => LinkFn::Negate,
        "inverse" => LinkFn::Inverse,
        "oneclamp" => LinkFn::OneClamp,
        "constant" => LinkFn::Constant,
        "corrective" => LinkFn::Corrective,
        "clampedlinear" => LinkFn::ClampedLinear,
        _ => panic!("unknown link fn: {s}"),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!("usage: fxgraph_author <command> [args]  (see --help source)");
        std::process::exit(2);
    }
    let cmd = args[1].as_str();
    match cmd {
        "decompile" if args.len() == 4 => {
            let data = std::fs::read(&args[2]).expect("read graph");
            let graph = parse_compiled_face_graph(&data).expect("parse compiled graph");
            let editable = decompile(&graph);
            save_json(&args[3], &editable);
            println!("decompiled {} nodes -> {}", editable.nodes.len(), args[3]);
        }
        "compile" if args.len() == 5 => {
            let editable = load_json(&args[2]);
            let mut compiled = compile(&editable).expect("compile");
            let template = std::fs::read(&args[3]).expect("read template FXE");
            // `compile()` produces a standalone graph with zero offsets; copy
            // the node-array range from the template so the patch replaces it
            // in place instead of prepending.
            let original = parse_compiled_face_graph(&template).expect("parse template");
            compiled.array_offset = original.array_offset;
            compiled.array_end = original.array_end;
            let patched = patch_node_array(&template, &compiled).expect("patch node array");
            std::fs::write(&args[4], patched).expect("write output");
            println!("compiled {} nodes -> {}", compiled.nodes.len(), args[4]);
        }
        "list" if args.len() == 3 => {
            let g = load_json(&args[2]);
            println!("name_table={} nodes={}", g.name_table.len(), g.nodes.len());
            for (i, n) in g.nodes.iter().enumerate() {
                println!(
                    "[{:3}] {:28} {:<18} min={} max={} links={:?}",
                    i,
                    n.name,
                    n.class.class_name(),
                    n.min,
                    n.max,
                    n.links
                        .iter()
                        .map(|l| (l.source.clone(), l.link_fn.id()))
                        .collect::<Vec<_>>()
                );
            }
        }
        "set-link" if args.len() >= 8 => {
            let mut g = load_json(&args[2]);
            let node: usize = args[4].parse().expect("node");
            let link: usize = args[5].parse().expect("link");
            {
                let nd = g.nodes.get_mut(node).expect("node not found");
                let l = nd.links.get_mut(link).expect("link not found");
                l.source = args[6].clone();
                l.link_fn = parse_fn(&args[7]);
                l.params = args[8..]
                    .iter()
                    .map(|s| s.parse().expect("param"))
                    .collect();
            }
            save_json(&args[3], &g);
            println!(
                "set node {node} link {link} -> {} {:?}",
                args[6],
                parse_fn(&args[7])
            );
        }
        "add-node" if args.len() == 6 => {
            let mut g = load_json(&args[2]);
            g.nodes.push(
                treovl_facefx::facefx_sdk::editable::EditableNode::new(
                    args[4].clone(),
                    parse_class(&args[5]),
                ),
            );
            save_json(&args[3], &g);
            println!("added node {}", args[4]);
        }
        "remove-node" if args.len() == 5 => {
            let mut g = load_json(&args[2]);
            let before = g.nodes.len();
            g.nodes.retain(|n| n.name != args[4]);
            println!("removed {} node(s)", before - g.nodes.len());
            save_json(&args[3], &g);
        }
        "validate" if args.len() == 3 => {
            let g = load_json(&args[2]);
            match compile(&g) {
                Ok(c) => println!("valid: {} nodes compile OK", c.nodes.len()),
                Err(e) => {
                    eprintln!("invalid: {e}");
                    std::process::exit(3);
                }
            }
        }
        _ => {
            eprintln!("unknown command or wrong argument count: {cmd}");
            std::process::exit(2);
        }
    }
}
