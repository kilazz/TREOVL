use treovl_core::engine::project::{
    AssetLibrary, load_mesh_with_smart_texture, normalize_asset_tag,
};

fn refs_in_bytes(data: &[u8]) -> Vec<String> {
    let mut out = Vec::new();
    let mut offset = 0usize;
    while offset + 4 <= data.len() {
        let len = u32::from_le_bytes(data[offset..offset + 4].try_into().unwrap()) as usize;
        if (3..=256).contains(&len) && offset + 4 + len <= data.len() && data[offset + 4] == b'[' {
            let bytes = &data[offset + 4..offset + 4 + len];
            if bytes.iter().all(|b| (0x20..0x7f).contains(b))
                && let Ok(text) = std::str::from_utf8(bytes)
            {
                out.push(text.to_string());
            }
        }
        offset += 1;
    }
    out
}

fn main() {
    let mut args = std::env::args().skip(1);
    let root = std::path::PathBuf::from(args.next().unwrap());
    let key = args.next().unwrap();
    let lib = AssetLibrary::scan(&root).unwrap();
    let asset = lib.resolve_identity(&key).expect("obj");
    let data = std::fs::read(&asset.chunk_path).unwrap();
    let refs = refs_in_bytes(&data);
    let mut meshes = Vec::new();
    for r in &refs {
        if !r.contains("MESH") {
            continue;
        }
        if !meshes.contains(r) {
            meshes.push(r.clone());
        }
    }
    println!(
        "{}: {} refs, {} unique MESH refs",
        key,
        refs.len(),
        meshes.len()
    );
    let mut total = 0usize;
    let mut paths = Vec::new();
    for r in &meshes {
        match lib.resolve_identity(r) {
            Some(mesh) => {
                let duplicated = paths.contains(&mesh.chunk_path);
                paths.push(mesh.chunk_path.clone());
                let bytes = lib.read_asset(mesh).unwrap();
                let project = mesh
                    .chunk_path
                    .ancestors()
                    .find(|d| d.join("edit").is_dir() && d.join("data").is_dir())
                    .map(|d| d.to_path_buf());
                match load_mesh_with_smart_texture(&bytes, &mesh.key, project.as_deref()) {
                    Some(loaded) => {
                        let tris = loaded.indices.len() / 3;
                        total += tris;
                        println!(
                            "  {r} -> {} tris={tris}{}",
                            mesh.chunk_path.file_name().unwrap().to_string_lossy(),
                            if duplicated { " DUPLICATE PATH" } else { "" }
                        );
                    }
                    None => println!("  {r} -> {} LOAD FAILED", mesh.chunk_path.display()),
                }
            }
            None => println!("  {r} -> MISS"),
        }
    }
    println!("total tris = {total}");
}
