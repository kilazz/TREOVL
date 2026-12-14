use super::*;
use crate::engine::assets::{build_chunk_from_elements, build_typed_container};
use crate::engine::format::write_length_prefixed_string;

fn rec(chunk: &str, flag: [u8; 4], name: &str) -> Record {
    Record {
        chunk: chunk.to_string(),
        flag,
        name: name.to_string(),
        ..Record::default()
    }
}

fn list(elements: Vec<(u32, Vec<u8>)>) -> Vec<u8> {
    build_chunk_from_elements(false, &elements)
}

#[test]
fn locate_finds_chunk() {
    let p = Pack {
        records: vec![rec("MESH\\1", record_class::K_MESH, "foo")],
    };
    let l = GeometryLoader::new(vec![p], DanglingReference::MatchByName);
    let loc = l.locate("MESH\\1").unwrap();
    assert_eq!(loc.pack, 0);
    assert_eq!(loc.record, 0);
}

#[test]
fn locate_missing() {
    let p = Pack { records: vec![] };
    let l = GeometryLoader::new(vec![p], DanglingReference::MatchByName);
    assert!(l.locate("nope").is_none());
}

struct Source(Vec<usize>);
impl PackSource for Source {
    fn pack_for(&self, chunk: &str) -> Option<usize> {
        (!chunk.is_empty()).then_some(self.0[0])
    }
}

#[test]
fn match_by_name_single_candidate() {
    let p = Pack {
        records: vec![
            rec("MAT\\9", record_class::K_MESH, "mat"),
            rec("MAT\\7", [8, 6, 65, 0], "mat"),
        ],
    };
    let l = GeometryLoader::new(vec![p], DanglingReference::MatchByName)
        .with_source(Box::new(Source(vec![0])));
    let owner = Located { pack: 0, record: 1 };
    let hit = l.match_by_name(&owner, "GHOST", "mat", record_class::is_material);
    assert!(hit.is_some());
    assert_eq!(hit.unwrap().record, 1);
}

#[test]
fn match_by_name_ambiguous_returns_none() {
    let p = Pack {
        records: vec![
            rec("M1", [8, 6, 65, 0], "mat"),
            rec("M2", [10, 6, 65, 0], "mat"),
        ],
    };
    let l = GeometryLoader::new(vec![p], DanglingReference::MatchByName)
        .with_source(Box::new(Source(vec![0])));
    let owner = Located { pack: 0, record: 0 };
    let hit = l.match_by_name(&owner, "GHOST", "mat", record_class::is_material);
    assert!(hit.is_none());
}

#[test]
fn match_by_name_disabled() {
    let p = Pack {
        records: vec![rec("M1", [8, 6, 65, 0], "mat")],
    };
    let l = GeometryLoader::new(vec![p], DanglingReference::LeaveEmpty);
    let owner = Located { pack: 0, record: 0 };
    let hit = l.match_by_name(&owner, "GHOST", "mat", record_class::is_material);
    assert!(hit.is_none());
}

#[test]
fn match_by_name_resolving_chunk_returns_none() {
    let p = Pack {
        records: vec![
            rec("GHOST", record_class::K_MESH, "mat"),
            rec("M1", [8, 6, 65, 0], "mat"),
        ],
    };
    let l = GeometryLoader::new(vec![p], DanglingReference::MatchByName)
        .with_source(Box::new(Source(vec![0])));
    let owner = Located { pack: 0, record: 1 };
    let hit = l.match_by_name(&owner, "GHOST", "mat", record_class::is_material);
    assert!(hit.is_none());
}

#[test]
fn filters() {
    let p = Pack {
        records: vec![
            rec("MESH\\1", record_class::K_MESH, "a"),
            rec("MODEL\\1", record_class::K_MODEL, "b"),
            rec("MAT\\1", [8, 6, 65, 0], "c"),
        ],
    };
    let l = GeometryLoader::new(vec![p], DanglingReference::MatchByName);
    assert_eq!(l.meshes().len(), 1);
    assert_eq!(l.models().len(), 1);
    assert_eq!(l.materials().len(), 1);
}

