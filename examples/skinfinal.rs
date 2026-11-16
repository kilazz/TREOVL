//! Diagnostic: verifies that the skinning of a mesh works with the palette that the
//! mesh carries.
//!
//! Usage: cargo run --example skinfinal -- <rig.bin> <mesh.bin> <clip.bin>

use TREOVL::engine::assets::animation::kinematics::compute_skinning_matrices;
use TREOVL::engine::assets::animation::parse_animation_clip;
use TREOVL::engine::assets::animation::parse_object_bone_container;
use TREOVL::engine::assets::mesh::extract_mesh_geometry;
use TREOVL::engine::math::dx9_to_world;

/// The largest deviation of a skin matrix from the identity.
fn rest_deviation(matrices: &[glam::Mat4]) -> f32 {
    matrices
        .iter()
        .map(|m| {
            m.col(3)
                .truncate()
                .length()
                .max((m.x_axis.truncate().length() - 1.0).abs())
        })
        .fold(0.0f32, f32::max)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let rig_bytes = std::fs::read(&args[1]).expect("rig");
    let mesh_bytes = std::fs::read(&args[2]).expect("mesh");
    let clip_bytes = std::fs::read(&args[3]).expect("clip");

    let rig = parse_object_bone_container(&rig_bytes).expect("rig");
    let mesh = extract_mesh_geometry(&mesh_bytes).expect("mesh");
    let clip = parse_animation_clip(&clip_bytes).expect("clip");

    let max_joint = mesh.joints.iter().flatten().copied().max().unwrap_or(0);
    println!("rig bones:    {}", rig.len());
    println!("mesh palette: {} bones", mesh.bones.len());
    println!("mesh joints:  0..{max_joint}");
    println!(
        "clip:         '{}' ({} tracks)",
        clip.name,
        clip.bone_tracks.len()
    );
    println!();

    // The rest pose has to produce the identity: that is the proof that the palette is
    // the skeleton the mesh was authored against.
    let empty = TREOVL::engine::assets::animation::AnimationClip {
        name: "rest".into(),
        target_rig: String::new(),
        frame_rate: 30.0,
        duration_seconds: 0.0,
        bone_tracks: Vec::new(),
        translations_are_deltas: false,
    };
    let rest = compute_skinning_matrices(&mesh.bones, &rig, &empty, 0.0);
    println!(
        "REST: max deviation from the identity = {:.6} (must be ~0)",
        rest_deviation(&rest.matrices)
    );

    // The same with the palette as the rig that gets animated - that is what the
    // viewport does when the user does not pick a skeleton.
    let self_animated = compute_skinning_matrices(&mesh.bones, &mesh.bones, &clip, 0.0);
    println!(
        "PALETTE AS RIG: matched = {}, animation reaches the mesh = {}",
        self_animated.rig_fully_matched,
        self_animated.matrices.len()
    );
    println!();

    // The skinned mesh over the course of the animation.
    for frac in [0.0f32, 0.25, 0.5, 0.75] {
        let t = clip.duration_seconds * frac;
        let out = compute_skinning_matrices(&mesh.bones, &rig, &clip, t);

        let mut min = glam::Vec3::splat(f32::INFINITY);
        let mut max = glam::Vec3::splat(f32::NEG_INFINITY);
        let mut travel = 0.0f32;
        let mut sum_rest = 0.0f32;
        let mut sum_anim = 0.0f32;
        let mut count = 0usize;

        for (i, p) in mesh.positions.iter().enumerate() {
            let joints = mesh.joints[i];
            let w = mesh.weights[i];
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
                let bi = joints[k] as usize;
                if bi >= out.matrices.len() {
                    continue;
                }
                m += out.matrices[bi] * ws[k];
                acc += rest.bind_pose.global[bi].transform_point3(glam::Vec3::ZERO) * ws[k];
                any = true;
            }
            if !any {
                continue;
            }
            let v = dx9_to_world(glam::Vec3::new(p.x, p.y, p.z));
            let s = m.transform_point3(v);
            travel = travel.max((s - v).length());
            min = min.min(s);
            max = max.max(s);
            sum_rest += (v - acc).length();
            sum_anim += (s - acc).length();
            count += 1;
        }

        println!(
            "t = {:>5.2}s ({:>3.0}%): travel {:>6.3} m, bbox diag {:>6.3} m, \
             |v-bone| rest {:>6.3} -> anim {:>6.3}",
            t,
            frac * 100.0,
            travel,
            (max - min).length(),
            sum_rest / count as f32,
            sum_anim / count as f32
        );
    }
}
