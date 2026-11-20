use TREOVL::engine::assets::media::facefx_archive::{
    find_facefx_graph_start, parse_facefx_curve_palette, parse_facefx_link_functions,
    parse_facefx_name_table, parse_facefx_named_curves,
};

fn main() {
    let path = std::env::args().nth(1).expect("usage: dump_facefx <file.fxe>");
    let data = std::fs::read(&path).expect("read fxe");
    let (names, off) = parse_facefx_name_table(&data).unwrap_or_default();
    println!("file={} len={} names={} name_table_off={}", path, data.len(), names.len(), off);
    if let Some((start, recs)) = find_facefx_graph_start(&data, names.len(), 8) {
        println!("graph stream start={:#x} records={}", start, recs.len());
        for r in recs.iter().take(40) {
            println!("  rec @{:#x} kind={:?} first={} second={} values={:?}", r.offset, r.kind, r.first, r.second, r.values);
        }
    } else {
        println!("no graph stream found");
    }
    let Some((palette, curves_off)) = parse_facefx_curve_palette(&data, off) else {
        println!("no curve palette");
        return;
    };
    println!("palette: {:?} curves_off={}", palette, curves_off);
    let curves = parse_facefx_named_curves(&data, &names, &palette, curves_off);
    println!("named curves={}", curves.len());
    for (i, c) in curves.iter().enumerate().take(140) {
        println!("  curve[{}] = {}", i, c.name);
    }
    let lfs = parse_facefx_link_functions(&data);
    println!("link functions={}", lfs.len());
    for f in lfs.iter().take(20) {
        println!("  lf @{:#x} name={} values={:?}", f.offset, f.name, f.values);
    }
    println!("--- candidate name-table indices (contribution types from docs) ---");
    for idx in [99usize, 95, 94, 79, 31, 15, 28, 6, 7, 14, 40] {
        if let Some(n) = names.get(idx) {
            println!("  names[{}] = {}", idx, n);
        }
    }
    println!("--- link functions matching curve names ---");
    for f in lfs.iter() {
        if f.name.contains("AU4") || f.name.contains("Eyebrow") || f.name.contains("Wink")
            || f.name.contains("jaw_open") || f.name == "Size" || f.name == "Church"
            || f.name == "Cage" || f.name == "OpenWide"
        {
            println!("  lf @{:#x} name={} values={:?}", f.offset, f.name, f.values);
        }
    }
}
