//! Dumps a FaceFX master-bone list from a raw blob (or a whole .prp).
//! Usage: dump_face_bones <file> [byte_offset]
use TREOVL::engine::assets::animation::parse_facefx_master_bones;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&args[1]).expect("read file");
    let offset = args.get(2).and_then(|s| usize::from_str_radix(s.trim_start_matches("0x"), 16).ok());
    let slice = match offset {
        Some(o) => &data[o..],
        None => &data,
    };
    match parse_facefx_master_bones(slice) {
        Some(bones) => {
            println!("face-master bones: {}", bones.len());
            for (i, b) in bones.iter().enumerate() {
                println!("  {:2} {:24} bone_id={} parent={} trans=({:.4},{:.4},{:.4})",
                    i, b.name, b.bone_id, b.parent_index,
                    b.translation.x, b.translation.y, b.translation.z);
            }
        }
        None => println!("no FaceFX master-bone run found"),
    }
}
