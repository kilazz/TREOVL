#![cfg(feature = "shipped-tests")]
//! Opt-in integration tests over a real Overlord installation.
//! Run with: cargo test --workspace --features shipped-tests
//! Set TREOVL_TEST_GAME if the game is not at the default path.

#[test]
fn object_template_index_resolves_shipped_markers() {
    let root = treovl_base::data::test_game_root();
    if !root.join("Extract").is_dir() {
        return;
    }
    let Ok(data) = std::fs::read(root.join("Maps/PlayerMap.omp")) else {
        return;
    };
    let Ok(lib) = TREOVL::engine::project::AssetLibrary::scan(&root) else {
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
    let root = treovl_base::data::test_game_root();
    if !root.join("Maps").is_dir() {
        return;
    }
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
fn vfx_graphs_export_emitters() {
    let root = treovl_base::data::test_game_root();
    if !root.join("Extract").is_dir() {
        return;
    }
    let Ok(lib) = TREOVL::engine::project::AssetLibrary::scan(&root) else {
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
fn omp_environment_preset_resolves_from_library() {
    let root = treovl_base::data::test_game_root();
    if !root.join("Extract").is_dir() {
        return;
    }
    let Ok(data) = std::fs::read(root.join("Maps/PlayerMap.omp")) else {
        return;
    };
    let Ok(lib) = TREOVL::engine::project::AssetLibrary::scan(&root) else {
        return;
    };
    let pkg = TREOVL::engine::assets::world::map::parse_omp_package(&data).expect("parse OMP");
    let name = pkg
        .environment
        .night_preset
        .as_deref()
        .or(pkg.environment.day_preset.as_deref())
        .expect("map names an environment preset");
    let id = pkg
        .environment
        .night_preset_id
        .or(pkg.environment.day_preset_id);
    let preset = TREOVL::engine::assets::world::map::load_environment_preset(&lib, name, id)
        .unwrap_or_else(|| panic!("preset {name:?} ({id:?}) did not resolve"));
    assert!(
        preset.light0_dir.iter().any(|v| v.abs() > 1e-6),
        "preset {name} carries no first light direction"
    );
    if let Some(id) = id {
        assert_eq!(preset.id, id, "resolved preset id differs");
    }
    // Every shipped map of the installation: which presets carry a sky grid
    // and fog, so the viewport environment is not silently empty.
    let mut maps = Vec::new();
    let mut scan = vec![root.join("Maps")];
    while let Some(dir) = scan.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                scan.push(path);
            } else if path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("omp"))
            {
                maps.push(path);
            }
        }
    }
    let (mut resolved, mut with_sky, mut with_fog) = (0usize, 0usize, 0usize);
    for path in &maps {
        let Ok(bytes) = std::fs::read(path) else {
            continue;
        };
        let Ok(pkg) = TREOVL::engine::assets::world::map::parse_omp_package(&bytes) else {
            continue;
        };
        let name = pkg
            .environment
            .night_preset
            .as_deref()
            .or(pkg.environment.day_preset.as_deref())
            .unwrap_or_default();
        let id = pkg
            .environment
            .night_preset_id
            .or(pkg.environment.day_preset_id);
        let Some(preset) =
            TREOVL::engine::assets::world::map::load_environment_preset(&lib, name, id)
        else {
            continue;
        };
        resolved += 1;
        if preset.sky.iter().any(|cell| cell.iter().any(|v| *v > 0.0)) {
            with_sky += 1;
        }
        if preset.fog_end > preset.fog_start {
            with_fog += 1;
        }
    }
    println!(
        "environment presets resolved: {resolved}, with sky: {with_sky}, with fog: {with_fog}"
    );
    assert!(with_sky > 0, "no shipped preset carries a sky grid");

    // Influencer zones: entities whose template is an environment influencer.
    let catalog = lib.build_object_template_catalog(&[]);
    let (mut zones, mut zones_with_preset) = (0usize, 0usize);
    for path in &maps {
        let Ok(bytes) = std::fs::read(path) else {
            continue;
        };
        let Ok(instances) = TREOVL::engine::assets::world::map::extract_map_instances(&bytes)
        else {
            continue;
        };
        for inst in instances {
            let Some(template) = inst.template_id else {
                continue;
            };
            let Some(&preset) = catalog.environment_influencers.get(&template) else {
                continue;
            };
            zones += 1;
            if preset != 0 && catalog.environment_presets.contains_key(&preset) {
                zones_with_preset += 1;
            }
        }
    }
    println!("environment zones: {zones} ({zones_with_preset} with a resolved preset)");
    assert!(zones > 0, "no environment influencer entity in the maps");
    assert!(zones_with_preset > 0, "no zone preset resolved");
}

