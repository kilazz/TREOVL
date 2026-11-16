//! Diagnostic: loads a rig, a mesh and an animation clip and reports what the skinning
//! matrices actually do.
//!
//! Usage: cargo run --example skincheck -- <rig.bin> <mesh.bin> <clip.bin>

use TREOVL::engine::assets::animation::kinematics::compute_skinning_matrices;
use TREOVL::engine::assets::animation::rig::build_bind_pose;
use TREOVL::engine::assets::animation::{parse_animation_clip, parse_object_bone_container};
use TREOVL::engine::assets::mesh::extract_mesh_geometry;
use TREOVL::engine::math::dx9_to_world;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let rig_bytes = std::fs::read(&args[1]).expect("rig");
    let mesh_bytes = std::fs::read(&args[2]).expect("mesh");
    let clip_bytes = std::fs::read(&args[3]).expect("clip");

    let bones = parse_object_bone_container(&rig_bytes).expect("rig");
    let mesh = extract_mesh_geometry(&mesh_bytes).expect("mesh");
    let clip = parse_animation_clip(&clip_bytes).expect("clip");

    println!(
        "clip '{}' rig '{}' duration {:.3}s tracks {}",
        clip.name,
        clip.target_rig,
        clip.duration_seconds,
        clip.bone_tracks.len()
    );
    println!("clip track names (all {}):", clip.bone_tracks.len());
    for (i, t) in clip.bone_tracks.iter().enumerate() {
        let matched = bones.iter().position(|b| b.name == t.bone_name);
        println!("  {:>3} {:<24} -> rig bone {:?}", i, t.bone_name, matched);
    }
    println!("rig bone names (all {}):", bones.len());
    for (i, b) in bones.iter().enumerate() {
        let matched = clip.bone_tracks.iter().position(|t| t.bone_name == b.name);
        println!("  {:>3} {:<24} -> clip track {:?}", i, b.name, matched);
    }
    println!();

    let pose = build_bind_pose(&bones);

    // Rest pose: the skin matrices must be the identity.
    let empty = TREOVL::engine::assets::animation::AnimationClip {
        name: "rest".into(),
        target_rig: String::new(),
        frame_rate: 30.0,
        duration_seconds: 0.0,
        bone_tracks: Vec::new(),
        translations_are_deltas: false,
    };
    let rest = compute_skinning_matrices(&bones, &bones, &empty, 0.0);
    let mut max_dev = 0.0f32;
    for m in &rest.matrices {
        let d = (m.col(3).truncate()).length();
        let s = m.x_axis.truncate().length();
        max_dev = max_dev.max(d).max((s - 1.0).abs());
    }
    println!(
        "REST POSE: max |translation| / |scale-1| over all bones = {max_dev:.6}  (must be ~0)"
    );
    println!("  (rig_fully_matched = {})", rest.rig_fully_matched);
    println!();

    // Animated frames.
    for frac in [0.0f32, 0.15, 0.3, 0.5] {
        let t = clip.duration_seconds * frac;
        let out = compute_skinning_matrices(&bones, &bones, &clip, t);
        let mut max_t = 0.0f32;
        let mut max_s = 0.0f32;
        for m in &out.matrices {
            max_t = max_t.max(m.col(3).truncate().length());
            max_s = max_s.max((m.x_axis.truncate().length() - 1.0).abs());
        }
        println!(
            "t = {:.3}s ({:.0}%): max |translation| = {:.4}, max |scale-1| = {:.4}, matched = {}",
            t,
            frac * 100.0,
            max_t,
            max_s,
            out.rig_fully_matched
        );
    }
    println!();

    // Where do the vertices end up?
    for frac in [0.0f32, 0.3] {
        let t = clip.duration_seconds * frac;
        let out = compute_skinning_matrices(&bones, &bones, &clip, t);
        let mut min = glam::Vec3::splat(f32::INFINITY);
        let mut max = glam::Vec3::splat(f32::NEG_INFINITY);
        for (i, p) in mesh.positions.iter().enumerate() {
            let j = mesh.joints.get(i).copied().unwrap_or([0; 4]);
            let w = mesh.weights.get(i).copied().unwrap_or_default();
            let ws = [w.x, w.y, w.z, w.w];
            if ws.iter().sum::<f32>() <= 0.001 {
                continue;
            }
            let mut m = glam::Mat4::ZERO;
            let mut any = false;
            for k in 0..4 {
                if ws[k] <= 0.0 {
                    continue;
                }
                let bi = j[k] as usize;
                if bi >= out.matrices.len() {
                    continue;
                }
                m += out.matrices[bi] * ws[k];
                any = true;
            }
            if !any {
                continue;
            }
            let v = dx9_to_world(glam::Vec3::new(p.x, p.y, p.z));
            let s = m.transform_point3(v);
            min = min.min(s);
            max = max.max(s);
        }
        println!(
            "skinned mesh bbox at {:.0}%: {:?} .. {:?}",
            frac * 100.0,
            min,
            max
        );
    }
    println!();
    let mut bmin = glam::Vec3::splat(f32::INFINITY);
    let mut bmax = glam::Vec3::splat(f32::NEG_INFINITY);
    for m in &pose.global {
        let p = m.transform_point3(glam::Vec3::ZERO);
        bmin = bmin.min(p);
        bmax = bmax.max(p);
    }
    println!("bind pose bone bbox: {bmin:?} .. {bmax:?}");
}
