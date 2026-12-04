//! Panic-safety checks for binary parsers that consume untrusted data.
//! No external fuzzer is needed: the mutations are deterministic and cheap.

use std::panic::{AssertUnwindSafe, catch_unwind};

use TREOVL::engine::assets::codec::export_asset_to_json;
use TREOVL::engine::assets::sniffer::{AssetKind, sniff_asset};
use TREOVL::engine::assets::ui::layout::parse_layout;
use TREOVL::engine::assets::world::map::parse_omp_spawners;
use treovl_base::{build_chunk_from_elements, build_typed_container};

fn seeded_typed_container(type_id: u32) -> Vec<u8> {
    build_typed_container(
        type_id,
        &[
            (20, b"\x09\0\0\0Synthetic".to_vec()),
            (21, 7u32.to_le_bytes().to_vec()),
            (22, 1.5f32.to_le_bytes().to_vec()),
            (30, vec![0x14, 0x00, 0x15, 0x0E]),
            (60, b"\x0A\0\0\0Player 1".to_vec()),
        ],
    )
}

fn seeded_omp_entity_chunk() -> Vec<u8> {
    let mut records = Vec::new();
    for id in 0..8u32 {
        let fields = vec![
            (10, id.to_le_bytes().to_vec()),
            (11, (id + 0x1000).to_le_bytes().to_vec()),
            (20, 12f32.to_le_bytes().repeat(3)),
            (60, b"\x09\0\0\0Player 1".to_vec()),
        ];
        records.push((id, build_typed_container(0x0046500E, &fields)));
    }
    let table = build_chunk_from_elements(true, &records);
    build_typed_container(
        0x00460009,
        &[(0x1F, b"\x04\x00\x00\x00BASE".to_vec()), (0x20, table)],
    )
}

fn lcg(state: &mut u64) -> u32 {
    *state = state
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1);
    (*state >> 33) as u32
}

fn mutations(seed: &[u8], rng: &mut u64) -> Vec<Vec<u8>> {
    let mut out = Vec::new();

    let mut lengths: Vec<usize> = (0..seed.len().min(48)).collect();
    lengths.extend((49..seed.len()).step_by(37));
    for len in lengths {
        out.push(seed[..len].to_vec());
    }

    for pos in 0..seed.len().min(96) {
        let mut data = seed.to_vec();
        data[pos] ^= 0xFF;
        out.push(data);
        let mut data = seed.to_vec();
        data[pos] = 0;
        out.push(data);
    }

    for len in [0usize, 1, 2, 3, 4, 8, 16, 32, 64, 128, 256, 512] {
        let data: Vec<u8> = (0..len).map(|_| lcg(rng) as u8).collect();
        out.push(data);
    }

    let mut data = seed.to_vec();
    data.extend_from_slice(&[0xFF; 64]);
    out.push(data);

    // Insertions, deletions and hostile length/count fields.
    for pos in [0usize, 1, 4, 8, seed.len() / 2]
        .into_iter()
        .filter(|p| *p <= seed.len())
    {
        let mut data = seed.to_vec();
        data.insert(pos, 0xFF);
        out.push(data);
        if pos < seed.len() {
            let mut data = seed.to_vec();
            data.remove(pos);
            out.push(data);
        }
    }
    for pos in [0usize, 1, 4, 8] {
        if pos + 4 <= seed.len() {
            let mut data = seed.to_vec();
            data[pos..pos + 4].copy_from_slice(&u32::MAX.to_le_bytes());
            out.push(data);
        }
    }
    out
}

fn assert_no_panic(label: &str, f: impl FnOnce()) {
    let result = catch_unwind(AssertUnwindSafe(f));
    assert!(result.is_ok(), "parser panicked: {label}");
}

