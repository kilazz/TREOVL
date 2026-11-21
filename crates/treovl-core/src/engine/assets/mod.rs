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
// 4. `processors/`  - add the processor that writes the asset into `assets/`.
// 5. `gui/worker/inspectors.rs` - add the inspector that shows the edited JSON.
//
// The numeric kind id is what the Slint UI uses to pick an inspector, so it has to
// stay stable once shipped.

// Chunk/typed container helpers live in `treovl-base` so `treovl-facefx` can
// use them without depending on core. Re-exported to keep all existing paths.
pub use treovl_base::{
    ChunkElement, build_chunk_from_elements, build_chunk_from_elements_with_endian,
    build_typed_container, build_typed_container_with_endian,
    parse_chunk_elements, parse_typed_container,
};
