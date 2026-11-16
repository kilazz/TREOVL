//! Diagnostic: enumerates the animations the GUI would offer for a mesh and reports
//! which of them are safe to use with a given rig.
//!
//! Usage: cargo run --example clipscan -- <project_dir> <rig.bin> <mesh.bin>

use TREOVL::engine::assets::animation::kinematics::compute_skinning_matrices;
use TREOVL::engine::assets::animation::parse_object_bone_container;
use TREOVL::engine::assets::mesh::extract_mesh_geometry;
use TREOVL::engine::math::dx9_to_world;
use TREOVL::engine::project::discover_companion_animations;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let project = &args[1];
    let rig_bytes = std::fs::read(&args[2]).expect("rig");
    let mesh_bytes = std::fs::read(&args[3]).expect("mesh");

    let bones = parse_object_bone_container(&rig_bytes).expect("rig");
    let pose = TREOVL::engine::assets::animation::rig::build_bind_pose(&bones);
    let bone_pos: Vec<glam::Vec3> = pose
        .global
        .iter()
        .map(|m| m.transform_point3(glam::Vec3::ZERO))
        .collect();
    let mesh = extract_mesh_geometry(&mesh_bytes).expect("mesh");

    let clips = discover_companion_animations(
        "polySurface21",
        "chunk_0058_id0x30",
        Some(std::path::Path::new(project)),
    );

    println!("{} animations offered:", clips.len());
    println!();

    for clip in &clips {
        // How many of the rig's bones get a track?
        let with_track = bones
            .iter()
            .filter(|b| clip.bone_tracks.iter().any(|t| t.bone_name == b.name))
            .count();

        let out = compute_skinning_matrices(&bones, &bones, clip, clip.duration_seconds * 0.3);

        // The skinned mesh: how far does a vertex travel from its bind position?
        let mut max_travel = 0.0f32;
        let mut min = glam::Vec3::splat(f32::INFINITY);
        let mut max = glam::Vec3::splat(f32::NEG_INFINITY);
        // Mean distance from a vertex to its weighted bone origin.
        let mut sum_rest = 0.0f32;
        let mut sum_anim = 0.0f32;
        let mut count = 0usize;
        for (i, p) in mesh.positions.iter().enumerate() {
            let j = mesh.joints.get(i).copied().unwrap_or([0; 4]);
            let w = mesh.weights.get(i).copied().unwrap_or_default();
            let ws = [w.x, w.y, w.z, w.w];
            if ws.iter().sum::<f32>() <= 0.001 {
                continue;
            }
            let mut m = glam::Mat4::ZERO;
            let mut any = false;
            let mut acc = glam::Vec3::ZERO;
            for k in 0..4 {
                if ws[k] <= 0.0 {
                    continue;
                }
                let bi = j[k] as usize;
                if bi >= out.matrices.len() {
                    continue;
                }
                m += out.matrices[bi] * ws[k];
                acc += bone_pos[bi] * ws[k];
                any = true;
            }
            if !any {
                continue;
            }
            let v = dx9_to_world(glam::Vec3::new(p.x, p.y, p.z));
            let s = m.transform_point3(v);
            max_travel = max_travel.max((s - v).length());
            min = min.min(s);
            max = max.max(s);
            sum_rest += (v - acc).length();
            sum_anim += (s - acc).length();
            count += 1;
        }

        let diag = (max - min).length();
        println!(
            "{:<28} dur={:>6.2} bones_with_track={:>4}/{:>3} travel={:>7.3}m diag={:>6.2}m  |v-bone| rest={:>6.3} anim={:>6.3} {}",
            clip.name,
            clip.duration_seconds,
            with_track,
            bones.len(),
            max_travel,
            diag,
            sum_rest / count as f32,
            sum_anim / count as f32,
            if (sum_anim / count as f32) > (sum_rest / count as f32) * 2.0 {
                "  <-- TEARS APART"
            } else {
                ""
            }
        );
    }
}
