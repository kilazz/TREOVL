//! Diagnostic: checks whether a mesh chunk and a rig chunk live in the same coordinate
//! space, and which axis conversion (if any) brings them together.
//!
//! Usage: cargo run --example spacecheck -- <mesh.bin> <rig.bin>

use TREOVL::engine::assets::animation::parse_object_bone_container;
use TREOVL::engine::assets::animation::rig::build_bind_pose;
use TREOVL::engine::assets::mesh::extract_mesh_geometry;
use glam::{Mat4, Quat, Vec3};

/// The Direct3D 9 axis conversion the renderer applies to the mesh.
fn dx9(v: Vec3) -> Vec3 {
    Vec3::new(v.x, -v.z, v.y)
}

/// The inverse of [`dx9`].
fn dx9_inv(v: Vec3) -> Vec3 {
    Vec3::new(v.x, v.z, -v.y)
}

fn bbox(points: &[Vec3]) -> (Vec3, Vec3) {
    let mut min = Vec3::INFINITY;
    let mut max = Vec3::NEG_INFINITY;
    for p in points {
        min = min.min(*p);
        max = max.max(*p);
    }
    (min, max)
}

fn nest(outer: (Vec3, Vec3), inner: (Vec3, Vec3)) -> bool {
    const TOL: f32 = 0.06;
    inner.0.x >= outer.0.x - TOL
        && inner.1.x <= outer.1.x + TOL
        && inner.0.y >= outer.0.y - TOL
        && inner.1.y <= outer.1.y + TOL
        && inner.0.z >= outer.0.z - TOL
        && inner.1.z <= outer.1.z + TOL
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mesh_bytes = std::fs::read(&args[1]).expect("mesh");
    let rig_bytes = std::fs::read(&args[2]).expect("rig");

    let mesh = extract_mesh_geometry(&mesh_bytes).expect("mesh parse");
    let bones = parse_object_bone_container(&rig_bytes).expect("rig parse");
    let pose = build_bind_pose(&bones);

    let mesh_raw: Vec<Vec3> = mesh
        .positions
        .iter()
        .map(|p| Vec3::new(p.x, p.y, p.z))
        .collect();
    let bone_raw: Vec<Vec3> = pose
        .global
        .iter()
        .map(|m| m.transform_point3(Vec3::ZERO))
        .collect();

    println!("mesh raw   bbox {:?}", bbox(&mesh_raw));
    println!(
        "mesh dx9   bbox {:?}",
        bbox(&mesh_raw.iter().copied().map(dx9).collect::<Vec<_>>())
    );
    println!("bone raw   bbox {:?}", bbox(&bone_raw));
    println!(
        "bone dx9   bbox {:?}",
        bbox(&bone_raw.iter().copied().map(dx9).collect::<Vec<_>>())
    );
    println!();

    println!("nesting tests (does the inner box fit into the outer one?)");
    println!(
        "  mesh_raw   inside bone_raw   : {}",
        nest(bbox(&bone_raw), bbox(&mesh_raw))
    );
    println!(
        "  mesh_dx9   inside bone_raw   : {}",
        nest(
            bbox(&bone_raw),
            bbox(&mesh_raw.iter().copied().map(dx9).collect::<Vec<_>>())
        )
    );
    println!(
        "  mesh_raw   inside bone_dx9   : {}",
        nest(
            bbox(&bone_raw.iter().copied().map(dx9).collect::<Vec<_>>()),
            bbox(&mesh_raw)
        )
    );
    println!(
        "  mesh_dx9   inside bone_dx9   : {}",
        nest(
            bbox(&bone_raw.iter().copied().map(dx9).collect::<Vec<_>>()),
            bbox(&mesh_raw.iter().copied().map(dx9).collect::<Vec<_>>())
        )
    );
    println!();

    // Mean distance from a vertex to the weighted position of the bones it is bound to.
    let deviation = |mesh_points: &[Vec3]| -> f32 {
        let mut total = 0.0f32;
        let mut count = 0usize;
        for (i, v) in mesh_points.iter().enumerate() {
            let Some(j) = mesh.joints.get(i) else {
                continue;
            };
            let Some(w) = mesh.weights.get(i) else {
                continue;
            };
            let ws = [w.x, w.y, w.z, w.w];
            if ws.iter().sum::<f32>() <= 0.001 {
                continue;
            }
            let mut acc = Vec3::ZERO;
            let mut ok = true;
            for k in 0..4 {
                if ws[k] <= 0.0 {
                    continue;
                }
                let bi = j[k] as usize;
                if bi >= bone_raw.len() {
                    ok = false;
                    break;
                }
                acc += bone_raw[bi] * ws[k];
            }
            if !ok {
                continue;
            }
            total += (*v - acc).length();
            count += 1;
        }
        if count == 0 {
            return f32::NAN;
        }
        total / count as f32
    };

    println!("mean vertex -> weighted bone distance");
    println!("  mesh raw   vs bone raw  : {:.3} m", deviation(&mesh_raw));
    println!(
        "  mesh dx9   vs bone raw  : {:.3} m",
        deviation(&mesh_raw.iter().copied().map(dx9).collect::<Vec<_>>())
    );
    println!(
        "  mesh dx9_i vs bone raw  : {:.3} m",
        deviation(&mesh_raw.iter().copied().map(dx9_inv).collect::<Vec<_>>())
    );
    println!();

    // Sanity: the bind matrices have to be the identity at rest, so the mesh vertices
    // must already sit in the bone space.
    let identity = Mat4::from_rotation_translation(Quat::IDENTITY, Vec3::ZERO);
    let _ = identity;
    println!("bind matrix of the root bone (should be the local transform):");
    println!("  {:?}", pose.local[0]);
}
