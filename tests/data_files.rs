//! Validates the JSON data tables that replaced hardcoded asset schemas.

use TREOVL::engine::assets::field_schema::{
    Confidence, field_meaning, material_template, projectile_template,
};
use TREOVL::engine::assets::media::facefx_mapping::FACEFX_RIG_MAPPINGS;
use TREOVL::engine::assets::sniffer::AssetKind;
use TREOVL::engine::assets::sniffer::sniff_asset;

#[test]
fn facefx_rig_table_has_all_shipped_rigs() {
    assert_eq!(FACEFX_RIG_MAPPINGS.len(), 3);
    let names: Vec<&str> = FACEFX_RIG_MAPPINGS
        .iter()
        .map(|rig| rig.rig.as_str())
        .collect();
    assert!(names.contains(&"minionmaster"));
    assert!(names.contains(&"scarecrow"));
    assert!(names.contains(&"expansion"));
    for rig in FACEFX_RIG_MAPPINGS.iter() {
        assert!(!rig.rest_bones.is_empty(), "{} has no rest bones", rig.rig);
        assert!(!rig.mappings.is_empty(), "{} has no curves", rig.rig);
        for curve in &rig.mappings {
            assert!(
                !curve.bones.is_empty(),
                "{} / {} has no bones",
                rig.rig,
                curve.curve
            );
        }
    }
}

#[test]
fn field_schema_keeps_confidence_and_known_type_ids() {
    let resource = field_meaning(None, None, 20).expect("tag 20");
    assert_eq!(resource.name, "resource_tag");
    assert_eq!(resource.confidence, Confidence::Observed);

    let inferred = field_meaning(Some("TREProjectile"), Some(0x0046304A), 32).expect("tag 32");
    assert_eq!(inferred.name, "collision_type");
    assert_eq!(inferred.confidence, Confidence::Inferred);

    assert_eq!(
        projectile_template(Some(0x00463013)),
        TREOVL::engine::assets::field_schema::ProjectileTemplate::Switch
    );
    assert_eq!(
        material_template(Some(0x00410636)),
        TREOVL::engine::assets::field_schema::MaterialTemplate::Helmet
    );
}

#[test]
fn object_kind_labels_resolve_from_data() {
    // A minimal typed container with the point-light type id.
    let mut chunk = vec![0u8; 32];
    chunk[0..4].copy_from_slice(&0x00462107u32.to_le_bytes());
    let sniffed = sniff_asset(&chunk, "chunk_0001_id0x0.bin");
    assert_eq!(sniffed.kind, AssetKind::Object);
    assert!(sniffed.kind_name.contains("Point Light"));
}

#[test]
fn character_hint_rules_are_present() {
    let text = include_str!("../crates/treovl-core/assets/character_hints.json");
    let json: serde_json::Value = serde_json::from_str(text).expect("character hints JSON");
    let rules = json["rules"].as_array().expect("rules array");
    assert!(rules.len() >= 8);
    assert!(rules.iter().any(|rule| rule["character"] == "fallen"));
    assert!(
        rules
            .iter()
            .any(|rule| rule["character"] == "minion master")
    );
}

#[test]
fn marker_visual_categories_are_present() {
    let text = include_str!("../crates/treovl-imgui/assets/marker_visuals.json");
    let json: serde_json::Value = serde_json::from_str(text).expect("marker visuals JSON");
    assert!(json["default"]["size"].as_f64().is_some_and(|v| v > 0.0));
    for name in ["Entity", "PlacementObject", "Mechanism", "PropObject"] {
        assert!(
            json["categories"][name]["size"]
                .as_f64()
                .is_some_and(|v| v > 0.0),
            "missing visual for {name}"
        );
    }
}

