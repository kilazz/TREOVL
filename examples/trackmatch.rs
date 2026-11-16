//! Diagnostic: lists which bones of a mesh palette are animated by a clip.
//!
//! Usage: cargo run --example trackmatch -- <mesh.bin> <clip.bin>

use TREOVL::engine::assets::animation::parse_animation_clip;
use TREOVL::engine::assets::mesh::extract_mesh_geometry;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mesh_bytes = std::fs::read(&args[1]).expect("mesh");
    let clip_bytes = std::fs::read(&args[2]).expect("clip");

    let mesh = extract_mesh_geometry(&mesh_bytes).expect("mesh");
    let clip = parse_animation_clip(&clip_bytes).expect("clip");

    let mut animated = 0usize;
    for (i, bone) in mesh.bones.iter().enumerate() {
        if bone.name.is_empty() {
            continue;
        }
        let track = clip
            .bone_tracks
            .iter()
            .find(|t| t.bone_name == bone.name || t.bone_name.eq_ignore_ascii_case(&bone.name));
        if let Some(track) = track {
            animated += 1;
            if animated <= 40 {
                println!(
                    "  [{i:>3}] {:<24} track '{}' rot={} trans={}",
                    bone.name,
                    track.bone_name,
                    track.rotations.len(),
                    track.translations.len()
                );
            }
        }
    }
    println!();
    println!(
        "palette bones: {}, animated by '{}': {}",
        mesh.bones.len(),
        clip.name,
        animated
    );
}
