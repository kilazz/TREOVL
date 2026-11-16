//! Diagnostic: dumps the raw skinning data of a mesh chunk and compares every vertex
//! with the bone it claims to be bound to.
//!
//! Usage: cargo run --example vdump -- <mesh.bin> <rig.bin>

use TREOVL::engine::assets::animation::parse_object_bone_container;
use TREOVL::engine::assets::animation::rig::build_bind_pose;
use TREOVL::engine::assets::mesh::extract_mesh_geometry;
use TREOVL::engine::math::dx9_to_world;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mesh_bytes = std::fs::read(&args[1]).expect("mesh");
    let rig_bytes = std::fs::read(&args[2]).expect("rig");

    let mesh = extract_mesh_geometry(&mesh_bytes).expect("mesh");
    let bones = parse_object_bone_container(&rig_bytes).expect("rig");
    let pose = build_bind_pose(&bones);
    let bone_pos: Vec<glam::Vec3> = pose
        .global
        .iter()
        .map(|m| m.transform_point3(glam::Vec3::ZERO))
        .collect();

    println!("stride {} | vertices {}", mesh.stride, mesh.positions.len());

    // Which bytes of the vertex hold the joints and the weights?
    // The FVF table says: Position(12) Normal(12) TexCoord(8) Joints(1x3) Weights(1x2) Tangent(16)
    println!();
    println!("decoded joints/weights (first 12 vertices):");
    for (i, p) in mesh.positions.iter().take(12).enumerate() {
        let j = mesh.joints[i];
        let w = mesh.weights[i];
        println!(
            "  v{i:<4} pos=({:>7.3},{:>7.3},{:>7.3})  joints={:?}  weights=({:.3},{:.3},{:.3},{:.3})",
            p.x, p.y, p.z, j, w.x, w.y, w.z, w.w
        );
    }

    // The weight bytes straight out of the buffer.
    println!();
    println!("raw bytes 32..38 of the first 8 vertices:");
    for i in 0..8.min(mesh.positions.len()) {
        let base = i * mesh.stride;
        let v = &mesh_bytes[base + 32..base + 38];
        println!(
            "  v{i}: joints={:?} weightbytes={:?} (=> w0={:.3} w1={:.3})",
            &v[0..3],
            &v[3..5],
            v[3] as f32 / 255.0,
            v[4] as f32 / 255.0
        );
    }

    // How far is a vertex from the bone it is weighted to?
    //
    // The correct measure is the vertex position in the bone's LOCAL frame:
    //   p_local = bind_inverse * vertex_world
    // For a matching bind this is close to the bone's origin.
    println!();
    let mut sum_a = 0.0f32;
    let mut sum_b = 0.0f32;
    let mut count = 0usize;
    let mut worst = (0.0f32, 0usize);
    for (i, p) in mesh.positions.iter().enumerate() {
        let j = mesh.joints[i];
        let w = mesh.weights[i];
        let ws = [w.x, w.y, w.z, w.w];
        if ws.iter().sum::<f32>() <= 0.001 {
            continue;
        }
        let raw = glam::Vec3::new(p.x, p.y, p.z);

        // The vertex in world space (the mesh chunk is Z-up) and without the
        // conversion, so the two can be compared.
        let mut acc_a = glam::Vec3::ZERO;
        let mut acc_b = glam::Vec3::ZERO;
        for k in 0..4 {
            if ws[k] <= 0.0 {
                continue;
            }
            let bi = j[k] as usize;
            if bi >= bone_pos.len() {
                continue;
            }
            // bind_inverse * (world position of the bone origin)
            let inv = pose.inverse[bi];
            acc_a += inv.transform_point3(dx9_to_world(bone_pos[bi])) * ws[k];
            acc_b += inv.transform_point3(bone_pos[bi]) * ws[k];
        }
        let d_a = (dx9_to_world(raw) - acc_a).length();
        let d_b = (raw - acc_b).length();
        sum_a += d_a;
        sum_b += d_b;
        count += 1;
        if d_a > worst.0 {
            worst = (d_a, i);
        }
    }
    println!(
        "mean |vertex_world - bone_local(with dx9) |    = {:.3} m",
        sum_a / count as f32
    );
    println!(
        "mean |vertex_raw   - bone_local(no dx9)   | = {:.3} m",
        sum_b / count as f32
    );
    println!("worst (dx9): {:.3} m at vertex {}", worst.0, worst.1);

    // Joint index histogram.
    let mut hist = std::collections::BTreeMap::new();
    for j in &mesh.joints {
        for &x in j.iter() {
            *hist.entry(x).or_insert(0usize) += 1;
        }
    }
    println!();
    println!("joint index usage: {:?}", hist);
}
