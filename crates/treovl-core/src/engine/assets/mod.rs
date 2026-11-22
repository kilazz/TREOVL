// 1. Core / Foundation
pub mod animation;
pub mod attachment;
pub mod character;
pub mod collision;
pub mod field_schema;
pub mod handle;
pub mod mesh;
pub mod object;
pub mod projectile;
pub mod raw_decode;
pub mod shader;
pub mod socket;

// 2. Logic & Scripting
pub mod logic;

// 3. Media & Resources
pub mod media;

// 4. UI Layouts & Graphics
pub mod ui;

// 5. World & Environment
pub mod world;

// 6. System & Handlers
pub mod codec;
pub mod sniffer;
pub mod xml;

// Flat re-exports: every parser stays reachable as `assets::<name>` regardless of
// the group it lives in.
pub use handle::*;
pub use logic::{event, lua, m8ld, parameter, vfx};
pub use media::{audio, facefx, facefx_animation, facefx_archive, material, texture, vpk};
pub use socket::*;
pub use ui::{cptx, font, ui_sprite};
pub use world::{dta, environment, map, terrain, terrain_palette};

// ---------------------------------------------------------------------------
// Adding a new asset format
// ---------------------------------------------------------------------------
//
// There is no plugin registry - the dispatch is explicit, which keeps the data flow
// visible and the compiler in charge of exhaustiveness. A new format touches these
// places:
//
// 1. `sniffer.rs`   - add the variant to `asset_kinds!` and a probe heuristic in
//                      `sniff_asset`.
// 2. `codec.rs`     - add the import arm to `reencode_asset_to_chunk`.
// 3. `service.rs`   - add the export/import wrappers used by the GUI.
// 4. `processors/`  - add the processor that writes the asset into `edit/`.
// 5. `gui/worker/inspectors.rs` - add the inspector that shows the edited JSON.
//
// The numeric kind id is what the Slint UI uses to pick an inspector, so it has to
// stay stable once shipped.

// Chunk/typed container helpers live in `treovl-base` so `treovl-facefx` can
// use them without depending on core. Re-exported to keep all existing paths.
pub use treovl_base::{
    ChunkElement, build_chunk_from_elements, build_chunk_from_elements_with_endian,
    build_typed_container, build_typed_container_with_endian, parse_chunk_elements,
    parse_typed_container,
};

/// Picks a human-readable name out of a leaf's embedded length-prefixed
/// strings. Derived on demand from the binary itself — nothing is stored.
pub fn embedded_name_hint(data: &[u8]) -> Option<String> {
    let mut candidates: Vec<String> = Vec::new();
    if let Ok((_, elements)) = parse_typed_container(data) {
        for (_, payload) in elements {
            collect_name(&payload, &mut candidates);
        }
    } else if let Ok((_, elements)) = parse_chunk_elements(data) {
        for (_, payload) in elements {
            collect_name(&payload, &mut candidates);
        }
    }
    // Prefer path-like names (VS\DefaultVL.fva, textures\foo.dds), then the
    // longest plain name.
    candidates
        .iter()
        .find(|s| s.contains('\\') || s.contains('/') || s.contains('.'))
        .or_else(|| candidates.iter().max_by_key(|s| s.len()))
        .cloned()
}

fn collect_name(payload: &[u8], out: &mut Vec<String>) {
    if let Some(s) = crate::engine::format::read_length_prefixed_string(payload) {
        let valid = s.len() >= 3
            && s.len() <= 120
            && !s.starts_with('[')
            && s.chars().all(|c| c.is_ascii_graphic() || c == ' ');
        if valid {
            out.push(s);
        }
    }
}
