use TREOVL::engine::assets::character::export_character;

fn main() {
    let path = std::env::args()
        .nth(1)
        .expect("usage: dump_char_json <chunk>");
    let data = std::fs::read(&path).expect("read chunk");
    let stem = std::path::Path::new(&path)
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    match export_character(&data, &stem) {
        Ok(extracted) => {
            let json = serde_json::to_string_pretty(&extracted.character).unwrap_or_default();
            let enriched = TREOVL::engine::assets::codec::enrich_with_schema(&json, &data);
            println!("{enriched}");
        }
        Err(e) => println!("ERR: {e:?}"),
    }
}