#[test]
fn water_basins_stay_below_stored_water_levels() {
    let root = treovl_base::data::test_game_root();
    let maps_dir = root.join("Maps");
    if !maps_dir.is_dir() {
        return;
    }
    let mut files = Vec::new();
    let mut scan = vec![maps_dir];
    while let Some(dir) = scan.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                scan.push(path);
            } else if path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("omp"))
            {
                files.push(path);
            }
        }
    }
    assert!(!files.is_empty(), "no shipped maps found");
    // A full pass takes minutes in a debug build; by default validate a few
    // maps and let TREOVL_SWEEP_ALL=1 run every one of them.
    let sweep_all = std::env::var("TREOVL_SWEEP_ALL").is_ok_and(|v| v == "1");
    let mut with_level = 0usize;
    let mut with_basins = 0usize;
    let mut validated = 0usize;
    for (processed, path) in files.into_iter().enumerate() {
        if !sweep_all && (validated >= 3 || processed >= 6) {
            break;
        }
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        let offset = TREOVL::engine::assets::world::map::find_omp_master_table_offset(&bytes);
        let Ok((_, elements)) = TREOVL::engine::assets::parse_chunk_elements(&bytes[offset..])
        else {
            continue;
        };
        let Some((_, terrain)) = elements.iter().find(|(id, _)| *id == 20) else {
            continue;
        };
        let Ok(geometry) = TREOVL::engine::assets::world::terrain::parse_terrain_geometry(terrain)
        else {
            continue;
        };
        if geometry.has_water_level {
            with_level += 1;
            validated += 1;
            for basin in geometry.water_basins() {
                assert!(
                    basin.level <= geometry.water_level + 1e-4,
                    "{}: basin at {} above stored water level {}",
                    path.display(),
                    basin.level,
                    geometry.water_level
                );
            }
        } else {
            let basins = geometry.water_basins();
            if !basins.is_empty() {
                with_basins += 1;
            }
        }
    }
    assert!(with_level > 0, "no shipped map carried a water level");
    println!(
        "maps with water level validated: {with_level}; without level but with basins: {with_basins}"
    );
}

#[test]
fn map_states_parse_from_shipped_maps() {
    let root = treovl_base::data::test_game_root();
    let maps_dir = root.join("Maps");
    if !maps_dir.is_dir() {
        return;
    }
    let mut files = Vec::new();
    let mut scan = vec![maps_dir];
    while let Some(dir) = scan.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                scan.push(path);
            } else if path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("omp"))
            {
                files.push(path);
            }
        }
    }
    let mut states = 0usize;
    let mut layers = 0usize;
    for path in files {
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        for state in TREOVL::engine::assets::world::map::parse_map_states(&bytes) {
            states += 1;
            layers += state.layers.len();
            assert!(!state.name.is_empty(), "{}: unnamed state", path.display());
        }
    }
    println!("map states: {states} with {layers} layer rows");
    assert!(
        states > 100,
        "only {states} map states over the installation"
    );
}

