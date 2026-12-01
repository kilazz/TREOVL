use TREOVL::engine::assets::codec::{export_asset_to_json, reencode_asset_to_chunk};
use TREOVL::engine::assets::sniffer::AssetKind;
use TREOVL::engine::format::Endian;
use treovl_base::format::write_length_prefixed_string;
use treovl_base::{build_chunk_from_elements, build_typed_container};

/// Synthetic typed container; no game assets are needed for roundtrip tests.
fn synthetic(type_id: u32) -> Vec<u8> {
    build_typed_container(
        type_id,
        &[
            (20, write_length_prefixed_string("Synthetic")),
            (21, 7u32.to_le_bytes().to_vec()),
            (22, 1.5f32.to_le_bytes().to_vec()),
        ],
    )
}

/// Parameter descriptors are plain chunk lists, not typed containers.
fn synthetic_parameter() -> Vec<u8> {
    build_chunk_from_elements(
        false,
        &[
            (20, write_length_prefixed_string("7")),
            (21, vec![1, 1, 0, 0]),
            (30, vec![1, 1, 0, 0]),
        ],
    )
}

/// Character with one synthetic attachment socket (TattachPointList layout).
fn synthetic_character_with_socket() -> Vec<u8> {
    let pos = [0.0526f32, 0.9906, -0.2275];
    let rot = [-0.1021f32, -0.0420, 0.0304, 0.9934];
    let pos_bytes: Vec<u8> = pos.iter().flat_map(|v| v.to_le_bytes()).collect();
    let rot_bytes: Vec<u8> = rot.iter().flat_map(|v| v.to_le_bytes()).collect();
    let socket = build_typed_container(
        0x0046105A,
        &[
            (30, pos_bytes),
            (31, vec![0u8; 12]),
            (32, 17u32.to_le_bytes().to_vec()),
            (34, rot_bytes),
            (35, write_length_prefixed_string("Hookup00_01")),
        ],
    );
    let sub = build_chunk_from_elements(true, &[(0, socket)]);
    let attachments = build_chunk_from_elements(false, &[(10, vec![1, 0, 0, 0]), (1, sub)]);
    build_typed_container(
        0x00464003,
        &[
            (20, write_length_prefixed_string("SyntheticActor")),
            (128, attachments),
        ],
    )
}

fn roundtrip(kind: AssetKind, bytes: &[u8]) {
    let json = export_asset_to_json(kind, bytes, "synthetic").expect("export");
    assert!(json.contains("\"format_version\": 2"));
    assert!(json.contains("\"semantic_view\""));
    let rebuilt = reencode_asset_to_chunk(kind, bytes, json.as_bytes(), Endian::Little, None, None)
        .expect("import");
    assert_eq!(bytes, rebuilt, "roundtrip mismatch for {:?}", kind);
}

#[test]
fn material_v2_roundtrip() {
    roundtrip(AssetKind::Material, &synthetic(0x0041060F));
}

#[test]
fn projectile_v2_roundtrip() {
    roundtrip(AssetKind::Projectile, &synthetic(0x00463006));
}

#[test]
fn object_v2_roundtrip() {
    roundtrip(AssetKind::Object, &synthetic(0x0041004B));
}

#[test]
fn parameter_v2_roundtrip() {
    roundtrip(AssetKind::Parameter, &synthetic_parameter());
}

#[test]
fn event_v2_roundtrip() {
    roundtrip(AssetKind::Event, &synthetic(0x040000B0));
}

#[test]
fn character_v2_roundtrip() {
    roundtrip(AssetKind::Character, &synthetic(0x00464003));
}

#[test]
fn attachment_v2_roundtrip() {
    roundtrip(AssetKind::Attachment, &synthetic(0x00462017));
}

#[test]
fn projectile_semantic_override_chunks_bytes() {
    let original = synthetic(0x00463006);
    let json = export_asset_to_json(AssetKind::Projectile, &original, "synthetic").unwrap();
    let mut value: serde_json::Value = serde_json::from_str(&json).unwrap();
    value["semantic_view"]["identity"]["projectile_name"]["value"] =
        serde_json::json!("Edited Bolt");
    let edited_json = serde_json::to_string(&value).unwrap();
    let rebuilt = reencode_asset_to_chunk(
        AssetKind::Projectile,
        &original,
        edited_json.as_bytes(),
        Endian::Little,
        None,
        None,
    )
    .unwrap();
    assert_ne!(original, rebuilt);
    let exported = export_asset_to_json(AssetKind::Projectile, &rebuilt, "synthetic").unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&exported).unwrap();
    assert_eq!(
        parsed["semantic_view"]["identity"]["projectile_name"]["value"].as_str(),
        Some("Edited Bolt")
    );
}

#[test]
fn character_socket_override_chunks_bytes() {
    let original = synthetic_character_with_socket();
    let json = export_asset_to_json(AssetKind::Character, &original, "synthetic").unwrap();
    let mut value: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert!(
        value["socket_offsets"]
            .as_array()
            .map(|a| !a.is_empty())
            .unwrap_or(false),
        "no socket_offsets in synthetic character export"
    );
    value["socket_offsets"][0]["translation"][0] = serde_json::json!(9.5);
    let edited_json = serde_json::to_string(&value).unwrap();
    let rebuilt = reencode_asset_to_chunk(
        AssetKind::Character,
        &original,
        edited_json.as_bytes(),
        Endian::Little,
        None,
        None,
    )
    .unwrap();
    assert_ne!(original, rebuilt);
    let exported = export_asset_to_json(AssetKind::Character, &rebuilt, "synthetic").unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&exported).unwrap();
    let x = parsed["socket_offsets"][0]["translation"][0]
        .as_f64()
        .unwrap();
    assert!((x - 9.5).abs() < 0.001);
}
