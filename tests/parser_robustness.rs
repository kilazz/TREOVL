//! Panic-safety checks for binary parsers that consume untrusted data.
//! No external fuzzer is needed: the mutations are deterministic and cheap.

use std::panic::{catch_unwind, AssertUnwindSafe};

use TREOVL::engine::assets::codec::export_asset_to_json;
use TREOVL::engine::assets::sniffer::AssetKind;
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
        &[
            (0x1F, b"\x04\x00\x00\x00BASE".to_vec()),
            (0x20, table),
        ],
    )
}

fn lcg(state: &mut u64) -> u32 {
    *state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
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
    out
}

fn assert_no_panic(label: &str, f: impl FnOnce()) {
    let result = catch_unwind(AssertUnwindSafe(f));
    assert!(result.is_ok(), "parser panicked: {label}");
}

#[test]
fn asset_export_survives_truncated_and_mutated_chunks() {
    let kinds = [
        (AssetKind::Material, 0x0041060F),
        (AssetKind::Projectile, 0x00463006),
        (AssetKind::Object, 0x0041004B),
        (AssetKind::Character, 0x00464003),
        (AssetKind::Attachment, 0x00462017),
        (AssetKind::Event, 0x040000B0),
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
