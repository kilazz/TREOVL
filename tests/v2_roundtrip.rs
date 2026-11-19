use TREOVL::engine::assets::codec::{export_asset_to_json, reencode_asset_to_chunk};
use TREOVL::engine::assets::sniffer::AssetKind;
use TREOVL::engine::format::Endian;

fn roundtrip(kind: AssetKind, bytes: &[u8]) {
    let json = export_asset_to_json(kind, bytes, "fixture").expect("export");
    assert!(json.contains("\"format_version\": 2"));
    assert!(json.contains("\"semantic_view\""));
    let rebuilt = reencode_asset_to_chunk(kind, bytes, json.as_bytes(), Endian::Little, None, None)
        .expect("import");
    assert_eq!(bytes, rebuilt, "roundtrip mismatch for {:?}", kind);
}

#[test]
fn material_v2_roundtrip() {
    roundtrip(AssetKind::Material, include_bytes!("fixtures/material.bin"));
}

#[test]
fn projectile_v2_roundtrip() {
    roundtrip(
        AssetKind::Projectile,
        include_bytes!("fixtures/projectile.bin"),
    );
}

#[test]
fn object_v2_roundtrip() {
    roundtrip(
        AssetKind::Object,
        include_bytes!("fixtures/chunk_0180_id0xAD.bin"),
    );
}

#[test]
fn parameter_v2_roundtrip() {
    roundtrip(
        AssetKind::Parameter,
        include_bytes!("fixtures/chunk_0004_id0x17.bin"),
    );
}

#[test]
fn event_v2_roundtrip() {
    roundtrip(
        AssetKind::Event,
        include_bytes!("fixtures/chunk_0252_id0xE.bin"),
    );
}

#[test]
fn projectile_semantic_override_chunks_bytes() {
    let original = include_bytes!("fixtures/projectile.bin");
    let json = export_asset_to_json(AssetKind::Projectile, original, "fixture").unwrap();
    let mut value: serde_json::Value = serde_json::from_str(&json).unwrap();
    value["semantic_view"]["identity"]["projectile_name"]["value"] =
        serde_json::json!("Edited Bolt");
    let edited_json = serde_json::to_string(&value).unwrap();
    assert!(edited_json.contains("Edited Bolt"));
    let rebuilt = reencode_asset_to_chunk(
        AssetKind::Projectile,
        original,
        edited_json.as_bytes(),
        Endian::Little,
        None,
        None,
    )
    .unwrap();
    assert_ne!(original.as_slice(), rebuilt.as_slice());
    let exported = export_asset_to_json(AssetKind::Projectile, &rebuilt, "fixture").unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&exported).unwrap();
    let name = parsed["semantic_view"]["identity"]["projectile_name"]["value"]
        .as_str()
        .unwrap();
    assert_eq!(name, "Edited Bolt");
}

#[test]
fn character_v2_roundtrip() {
    roundtrip(
        AssetKind::Character,
        include_bytes!("fixtures/character.bin"),
    );
}

#[test]
fn character_socket_override_chunks_bytes() {
    let original = include_bytes!("fixtures/character.bin");
    let json = export_asset_to_json(AssetKind::Character, original, "fixture").unwrap();
    let mut value: serde_json::Value = serde_json::from_str(&json).unwrap();
    value["socket_offsets"][0]["translation"][0] = serde_json::json!(9.5);
    let edited_json = serde_json::to_string(&value).unwrap();
    let rebuilt = reencode_asset_to_chunk(
        AssetKind::Character,
        original,
        edited_json.as_bytes(),
        Endian::Little,
        None,
        None,
    )
    .unwrap();
    assert_ne!(original.as_slice(), rebuilt.as_slice());
    let exported = export_asset_to_json(AssetKind::Character, &rebuilt, "fixture").unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&exported).unwrap();
    let x = parsed["socket_offsets"][0]["translation"][0]
        .as_f64()
        .unwrap();
    assert!((x - 9.5).abs() < 0.001);
}

#[test]
fn attachment_v2_roundtrip() {
    roundtrip(
        AssetKind::Attachment,
        include_bytes!("fixtures/attachment.bin"),
    );
}
