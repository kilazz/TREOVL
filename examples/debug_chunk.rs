use TREOVL::engine::format::{extract_slices_from_table, parse_raw_container_table};
use std::fs;
fn main() {
    let path = std::env::args().nth(1).unwrap();
    let data = fs::read(path).unwrap();
    let t = parse_raw_container_table(&data, 0, true).unwrap();
    println!("entries={} ds={}", t.entries.len(), t.data_start);
    let s = extract_slices_from_table(&data, &t);
    println!("slices={}", s.len());
    for (i, (id, large, slice)) in s.iter().enumerate() {
        println!(
            "{} id={:#x} large={} len={} head={}",
            i,
            id,
            large,
            slice.len(),
            hex::encode_upper(&slice[..slice.len().min(16)])
        );
    }
}
