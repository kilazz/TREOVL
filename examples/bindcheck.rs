//! Diagnostic: is the 4x4 matrix stored in a bone chunk a local or a global transform?
//!
//! Usage: cargo run --example bindcheck -- <rig.bin>

use TREOVL::engine::assets::animation::parse_object_bone_container;
use TREOVL::engine::assets::animation::rig::build_bind_pose;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let bytes = std::fs::read(&args[1]).expect("rig");
    let bones = parse_object_bone_container(&bytes).expect("rig");

    let pose = build_bind_pose(&bones);

    println!(
        "{:<22} {:>5} | {:>34} | {:>34} | {:>24}",
        "bone", "parent", "file matrix translation", "composed global position", "bone.translation"
    );
    println!("{}", "-".repeat(130));

    for (i, b) in bones.iter().take(14).enumerate() {
        let m = &b.matrix;
        let file_t = (m[12], m[13], m[14]);
        let composed = pose.global[i].transform_point3(glam::Vec3::ZERO);
        println!(
            "{:<22} {:>5} | ({:>7.3},{:>7.3},{:>7.3}) | ({:>7.3},{:>7.3},{:>7.3}) | ({:>7.3},{:>7.3},{:>7.3})",
            b.name,
            b.parent_index,
            file_t.0,
            file_t.1,
            file_t.2,
            composed.x,
            composed.y,
            composed.z,
            b.translation.x,
            b.translation.y,
            b.translation.z
        );
    }

    // How many bones have a file matrix translation equal to their own translation
    // (global matrix) versus equal to the composed global position?
    let mut equal_to_own = 0;
    let mut equal_to_composed = 0;
    for (i, b) in bones.iter().enumerate() {
        let m = &b.matrix;
        let file_t = glam::Vec3::new(m[12], m[13], m[14]);
        let composed = pose.global[i].transform_point3(glam::Vec3::ZERO);
        let own = glam::Vec3::new(b.translation.x, b.translation.y, b.translation.z);
        if (file_t - own).length() < 1e-3 {
            equal_to_own += 1;
        }
        if (file_t - composed).length() < 1e-3 {
            equal_to_composed += 1;
        }
    }
    println!();
    println!("bones: {}", bones.len());
    println!("  file matrix translation == bone.translation (GLOBAL matrix): {equal_to_own}");
    println!("  file matrix translation == composed global   (LOCAL matrix) : {equal_to_composed}");
}
