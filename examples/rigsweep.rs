//! Diagnostic: checks every mesh chunk of a project against the rigs it could be
//! skinned to, and reports which rig actually fits.
//!
//! Usage: cargo run --example rigsweep -- <project_dir>

use TREOVL::engine::assets::animation::parse_object_bone_container;
use TREOVL::engine::assets::mesh::extract_mesh_geometry;
use TREOVL::engine::assets::sniffer::{AssetKind, sniff_asset};
use TREOVL::engine::project::{
    RigFit, describe_rig_fit, mesh_bounds, rig_bind_bounds, rig_deviation, rig_fit,
};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let project = &args[1];

    // ---- collect the rigs of the project ----
    let chunks_dir = std::path::Path::new(project).join("chunks");
    let mut rigs: Vec<(String, Vec<TREOVL::engine::assets::animation::ObjectBone>)> = Vec::new();
    let mut paths: Vec<_> = std::fs::read_dir(&chunks_dir)
        .expect("chunks dir")
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "bin"))
        .collect();
    paths.sort();

    for p in &paths {
        let Ok(bytes) = std::fs::read(p) else {
            continue;
        };
        let stem = p
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        if let Ok(bones) = parse_object_bone_container(&bytes)
            && bones.len() >= 3
        {
            rigs.push((stem, bones));
        }
    }

    println!("RIGS FOUND: {}", rigs.len());
    for (stem, bones) in &rigs {
        if let Some((min, max)) = rig_bind_bounds(bones) {
            println!(
                "  {:<24} {:>4} bones  bounds [{:>7.2}..{:>7.2}] size {:>5.2}x{:>5.2}x{:>5.2}",
                stem,
                bones.len(),
                min.x,
                max.x,
                max.x - min.x,
                max.y - min.y,
                max.z - min.z
            );
        }
    }
    println!();

    // ---- check every mesh against every rig ----
    for p in &paths {
        let Ok(bytes) = std::fs::read(p) else {
            continue;
        };
        let stem = p
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        let sniffed = sniff_asset(&bytes, &stem);
        if sniffed.kind != AssetKind::Mesh {
            continue;
        }
        let Ok(mesh) = extract_mesh_geometry(&bytes) else {
            println!("  {:<24} MESH parse failed", stem);
            continue;
        };
        let Some(bounds) = mesh_bounds(&mesh.positions) else {
            continue;
        };
        let max_joint = mesh
            .joints
            .iter()
            .flat_map(|j| j.iter())
            .copied()
            .max()
            .unwrap_or(0);

        let mut fits: Vec<(RigFit, &str, usize)> = rigs
            .iter()
            .map(|(rs, bones)| (rig_fit(bones, bounds), rs.as_str(), bones.len()))
            .collect();
        fits.sort_by_key(|(f, _, _)| *f);

        let best = fits.first();
        let devs: Vec<String> = rigs
            .iter()
            .map(|(rs, bones)| {
                let d = rig_deviation(bones, &mesh.positions, &mesh.joints, &mesh.weights);
                format!("{}={:?}", rs, d.map(|v| (v * 1000.0).round() / 1000.0))
            })
            .collect();
        println!(
            "  {:<24} v={:<5} maxjoint={:<4} bounds [{:>7.2}..{:>7.2}] [{:>7.2}..{:>7.2}] [{:>7.2}..{:>7.2}]  best rig: {}",
            stem,
            mesh.positions.len(),
            max_joint,
            bounds.0.x,
            bounds.1.x,
            bounds.0.y,
            bounds.1.y,
            bounds.0.z,
            bounds.1.z,
            match best {
                Some((f, rs, n)) => format!("{} ({} bones) - {}", rs, n, describe_rig_fit(*f)),
                None => "none".to_string(),
            }
        );
        println!("        vertex->bone distance (m): {}", devs.join("  "));
        for (f, rs, _) in fits.iter().take(3) {
            if *f == RigFit::Disjoint {
                continue;
            }
            println!("        also fits: {:<24} {}", rs, describe_rig_fit(*f));
        }
    }
}
