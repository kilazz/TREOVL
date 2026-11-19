use TREOVL::engine::assets::codec::{export_asset_to_json, reencode_asset_to_chunk};
use TREOVL::engine::assets::sniffer::AssetKind;
use TREOVL::engine::format::Endian;
use std::fs;

fn main() {
    let kind_name = std::env::args().nth(1).expect("asset kind");
    let path = std::env::args().nth(2).expect("chunk path");
    let kind = match kind_name.as_str() {
        "projectile" => AssetKind::Projectile,
        "character" => AssetKind::Character,
        "attachment" => AssetKind::Attachment,
        "material" => AssetKind::Material,
        other => panic!("unknown kind: {}", other),
    };
    let original = fs::read(&path).unwrap();
    let json = export_asset_to_json(kind, &original, "test").unwrap();
    let rebuilt =
        reencode_asset_to_chunk(kind, &original, json.as_bytes(), Endian::Little, None, None)
            .unwrap();
    println!(
        "{} roundtrip={} original={} rebuilt={}",
        kind_name,
        original == rebuilt,
        original.len(),
        rebuilt.len()
    );
    if original != rebuilt {
        let off = original
            .iter()
            .zip(rebuilt.iter())
            .position(|(a, b)| a != b)
            .unwrap_or(original.len().min(rebuilt.len()));
        println!("first_diff=0x{:X}", off);
    }
}