#[test]
fn asset_export_survives_truncated_and_mutated_chunks() {
    let kinds = [
        (AssetKind::Texture, 0x00400057),
        (AssetKind::Audio, 0x00400000),
        (AssetKind::Material, 0x0041060F),
        (AssetKind::Mesh, 0x0041004B),
        (AssetKind::Lua, 0x00460009),
        (AssetKind::Generic, 0x00460017),
        (AssetKind::UI, 0x0400004C),
        (AssetKind::Object, 0x0041004B),
        (AssetKind::Animation, 0x0046000A),
        (AssetKind::TerrainPalette, 0x00400079),
        (AssetKind::Collision, 0x00430000),
        (AssetKind::Environment, 0x00400057),
        (AssetKind::M8ldMap, 0x00400000),
        (AssetKind::UiSprite, 0x00400078),
        (AssetKind::Dta, 0x00400001),
        (AssetKind::VoicePackage, 0x00560000),
        (AssetKind::Attachment, 0x00462017),
        (AssetKind::FaceFx, 0x0046BA00),
        (AssetKind::Character, 0x00464003),
        (AssetKind::Event, 0x040000B0),
        (AssetKind::Parameter, 0x00460017),
        (AssetKind::Vfx, 0x00460023),
        (AssetKind::Font, 0x00430005),
        (AssetKind::Behavior, 0x0046000D),
        (AssetKind::Projectile, 0x00463006),
        (AssetKind::TypedContainer, 0x00460009),
    ];
    let mut rng = 0x1234_5678_9ABC_DEF0u64;
    for (kind, type_id) in kinds {
        let seed = seeded_typed_container(type_id);
        for data in mutations(&seed, &mut rng) {
            let label = format!("{kind:?} ({} bytes)", data.len());
            assert_no_panic(&label, || {
                let _ = export_asset_to_json(kind, &data, "fuzz");
            });
        }
    }
}

#[test]
fn omp_entity_parser_survives_truncated_and_mutated_chunks() {
    let seed = seeded_omp_entity_chunk();
    let mut rng = 0xDEAD_BEEF_1234_5678u64;
    for data in mutations(&seed, &mut rng) {
        let label = format!("OMP entities ({} bytes)", data.len());
        assert_no_panic(&label, || {
            let _ = parse_omp_spawners(&data);
        });
    }
}

fn collect_files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>, budget: &mut usize) {
    if *budget == 0 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        if *budget == 0 {
            return;
        }
        let path = entry.path();
        if path.is_dir() {
            collect_files(&path, out, budget);
        } else if path.is_file() {
            *budget -= 1;
            out.push(path);
        }
    }
}

#[test]
#[ignore = "requires shipped game data"]
fn shipped_chunks_and_mutations_do_not_panic() {
    let root = treovl_base::data::test_game_root();
    let mut files = Vec::new();
    let mut budget = 400;
    collect_files(&root.join("Maps"), &mut files, &mut budget);
    collect_files(&root.join("Extract"), &mut files, &mut budget);
    assert!(!files.is_empty(), "no shipped files under {:?}", root);

    let rng = 0x0BAD_F00D_1234_5678u64;
    let mut checked = 0usize;
    for path in files {
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        if bytes.len() > 4 * 1024 * 1024 {
            continue;
        }
        let name = path.to_string_lossy().into_owned();
        assert_no_panic(&name, || {
            let _ = sniff_asset(&bytes, &name);
        });
        if bytes.get(..4) == Some(&[0x23, 0x00, 0x71, 0x00]) {
            assert_no_panic(&name, || {
                let _ = parse_layout(&bytes);
            });
        }
        let sniffed = sniff_asset(&bytes, &name);
        assert_no_panic(&name, || {
            let _ = export_asset_to_json(sniffed.kind, &bytes, "fuzz");
        });
        // A few mutations per real chunk, focused on its header and middle.
        for pos in [0usize, 4, 8, bytes.len() / 2] {
            if pos >= bytes.len() {
                continue;
            }
            let mut mutated = bytes.clone();
            mutated[pos] = (rng & 0xFF) as u8;
            assert_no_panic(&name, || {
                let _ = sniff_asset(&mutated, &name);
                let _ = export_asset_to_json(sniffed.kind, &mutated, "fuzz");
                if mutated.get(..4) == Some(&[0x23, 0x00, 0x71, 0x00]) {
                    let _ = parse_layout(&mutated);
                }
            });
        }
        checked += 1;
    }
    assert!(checked > 0);
}