#[test]
fn parses_material_slots_scalars_and_flags() {
    let slot = list(vec![
        (20, write_length_prefixed_string("[]TEX\\3")),
        (21, write_length_prefixed_string("Green.DDS")),
    ]);
    let bytes = build_typed_container(
        0,
        &[
            (30, slot),
            (40, vec![0x06]),
            (42, 2.5f32.to_le_bytes().to_vec()),
            (44, vec![0]),
        ],
    );
    let material = parse_material(&bytes, "[BUG]MAT\\9", "Bug", 36).expect("material");
    assert_eq!(material.shader_class, 36);
    assert_eq!(material.flags, Some(0x06));
    assert_eq!(material.textures.len(), 1);
    assert_eq!(material.textures[0].field, 30);
    assert_eq!(material.textures[0].chunk, "[BUG]TEX\\3");
    assert_eq!(material.textures[0].name, "Green.DDS");
    assert_eq!(material.scalars.len(), 1);
    assert_eq!(material.scalars[0].value, 2.5);
}

#[test]
fn parses_model_meshes_palettes_and_skeleton() {
    let mut bone = vec![0u8; 144];
    bone[..4].copy_from_slice(b"Root");
    for (index, value) in [1.0f32, 0.0, 0.0, 0.0].iter().enumerate() {
        bone[32 + index * 4..36 + index * 4].copy_from_slice(&value.to_le_bytes());
    }
    bone[124..128].copy_from_slice(&7i32.to_le_bytes());
    bone[128..132].copy_from_slice(&(-1i32).to_le_bytes());
    for offset in [132, 136] {
        bone[offset..offset + 4].copy_from_slice(&(-1i32).to_le_bytes());
    }
    let skeleton = list(vec![(21, 1i32.to_le_bytes().to_vec()), (22, bone)]);

    let mesh_ref = build_typed_container(
        0,
        &[(
            31,
            list(vec![
                (20, write_length_prefixed_string("[]MESH\\1")),
                (21, write_length_prefixed_string("body")),
            ]),
        )],
    );
    let meshes = list(vec![(0, list(vec![(0, mesh_ref)]))]);
    let bone_map = build_typed_container(
        0,
        &[
            (22, 1i32.to_le_bytes().to_vec()),
            (23, 7i32.to_le_bytes().to_vec()),
        ],
    );
    let maps = list(vec![(0, list(vec![(0, bone_map)]))]);
    let animations = list(vec![(20, write_length_prefixed_string("[]ANIM\\2"))]);

    let bytes = build_typed_container(
        0,
        &[(30, meshes), (33, skeleton), (35, maps), (36, animations)],
    );
    let model = parse_model(&bytes, "[BUG]OBJ\\9", "Bug").expect("model");
    assert_eq!(model.meshes.len(), 1);
    assert_eq!(model.meshes[0].chunk, "[BUG]MESH\\1");
    assert_eq!(model.meshes[0].skin_ids, vec![7]);
    assert_eq!(model.animations, vec!["[BUG]ANIM\\2"]);
    let skeleton = model.skeleton.expect("skeleton");
    assert_eq!(skeleton.bones.len(), 1);
    assert_eq!(skeleton.bones[0].name, "Root");
    assert_eq!(skeleton.bones[0].skin_id, 7);
    assert_eq!(skeleton.bones[0].parent, -1);
}

fn shipped_pack(name: &str) -> Option<Pack> {
    let path = treovl_base::data::test_game_root()
        .join("Resources")
        .join(name);
    if !path.exists() {
        return None;
    }
    Some(Pack::open_prp(&path).expect("shipped pack opens"))
}

#[test]
fn validates_16_and_32_bit_triangle_lists() {
    let indices = |values: &[u32]| -> Vec<u8> {
        values
            .iter()
            .flat_map(|value| value.to_le_bytes())
            .collect()
    };
    let wide = list(vec![
        (20, vec![1]),
        (21, 3i32.to_le_bytes().to_vec()),
        (22, indices(&[0, 1, 2])),
    ]);
    assert!(validate_indices(&wide, 4).is_ok());
    let wide_bad = list(vec![
        (20, vec![1]),
        (21, 3i32.to_le_bytes().to_vec()),
        (22, indices(&[0, 1, 9])),
    ]);
    assert!(validate_indices(&wide_bad, 4).is_err());

    let narrow: Vec<u8> = [0u16, 1, 2]
        .iter()
        .flat_map(|value| value.to_le_bytes())
        .collect();
    let narrow = list(vec![
        (20, vec![1]),
        (21, 3i32.to_le_bytes().to_vec()),
        (22, narrow),
    ]);
    assert!(validate_indices(&narrow, 3).is_ok());
}