#[test]
fn object_template_index_resolves_shipped_markers() {
    let root = std::env::var("TREOVL_TEST_GAME")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| {
            std::path::PathBuf::from("E:/Games/SteamLibrary/steamapps/common/Overlord")
        });
    if !root.join("Resources/zzzzzzzz/game").is_dir() {
        return;
    }
    let Ok(data) = std::fs::read(root.join("Maps/PlayerMap.omp")) else {
        return;
    };
    let Ok(lib) = TREOVL::engine::project::AssetLibrary::scan(&root.join("Resources")) else {
        return;
    };
    use TREOVL::engine::assets::world::map::{parse_omp_dependencies, parse_omp_spawners};
    let index = lib.build_object_template_index(&parse_omp_dependencies(&data));
    let hits = parse_omp_spawners(&data)
        .iter()
        .filter(|spawner| {
            spawner
                .template_ref
                .is_some_and(|key| index.contains_key(&key))
        })
        .count();
    assert!(
        hits > 100,
        "only {hits} markers resolved to template meshes"
    );
}
#[test]
fn omp_environment_tables_parse() {
    let root = std::env::var("TREOVL_TEST_GAME")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| {
            std::path::PathBuf::from("E:/Games/SteamLibrary/steamapps/common/Overlord")
        });
    let Ok(data) = std::fs::read(root.join("Maps/PlayerMap.omp")) else {
        return;
    };
    let parsed = TREOVL::engine::assets::world::map::parse_omp_package(&data).expect("parse OMP");
    assert!(
        parsed
            .environment
            .terrain_textures
            .as_deref()
            .is_some_and(|s| s.contains("Terrain") && s.contains("Dwarf"))
    );
    assert!(
        parsed
            .environment
            .day_preset
            .as_deref()
            .is_some_and(|s| s.contains("Default"))
    );
    assert_eq!(parsed.environment.dependency_table.len(), 11);
}
#[test]
fn marker_visual_shapes_are_configured() {
    let text = include_str!("../crates/treovl-imgui/assets/marker_visuals.json");
    let json: serde_json::Value = serde_json::from_str(text).expect("marker visuals JSON");
    for kind in ["Vfx", "Light", "Other"] {
        let shape = json["shapes"][kind].as_str().unwrap_or_default();
        assert!(
            matches!(shape, "box" | "octa" | "tetra"),
            "bad shape for {kind}"
        );
    }
}
#[test]
fn vfx_graphs_export_emitters() {
    let root = std::env::var("TREOVL_TEST_GAME")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| {
            std::path::PathBuf::from("E:/Games/SteamLibrary/steamapps/common/Overlord")
        });
    if !root.join("Resources/zzzzzzzz/game").is_dir() {
        return;
    }
    let Ok(lib) = TREOVL::engine::project::AssetLibrary::scan(&root.join("Resources")) else {
        return;
    };
    use TREOVL::engine::assets::vfx::export_vfx_to_json;
    use TREOVL::engine::project::LibraryKind;
    let Some(vfx) = lib.assets.iter().find(|a| a.kind == LibraryKind::Vfx) else {
        return;
    };
    let Ok(bytes) = std::fs::read(&vfx.chunk_path) else {
        return;
    };
    let Ok(text) = export_vfx_to_json(&bytes) else {
        return;
    };
    let json: serde_json::Value = serde_json::from_str(&text).expect("VFX graph JSON");
    assert!(
        json["emitters"]
            .as_array()
            .is_some_and(|list| !list.is_empty())
    );
}

#[test]
fn omp_tags_22_23_use_small_pool_bytes_across_maps() {
    let root = std::env::var("TREOVL_TEST_GAME")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| {
            std::path::PathBuf::from("E:/Games/SteamLibrary/steamapps/common/Overlord")
        });
    use TREOVL::engine::assets::world::map::parse_omp_spawners;
    let maps = [
        "Maps/PlayerMap.omp",
        "Maps/domain_01/Sub 01 - Slave Camp/SlaveCamp.omp",
        "Maps/domain_01/Sub 03 - Hell's Kitchen/HellsKitchen.omp",
        "Expansion/RaisingHellPack/Maps/domain_01/Main Domain/Exp - HalflingMain.omp",
    ];
    let mut seen = 0;
    for rel in maps {
        let Ok(data) = std::fs::read(root.join(rel)) else {
            continue;
        };
        for spawner in parse_omp_spawners(&data) {
            for tag in [spawner.tag22, spawner.tag23].into_iter().flatten() {
                assert!(
                    tag >> 8 <= 3,
                    "{rel}: tag {tag:#x} has an unexpected high byte"
                );
                seen += 1;
            }
        }
    }
    assert!(seen > 100, "only {seen} tag observations");
}

