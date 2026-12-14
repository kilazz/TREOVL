use super::*;

#[test]
fn mesh_identity_keys_stop_at_the_stored_length() {
    let first = b"[CAT]MESH\\391";
    // Padded so that its length's low byte is the ASCII digit '0': the old
    // text scan glued that byte to the previous id ("MESH\3910").
    let mut second = b"[CAT]MESH\\3924".to_vec();
    second.resize(0x30, b' ');
    let mut data = Vec::new();
    data.extend_from_slice(&(first.len() as u32).to_le_bytes());
    data.extend_from_slice(first);
    data.extend_from_slice(&(second.len() as u32).to_le_bytes());
    data.extend_from_slice(&second);
    assert_eq!(
        mesh_identity_keys(&data),
        vec![
            "[CAT]MESH\\391".to_string(),
            String::from_utf8(second).unwrap()
        ]
    );
}

#[test]
fn kind_names_map_to_browser_classes() {
    assert_eq!(
        LibraryKind::from_kind_name("Static Mesh"),
        LibraryKind::Mesh
    );
    assert_eq!(
        LibraryKind::from_kind_name("Animation Clip"),
        LibraryKind::Animation
    );
    assert_eq!(
        LibraryKind::from_kind_name("Particle System / VFX"),
        LibraryKind::Vfx
    );
    assert_eq!(LibraryKind::from_kind_name("unknown"), LibraryKind::Other);
}

#[test]
#[ignore = "scans the whole game library; run with --ignored and TREOVL_TEST_GAME"]
fn shipped_characters_are_indexed() {
    let root = treovl_base::data::test_game_root();
    if !AssetLibrary::extract_root(&root).is_dir() {
        return;
    }
    let Ok(lib) = AssetLibrary::scan(&root) else {
        return;
    };
    assert!(
        lib.characters.len() > 100,
        "only {} characters",
        lib.characters.len()
    );
    assert!(lib.characters.iter().any(|c| !c.mesh_parts.is_empty()));
}

#[test]
#[ignore = "scans the whole game library; run with --ignored and TREOVL_TEST_GAME"]
fn global_template_index_resolves_markers_without_dependency_slots() {
    let root = treovl_base::data::test_game_root();
    let level = root.join("Maps/domain_01/Sub 01 - Slave Camp/SlaveCamp.omp");
    if !AssetLibrary::extract_root(&root).is_dir() || !level.is_file() {
        return;
    }
    let scan_started = std::time::Instant::now();
    let (Ok(bytes), Ok(lib)) = (std::fs::read(&level), AssetLibrary::scan(&root)) else {
        return;
    };
    let scan_secs = scan_started.elapsed().as_secs_f32();
    let deps = crate::engine::assets::world::map::parse_omp_dependencies(&bytes);
    let index_started = std::time::Instant::now();
    let index = lib.build_object_template_index(&deps);
    let index_secs = index_started.elapsed().as_secs_f32();
    let global_started = std::time::Instant::now();
    let global = lib.build_global_template_index();
    let global_secs = global_started.elapsed().as_secs_f32();
    let instances =
        crate::engine::assets::world::map::extract_map_instances(&bytes).unwrap_or_default();
    let with_ref = instances
        .iter()
        .filter(|inst| inst.template_ref.is_some())
        .count();
    let resolved = instances
        .iter()
        .filter(|inst| inst.template_ref.and_then(|key| index.get(&key)).is_some())
        .count();
    println!(
        "SLAVE_CAMP template_ref={} resolved={} index={} global={} scan={:.1}s index={:.1}s global={:.1}s",
        with_ref,
        resolved,
        index.len(),
        global.len(),
        scan_secs,
        index_secs,
        global_secs
    );
    assert!(global.len() > 100, "only {} global templates", global.len());
    assert!(
        resolved > 0,
        "no marker resolved through the template index"
    );
}

