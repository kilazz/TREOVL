//! Diagnostic: prints the FaceFX rig names of a .fxe file and compares them with the
//! bone palette of a mesh.
//!
//! Usage: cargo run --example fxrig -- <fxe> [mesh.bin] [facefx_dump.json] [project_dir]
//!
//! The dump is the file the FaceFX helper writes. When it is given, the rest pose of
//! the FaceFX rig is compared with the rest pose of the mesh, which shows whether the
//! curves can be applied to the mesh bones directly.

use TREOVL::engine::assets::animation::kinematics::compute_skinning_matrices;
use TREOVL::engine::assets::media::facefx_animation::parse_facefx_animation_set;
use TREOVL::engine::assets::media::facefx_archive::{
    parse_facefx_animation_set_names, parse_facefx_header, parse_facefx_rig_names,
};
use TREOVL::engine::assets::mesh::extract_mesh_geometry;
use TREOVL::engine::project::discover_companion_animations;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&args[1]).expect("fxe");

    // The header of the archive.
    match parse_facefx_header(&data) {
        Ok(header) => println!(
            "FaceFX archive: version {}, app '{}', project '{}'",
            header.version, header.app, header.project
        ),
        Err(e) => println!("FaceFX archive: {e}"),
    }

    let names = parse_facefx_rig_names(&data);
    println!("FaceFX rig entries: {}", names.len());
    for (i, n) in names.iter().enumerate() {
        println!("  [{:>3}] {}", i, n);
    }

    // The clips of an animation set.
    if let Ok(set) = parse_facefx_animation_set_names(&data) {
        println!(
            "\nAnimation set '{}' of '{}': {} clips, {} curves",
            set.group_name,
            set.actor_name,
            set.clip_names.len(),
            set.curve_names.len()
        );
        for name in set.clip_names.iter().take(6) {
            println!("  clip  {name}");
        }
        for name in set.curve_names.iter().take(6) {
            println!("  curve {name}");
        }
    }

    let Some(mesh_path) = args.get(2) else {
        return;
    };
    let mesh = extract_mesh_geometry(&std::fs::read(mesh_path).expect("mesh")).expect("mesh");
    println!("\nmesh palette bones: {}", mesh.bones.len());
    let mut shared = 0usize;
    for bone in &mesh.bones {
        if names.iter().any(|n| n == &bone.name) {
            shared += 1;
            println!("  shared: {}", bone.name);
        }
    }
    println!("\nshared bones: {shared}/{}", mesh.bones.len());

    let Some(dump_path) = args.get(3) else {
        return;
    };
    let dump = parse_facefx_animation_set(&std::fs::read(dump_path).expect("dump")).expect("dump");
    println!(
        "\nFaceFX dump: rig '{}', {} bones, {} clips",
        dump.rig_name,
        dump.bones.len(),
        dump.clips.len()
    );

    println!("\nrest pose comparison:");
    let mut matching = 0usize;
    let mut compared = 0usize;
    for face_bone in &dump.bones {
        let Some(mesh_bone) = mesh.bones.iter().find(|b| b.name == face_bone.name) else {
            continue;
        };
        compared += 1;
        let rotation_delta = (mesh_bone.rotation.x - face_bone.rotation.x).abs()
            + (mesh_bone.rotation.y - face_bone.rotation.y).abs()
            + (mesh_bone.rotation.z - face_bone.rotation.z).abs()
            + (mesh_bone.rotation.w - face_bone.rotation.w).abs();
        let translation_delta = (mesh_bone.translation.x - face_bone.translation.x).abs()
            + (mesh_bone.translation.y - face_bone.translation.y).abs()
            + (mesh_bone.translation.z - face_bone.translation.z).abs();
        let aligned = rotation_delta < 1.0e-3 && translation_delta < 1.0e-3;
        if aligned {
            matching += 1;
        }
        println!(
            "  {:<20} rotation delta {:.6}  translation delta {:.6}  {}",
            face_bone.name,
            rotation_delta,
            translation_delta,
            if aligned { "same" } else { "DIFFERENT" }
        );
    }
    println!("\naligned bones: {matching}/{compared}");

    let Some(project_dir) = args.get(4) else {
        return;
    };
    let clips = discover_companion_animations(
        "Minion Master",
        "polySurface21",
        Some(std::path::Path::new(project_dir)),
    );
    println!("\ncompanion animations: {}", clips.len());
    for clip in &clips {
        println!(
            "  '{}' (rig '{}', {:.3}s, {} tracks)",
            clip.name,
            clip.target_rig,
            clip.duration_seconds,
            clip.bone_tracks.len()
        );
    }

    // Show what a FaceFX clip does to the mesh: the bones that move the most.
    let Some(clip) = clips.iter().find(|clip| clip.target_rig == "minionmaster") else {
        return;
    };
    let first = compute_skinning_matrices(&mesh.bones, &mesh.bones, clip, 0.0, false);
    let later = compute_skinning_matrices(
        &mesh.bones,
        &mesh.bones,
        clip,
        clip.duration_seconds * 0.25,
        false,
    );
    let mut moves: Vec<(f32, &str)> = mesh
        .bones
        .iter()
        .enumerate()
        .map(|(index, bone)| {
            let delta = (first.matrices[index].col(3) - later.matrices[index].col(3)).length();
            (delta, bone.name.as_str())
        })
        .filter(|(delta, _)| *delta > 1.0e-4)
        .collect();
    moves.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    println!("\nmovement of '{}':", clip.name);
    for (delta, name) in moves.iter().take(12) {
        println!("  {:<22} {:.4}", name, delta);
    }
}
