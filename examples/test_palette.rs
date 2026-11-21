//! Inspect FaceFX animation set palette structure.
//! Usage: cargo run --example test_palette -- <anim_set.fxe>
use treovl_core::engine::assets::media::facefx_archive::{
    parse_facefx_name_table, parse_facefx_curve_palette, parse_facefx_named_curves,
};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&a[1]).expect("read");
    if let Some((names, off)) = parse_facefx_name_table(&data) {
        println!("names={} off={:#x}", names.len(), off);
        println!("first names {:?}", &names[..names.len().min(8)]);
        if let Some((palette, curves_off)) = parse_facefx_curve_palette(&data, off) {
            println!("clip_count={} curve_count={} first={} curves_off={:#x}",
                palette.clip_count, palette.curve_count, palette.first_name_index, curves_off);
            let named = parse_facefx_named_curves(&data, &names, &palette, curves_off);
            println!("named curves={}", named.len());
            for n in named.iter().take(5) {
                println!("  {} keys={} first={:?}", n.name, n.block.keys.len(), n.block.keys.first());
            }
        } else { println!("palette parse failed at {:#x}", off); }
    } else { println!("name table parse failed"); }
}