#[test]
#[ignore = "scans the whole game library; run with --ignored and TREOVL_TEST_GAME"]
fn actor_markers_resolve_to_characters() {
    let root = treovl_base::data::test_game_root();
    let level = root.join("Maps/PlayerMap.omp");
    if !AssetLibrary::extract_root(&root).is_dir() || !level.is_file() {
        return;
    }
    let (Ok(bytes), Ok(lib)) = (std::fs::read(&level), AssetLibrary::scan(&root)) else {
        return;
    };
    let Ok(instances) = crate::engine::assets::world::map::extract_map_instances(&bytes) else {
        return;
    };
    let markers: Vec<_> = instances
        .iter()
        .filter(|inst| {
            let category = inst.category.to_ascii_lowercase();
            category.contains("actor")
                || category.contains("enemy")
                || category.contains("dwarf")
                || category.contains("player")
        })
        .collect();
    let resolved = markers
        .iter()
        .filter(|inst| {
            lib.resolve_character(&inst.name, &inst.category, inst.group_name.as_deref())
                .is_some()
        })
        .count();
    assert!(!markers.is_empty());
    assert!(resolved > 0, "no actor markers resolved");
    let mut loaded_parts = 0usize;
    for inst in markers.iter().take(20) {
        let Some(character) =
            lib.resolve_character(&inst.name, &inst.category, inst.group_name.as_deref())
        else {
            continue;
        };
        let project_dir = std::path::Path::new(&character.source_file)
            .parent()
            .and_then(Path::parent)
            .and_then(Path::parent);
        for binding in &character.mesh_parts {
            let Some(asset) = lib.resolve(&binding.part_name, None) else {
                continue;
            };
            let Some(bytes) = lib.read_asset(asset) else {
                continue;
            };
            if crate::engine::project::load_mesh_with_smart_texture(
                &bytes,
                &binding.part_name,
                project_dir,
            )
            .is_some()
            {
                loaded_parts += 1;
            }
        }
    }
    assert!(loaded_parts > 0, "no character mesh parts loaded");
    println!(
        "resolved {resolved}/{} actor markers, {loaded_parts} mesh parts loadable",
        markers.len()
    );
}

#[test]
#[ignore = "scans the whole game library; run with --ignored and TREOVL_TEST_GAME"]
fn shipped_level_meshes_resolve_through_library() {
    let root = treovl_base::data::test_game_root();
    let level = root.join("Maps/PlayerMap.omp");
    if !AssetLibrary::extract_root(&root).is_dir() || !level.is_file() {
        return;
    }
    let (Ok(bytes), Ok(lib)) = (std::fs::read(&level), AssetLibrary::scan(&root)) else {
        return;
    };
    let Ok(instances) = crate::engine::assets::world::map::extract_map_instances(&bytes) else {
        return;
    };
    let resolved = instances
        .iter()
        .filter(|inst| lib.resolve(&inst.mesh_ref, inst.mesh_ref_ids).is_some())
        .count();
    assert!(instances.len() > 100);
    assert!(
        resolved > 0,
        "library resolved no meshes out of {}",
        instances.len()
    );
    println!("library resolved {resolved}/{} instances", instances.len());
    for inst in instances
        .iter()
        .filter(|inst| lib.resolve(&inst.mesh_ref, inst.mesh_ref_ids).is_none())
        .take(5)
    {
        println!(
            "  unresolved: {} [{}] ids={:?}",
            inst.name, inst.mesh_ref, inst.mesh_ref_ids
        );
    }
}

#[test]
fn resolves_by_name_and_chunk_id() {
    let mut lib = AssetLibrary::default();
    lib.insert(LibraryAsset {
        identity: "meshes/foo".into(),
        display_name: "Foo_Bar".into(),
        kind: LibraryKind::Mesh,
        project: "Test".into(),
        chunk: "chunk_0005_id0xA.bin".into(),
        chunk_path: PathBuf::from("chunk_0005_id0xA.bin"),
        leaf_path: String::new(),
        key: String::new(),
        category: String::new(),
        source: String::new(),
        chunk_index: Some(5),
        chunk_id: Some(10),
        backing: AssetBacking::File,
    });
    assert_eq!(
        lib.resolve("foo bar", None).map(|a| a.project.as_str()),
        Some("Test")
    );
    assert_eq!(
        lib.resolve("missing", Some([99, 10, 0]))
            .map(|a| a.project.as_str()),
        Some("Test")
    );
}

#[cfg(test)]
mod resolution_audit {
    use super::*;

    #[test]
    #[ignore = "scans the whole game library"]
    fn omp_resolution_audit() {
        let root = treovl_base::data::test_game_root();
        let lib = AssetLibrary::scan_unpacked(&root.join("Extract")).unwrap();
        let omp = std::fs::read(root.join("Maps/Tower/Tower_Spawnpit.omp")).unwrap();
        let insts = crate::engine::assets::world::map::extract_map_instances(&omp).unwrap();
        let mut checked = 0usize;
        for inst in insts.iter().filter(|i| !i.mesh_ref.is_empty()) {
            let name_hit = lib
                .by_name
                .get(&normalize_asset_tag(&inst.mesh_ref))
                .map(|i| lib.assets[*i].chunk_path.clone());
            let id_hit = lib
                .resolve(&inst.mesh_ref, inst.mesh_ref_ids)
                .map(|a| a.chunk_path.clone());
            if name_hit.is_some() || id_hit.is_some() {
                println!(
                    "RES_AUDIT ref={} ids={:?} by_name={:?} by_resolve={:?}",
                    inst.mesh_ref, inst.mesh_ref_ids, name_hit, id_hit
                );
                checked += 1;
            }
            if checked >= 12 {
                break;
            }
        }
    }
}