#[test]
fn cutscene_camera_references_resolve_to_map_cameras() {
    let root = treovl_base::data::test_game_root();
    let maps_dir = root.join("Maps");
    if !maps_dir.is_dir() {
        return;
    }
    let mut files = Vec::new();
    let mut scan = vec![maps_dir];
    while let Some(dir) = scan.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                scan.push(path);
            } else if path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("omp"))
            {
                files.push(path);
            }
        }
    }
    let mut cameras = 0usize;
    let mut checked = 0usize;
    let mut map_shots = 0usize;
    for path in files {
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        if let Ok(pkg) = TREOVL::engine::assets::world::map::parse_omp_package(&bytes)
            && let Some(shot) = &pkg.camera_shot
        {
            assert!(
                shot.forward.iter().any(|v| v.abs() > 1e-6),
                "{}: map camera has no forward vector",
                path.display()
            );
            map_shots += 1;
        }
        let map_cameras = TREOVL::engine::assets::world::map::parse_map_cameras(&bytes);
        cameras += map_cameras.len();
        let cutscenes = TREOVL::engine::assets::world::map::extract_all_cutscenes(&bytes);
        for sequence in &cutscenes {
            for event in &sequence.events {
                for track in &event.tracks {
                    if let Some(id) = track.camera_id.filter(|id| *id != 0) {
                        assert!(
                            map_cameras.iter().any(|camera| camera.id == id),
                            "{}: cutscene camera {id} has no record",
                            path.display()
                        );
                        checked += 1;
                    }
                }
            }
        }
    }
    println!(
        "map cameras: {cameras}, map camera shots: {map_shots}, cutscene camera references checked: {checked}"
    );
    assert!(
        cameras > 100,
        "only {cameras} map cameras over the installation"
    );
    assert!(map_shots > 30, "only {map_shots} maps carry a camera shot");
    assert!(checked > 0, "no cutscene camera reference was checked");
}

#[test]
fn map_scripts_and_stage_scripts_parse() {
    let root = treovl_base::data::test_game_root();
    if !root.join("Maps").is_dir() {
        return;
    }
    let mut scripts = 0usize;
    let mut with_bytecode = 0usize;
    let mut stages = 0usize;
    let mut stage_pieces = 0usize;
    for rel in [
        "Maps/PlayerMap.omp",
        "Maps/domain_01/Main Domain/HalflingMain.omp",
        "Maps/domain_01/Sub 01 - Slave Camp/SlaveCamp.omp",
        "Maps/Tower/Tower.omp",
    ] {
        let Ok(bytes) = std::fs::read(root.join(rel)) else {
            continue;
        };
        let parsed = TREOVL::engine::assets::world::map::parse_map_scripts(&bytes);
        scripts += parsed.len();
        with_bytecode += parsed
            .iter()
            .filter(|script| !script.bytecode.is_empty())
            .count();
        let Ok(map) = TREOVL::engine::assets::world::map::parse_omp_map_model(&bytes) else {
            continue;
        };
        let laid = TREOVL::engine::assets::world::map::stage_scripts(&map, &Default::default());
        stages += laid.len();
        stage_pieces += laid.iter().map(|stage| stage.pieces.len()).sum::<usize>();
    }
    println!(
        "scripts: {scripts} ({with_bytecode} with bytecode), stage scripts: {stages} ({stage_pieces} pieces)"
    );
    assert!(scripts > 0, "no map script parsed");
    assert!(with_bytecode > 0, "no script carried Lua byte code");
    assert!(stages > 0, "no stage script found in the sampled maps");
}

#[test]
fn omp_navigation_fields_are_plausible_across_maps() {
    let root = treovl_base::data::test_game_root();
    if !root.join("Maps").is_dir() {
        return;
    }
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
            // fields 22/23 are the navigation coordinates (i32) of the entity
            for tag in [spawner.tag22, spawner.tag23].into_iter().flatten() {
                let value = tag as i32;
                assert!(
                    (-1..100_000).contains(&value),
                    "{rel}: navigation coordinate {value} out of range"
                );
                seen += 1;
            }
        }
    }
    assert!(seen > 100, "only {seen} navigation coordinate observations");
}
