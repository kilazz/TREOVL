use TREOVL::engine::assets::media::facefx_archive::{
    FaceFxGraphRecordKind, find_facefx_graph_start, parse_facefx_curve_palette,
    parse_facefx_graph_node_records, parse_facefx_link_functions, parse_facefx_name_table,
    parse_facefx_named_curves,
};

fn main() {
    let path = std::env::args()
        .nth(1)
        .expect("usage: dump_facefx <file.fxe>");
    let data = std::fs::read(&path).expect("read fxe");
    let (names, off) = parse_facefx_name_table(&data).unwrap_or_default();
    println!(
        "file={} len={} names={} name_table_off={}",
        path,
        data.len(),
        names.len(),
        off
    );
    if let Some((start, recs)) = find_facefx_graph_start(&data, names.len(), 8) {
        println!("graph stream start={:#x} records={}", start, recs.len());
        let contributions: Vec<_> = recs
            .iter()
            .filter(|r| matches!(r.kind, FaceFxGraphRecordKind::Contribution))
            .collect();
        println!("contributions={}", contributions.len());
        for r in recs.iter().take(30) {
            println!(
                "  rec @{:#x} kind={:?} first={} second={} values=[{}, {}, {}, {}]",
                r.offset,
                r.kind,
                r.first,
                r.second,
                r.values[0],
                r.values[1],
                r.values[2],
                r.values[3]
            );
        }
        let nodes = parse_facefx_graph_node_records(&data, start, 24);
        println!("node records={}", nodes.len());
        for n in nodes.iter().take(24) {
            println!(
                "  node @{:#x} id={} name_values={:?} floats=[{:.4}, {:.4}, {:.4}, {:.4}] link14={} link20={}",
                n.offset,
                n.id,
                n.name_values,
                n.floats[0],
                n.floats[1],
                n.floats[2],
                n.floats[3],
                n.link14.len(),
                n.link20_count
            );
            for l in n.link14.iter().take(4) {
                println!(
                    "    link14 first={} second={} name_values={:?}",
                    l.first, l.second, l.name_values
                );
            }
        }
    } else {
        println!("no graph stream found");
    }
    if let Some((palette, curves_off)) = parse_facefx_curve_palette(&data, off) {
        println!("palette: {:?} curves_off={}", palette, curves_off);
        let curves = parse_facefx_named_curves(&data, &names, &palette, curves_off);
        println!("named curves={}", curves.len());
        for (i, c) in curves.iter().enumerate().take(30) {
            println!("  curve[{}] = {}", i, c.name);
        }
    } else {
        println!("no curve palette");
    }
    let lfs = parse_facefx_link_functions(&data);
    println!("link functions={}", lfs.len());
    for f in lfs.iter().take(20) {
        println!(
            "  lf @{:#x} name={} values={:?}",
            f.offset, f.name, f.values
        );
    }
}
