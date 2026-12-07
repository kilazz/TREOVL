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
    let mut seen: HashMap<String, ()> = HashMap::new();
    let mut shown = 0;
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
        seen.insert(stem.clone(), ());
        let low = stem.to_lowercase();
        if !(low.contains("tree")
            || low.contains("veg")
            || low.contains("fir")
            || low.contains("fern"))
        {
            continue;
        }
        let Some(asset) = lib.asset_for_path(path) else {
            continue;
        };
        let Some(data) = lib.read_asset(asset) else {
            continue;
        };
        let Ok(parsed) = treovl_core::engine::assets::mesh::extract_mesh_geometry(&data) else {
            continue;
        };
        let (mut sum, mut black, mut n) = (0f64, 0usize, 0usize);
        let mut colours: Vec<[f32; 4]> = Vec::new();
        for c in parsed.colors.iter().take(64) {
            let [b, g, r, a] = c.to_le_bytes();
            colours.push([
                r as f32 / 255.0,
                g as f32 / 255.0,
                b as f32 / 255.0,
                a as f32 / 255.0,
            ]);
        }
        if let Some((_, _, rgba)) = treovl_core::engine::project::resolve_smart_textures_for_mesh(
            path.ancestors()
                .find(|d| d.join("edit").is_dir())
                .map(|d| d),
            &stem,
            Some(&data),
        )
        .0
        .map(|t| (t.filename, t.width, t.rgba))
        {
            for px in rgba.chunks_exact(4) {
                let lum = px[0] as f64 + px[1] as f64 + px[2] as f64;
                sum += lum / 3.0;
                if lum < 12.0 {
                    black += 1;
                }
                n += 1;
            }
        }
        println!(
            "{stem}: verts={} avg_rgb={:.1} black_share={:.2} vertexColours={:?}",
            parsed.positions.len(),
            if n > 0 { sum / n as f64 } else { -1.0 },
            black as f64 / n.max(1) as f64,
            &colours[..colours.len().min(3)]
        );
        shown += 1;
        if shown >= 8 {
            break;
        }
    }
}
