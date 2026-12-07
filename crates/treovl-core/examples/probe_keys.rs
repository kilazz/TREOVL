use treovl_core::engine::project::AssetLibrary;

fn mesh_identity_keys(bytes: &[u8]) -> Vec<String> {
    let text = String::from_utf8_lossy(bytes);
    let mut keys = Vec::new();
    let mut pos = 0;
    while let Some(rel) = text[pos..].find("]MESH\\") {
        let start = pos + rel;
        let Some(begin) = text[..start].rfind('[') else {
            pos = start + 6;
            continue;
        };
        let after = start + 6;
        let digits: String = text[after..]
            .chars()
            .take_while(|c| c.is_ascii_digit())
            .collect();
        if !digits.is_empty() {
            keys.push(format!("{}]MESH\\{}", &text[begin..start], digits));
        }
        pos = after;
    }
    keys
}

fn main() {
    let mut args = std::env::args().skip(1);
    let root = std::path::PathBuf::from(args.next().unwrap());
    let key = args.next().unwrap();
    let lib = AssetLibrary::scan(&root).unwrap();
    let asset = lib.resolve_identity(&key).expect("obj");
    let data = std::fs::read(&asset.chunk_path).unwrap();
    let keys = mesh_identity_keys(&data);
    println!("{} keys:", keys.len());
    for k in &keys {
        println!("  {k}");
    }
}
