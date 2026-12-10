//! Edit a compiled FaceFX graph directly in an FXE, without the runtime.
//!
//! Build: cargo build --release -p treovl-facefx --bin fxgraph_edit
//!
//! Usage:
//!   fxgraph_edit <in.fxe> <out.fxe> <command> [args]
//!
//! Commands:
//!   retarget <node> <old_src> <new_src>       change a link's source node
//!   add-link <node> <src> <type> [params...]  add a link (type 0..10)
//!   remove-link <node> <link_index>           remove a link from a node
//!   add-node <kind> <name_idx> <a> <b> <c> <d> [flags]   append a node
//!   remove-node <index>                       remove an unreferenced node; shift higher sources
//!   clamp <node> <min|max> <value>            set clamp (preserves reciprocal)
//!   list                                      list nodes and their links
//!   validate                                  check invariants only
//!   add-name <name>                           append a new name to the FXE name table
//!
//! Graph edits patch node array; other bytes are preserved. `add-name` inserts a name.
use treovl_facefx::facefx_graph_eval::{
    add_fxe_name, add_link, add_node, find_node_by_name, kind_name, parse_compiled_face_graph,
    patch_node_array, remove_link, remove_node, retarget_node_links, set_node_clamp,
    validate_graph,
};

fn usage() -> ! {
    eprintln!("usage: fxgraph_edit <in.fxe> <out.fxe> <command> [args]");
    eprintln!(
        "commands: retarget | add-link | remove-link | add-node | remove-node | clamp | list | validate | add-name"
    );
    std::process::exit(2);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 4 {
        usage();
    }
    let input = &args[1];
    let output = &args[2];
    let cmd = args[3].as_str();
    let rest = &args[4..];

    // `add-name` only touches the FXE name table; no graph parse needed.
    if cmd == "add-name" {
        if rest.len() != 1 {
            eprintln!("usage: fxgraph_edit <in.fxe> <out.fxe> add-name <new_name>");
            std::process::exit(2);
        }
        let data = std::fs::read(input).expect("read input FXE");
        let Some((out, idx)) = add_fxe_name(&data, &rest[0]) else {
            eprintln!("failed to add name (invalid name or name table not found)");
            std::process::exit(1);
        };
        std::fs::write(output, out).expect("write output FXE");
        println!("added name {:?} at index {} -> {}", rest[0], idx, output);
        return;
    }

    let data = std::fs::read(input).expect("read input FXE");
    let mut graph = parse_compiled_face_graph(&data).expect("parse compiled graph");
    println!(
        "nodes={} array=[{:#x}..{:#x}] names={}",
        graph.nodes.len(),
        graph.array_offset,
        graph.array_end,
        graph.names.len()
    );

    match cmd {
        "retarget" if rest.len() == 3 => {
            let node: usize = rest[0].parse().expect("node");
            let old_src: u32 = rest[1].parse().expect("old src");
            let new_src: u32 = rest[2].parse().expect("new src");
            let changed = retarget_node_links(&mut graph, node, old_src, new_src);
            println!("retarget node {node}: {old_src} -> {new_src} ({changed} links)");
            if changed == 0 {
                eprintln!("no links changed");
                std::process::exit(1);
            }
        }
        "add-link" if rest.len() >= 3 => {
            let node: usize = rest[0].parse().expect("node");
            let src: u32 = rest[1].parse().expect("src");
            let ty: u32 = rest[2].parse().expect("type");
            let params: Vec<f32> = rest[3..]
                .iter()
                .map(|s| s.parse().expect("param"))
                .collect();
            let idx = add_link(&mut graph, node, src, ty, params).expect("node index out of range");
            println!("added link {idx} to node {node} (src={src} type={ty})");
        }
        "remove-link" if rest.len() == 2 => {
            let node: usize = rest[0].parse().expect("node");
            let link: usize = rest[1].parse().expect("link index");
            let removed = remove_link(&mut graph, node, link).expect("node/link not found");
            println!(
                "removed link {link} from node {node}: src={} type={}",
                removed.src, removed.link_type
            );
        }
        "add-node" if rest.len() >= 6 => {
            let kind: u32 = rest[0].parse().expect("kind");
            let name_idx: u32 = rest[1].parse().expect("name_idx");
            let floats: [f32; 4] = [
                rest[2].parse().expect("a"),
                rest[3].parse().expect("b"),
                rest[4].parse().expect("c"),
                rest[5].parse().expect("d"),
            ];
            let flags: u32 = rest.get(6).map(|s| s.parse().expect("flags")).unwrap_or(0);
            let idx = add_node(&mut graph, kind, name_idx, floats, flags);
            println!(
                "added node {idx} kind={} ({}) name_idx={}",
                kind,
                kind_name(kind),
                name_idx
            );
        }
        "remove-node" if rest.len() == 1 => {
            let index: usize = rest[0].parse().expect("node index");
            let removed = remove_node(&mut graph, index).expect("node not found");
            println!(
                "removed node {index} kind={} ({}) name_idx={}",
                removed.kind,
                kind_name(removed.kind),
                removed.name_idx
            );
        }
        "clamp" if rest.len() == 3 => {
            let node: usize = rest[0].parse().expect("node");
            let which = rest[1].as_str();
            let value: f32 = rest[2].parse().expect("value");
            let is_min = match which {
                "min" => true,
                "max" => false,
                _ => usage(),
            };
            if !set_node_clamp(&mut graph, node, value, is_min) {
                eprintln!("node not found");
                std::process::exit(1);
            }
            println!(
                "node {node} {which}={value} (floats={:?})",
                graph.nodes[node].floats
            );
        }
        "list" => {
            for (i, n) in graph.nodes.iter().enumerate() {
                let name = graph
                    .names
                    .get(n.name_idx as usize)
                    .map(String::as_str)
                    .unwrap_or("?");
                println!(
                    "{:3} {:20} kind={} ({}) floats={:?} links={:?}",
                    i,
                    name,
                    n.kind,
                    kind_name(n.kind),
                    n.floats,
                    n.links
                        .iter()
                        .map(|l| (l.src, l.link_type, l.params.clone()))
                        .collect::<Vec<_>>()
                );
            }
            if let Some(idx) = rest.first()
                && let Some(n) = find_node_by_name(&graph, idx)
            {
                println!("find {idx:?} -> node {n}");
            }
            return; // no output file
        }
        "validate" => {
            // validation below, no output file
        }
        _ => usage(),
    }

    let violations = validate_graph(&graph);
    if !violations.is_empty() {
        eprintln!("validation failed ({} violations):", violations.len());
        for v in violations.iter().take(20) {
            eprintln!("  {v}");
        }
        std::process::exit(3);
    }
    println!("validation: OK ({} nodes)", graph.nodes.len());

    if cmd == "validate" {
        return;
    }
    let patched = patch_node_array(&data, &graph).expect("patch node array");
    std::fs::write(output, patched).expect("write output FXE");
    println!("wrote {output}");
}