#[test]
fn loads_vertex_colours_and_sprite_anchors_from_shipped_meshes() {
    let Some(pack) = shipped_pack("Env Halfling.prp") else {
        return;
    };
    let loader = GeometryLoader::from_installation(vec![pack], DanglingReference::MatchByName);
    let mut coloured = 0;
    let mut sheets = 0;
    for loc in loader.meshes() {
        let chunk = loader.record(&loc).expect("record").chunk.clone();
        let Ok(mesh) = loader.load_mesh(&chunk) else {
            continue;
        };
        if mesh
            .vertices
            .iter()
            .any(|vertex| vertex.color != 0xFFFF_FFFF)
        {
            coloured += 1;
        }
        if !mesh.sprite_anchors.is_empty() {
            assert_eq!(
                mesh.sprite_anchors.len(),
                mesh.vertices.len(),
                "{chunk} anchors every vertex"
            );
            sheets += 1;
        }
    }
    assert!(coloured > 0, "no shipped mesh carried vertex colours");
    assert!(sheets > 0, "no shipped sprite sheet carried anchors");
}

#[test]
fn opens_shipped_pack_and_loads_real_meshes() {
    let Some(pack) = shipped_pack("Character Beetle.prp") else {
        return;
    };
    assert!(!pack.records.is_empty(), "pack asset list is empty");
    let loader = GeometryLoader::from_installation(vec![pack], DanglingReference::MatchByName);
    let meshes = loader.meshes();
    assert!(!meshes.is_empty(), "pack holds no mesh records");
    let mut loaded = 0;
    let mut bvh_nodes = 0;
    let mut local_nodes = 0;
    for loc in meshes.iter().take(20) {
        let chunk = loader.record(loc).expect("record").chunk.clone();
        if let Ok(mesh) = loader.load_mesh(&chunk) {
            assert!(!mesh.vertices.is_empty(), "{chunk} has no vertices");
            assert!(!mesh.indices.is_empty(), "{chunk} has no indices");
            assert!(mesh.layout.stride > 0);
            bvh_nodes += mesh.bvh.nodes.len();
            local_nodes += mesh.local_nodes.len();
            loaded += 1;
        }
    }
    assert!(loaded > 0, "no shipped mesh parsed");
    assert!(
        bvh_nodes > 0,
        "no shipped mesh carried a triangle hierarchy"
    );
    assert!(local_nodes > 0, "no shipped mesh carried local nodes");
}

#[test]
fn opens_shipped_pack_and_attaches_model_meshes() {
    let Some(pack) = shipped_pack("Character Beetle.prp") else {
        return;
    };
    let loader = GeometryLoader::from_installation(vec![pack], DanglingReference::MatchByName);
    let models = loader.models();
    assert!(!models.is_empty(), "pack holds no model records");
    let mut attached = 0;
    for loc in models.iter().take(8) {
        let chunk = loader.record(loc).expect("record").chunk.clone();
        if let Ok(model) = loader.load_model(&chunk) {
            attached += model
                .meshes
                .iter()
                .filter(|slot| slot.mesh.is_some())
                .count();
        }
    }
    assert!(attached > 0, "no model mesh attached from the shipped pack");
}

#[test]
fn parses_animation_tracks_and_rotations() {
    let record = build_typed_container(
        0,
        &[
            (20, write_length_prefixed_string("Root")),
            (21, 1_000_000u64.to_le_bytes().to_vec()),
            (22, 0.001f32.to_le_bytes().to_vec()),
            (
                24,
                list(vec![
                    (21, 1i32.to_le_bytes().to_vec()),
                    (
                        22,
                        [
                            1u32.to_le_bytes(),
                            1.0f32.to_le_bytes(),
                            0.0f32.to_le_bytes(),
                            2.0f32.to_le_bytes(),
                        ]
                        .concat(),
                    ),
                ]),
            ),
        ],
    );
    let bytes = build_typed_container(
        0,
        &[
            (30, 30.0f32.to_le_bytes().to_vec()),
            (31, 1_000_000u64.to_le_bytes().to_vec()),
            (
                1,
                list(vec![(10, list(vec![(0, list(vec![(0, record)]))]))]),
            ),
        ],
    );
    let animation = parse_animation(&bytes, "ANIM\\1", "Clip").expect("animation");
    assert_eq!(animation.fps, Some(30.0));
    assert_eq!(animation.duration_us, 1_000_000);
    assert_eq!(animation.tracks.len(), 1);
    assert_eq!(animation.tracks[0].bone, "Root");
    assert_eq!(animation.tracks[0].frames_per_us, 0.001);
    assert_eq!(animation.tracks[0].positions.len(), 1);
    assert_eq!(animation.tracks[0].positions[0].value.z, 2.0);
}
