use std::collections::HashMap;
use treovl_core::engine::assets::world::map::{extract_map_instances, parse_omp_dependencies};
use treovl_core::engine::project::AssetLibrary;

fn main() {
    let mut args = std::env::args().skip(1);
    let root = std::path::PathBuf::from(args.next().unwrap());
    let map = args.next().unwrap();
    let lib = AssetLibrary::scan(&root).unwrap();
    let bytes = std::fs::read(&map).unwrap();
    let deps = parse_omp_dependencies(&bytes);
    let catalog = lib.build_object_template_catalog(&deps);
    let instances = extract_map_instances(&bytes).unwrap();
    let mut seen: HashMap<String, (usize, usize, Option<[f32; 4]>)> = HashMap::new();
    for inst in &instances {
        let Some(id) = inst.template_id else { continue };
        let Some(path) = catalog.global_meshes.get(&id) else {
            continue;
        };
        let stem = lib
            .asset_for_path(path)
            .map(|a| a.key.clone())
            .unwrap_or_default();
        if seen.contains_key(&stem) {
            continue;
        }
        let Some(data) = lib.read_asset(lib.asset_for_path(path).unwrap()) else {
            continue;
        };
        let Ok(parsed) = treovl_core::engine::assets::mesh::extract_mesh_geometry(&data) else {
            continue;
        };
        let low = stem.to_lowercase();
        let interesting = low.contains("tree")
            || low.contains("veg")
            || low.contains("foliage")
            || low.contains("plant");
        let sample = parsed.colors.first().map(|c| {
            let [b, g, r, a] = c.to_le_bytes();
            [
                r as f32 / 255.0,
                g as f32 / 255.0,
                b as f32 / 255.0,
                a as f32 / 255.0,
            ]
        });
        seen.insert(
            stem.clone(),
            (parsed.colors.len(), parsed.positions.len(), sample),
        );
        if interesting && seen.len() < 200 {
            println!(
                "{stem}: colors={} verts={} first={:?}",
                parsed.colors.len(),
                parsed.positions.len(),
                sample
            );
        }
    }
    let with_colors = seen.values().filter(|(c, _, _)| *c > 0).count();
    println!(
        "unique meshes={} with vertex colours={with_colors}",
        seen.len()
    );
}
