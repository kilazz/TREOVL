use anyhow::{Result, bail};

use crate::engine::format::{
    Endian, extract_elements_from_table, magic, parse_raw_container_table,
    serialize_container_payload_with_endian,
};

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

pub type ChunkElement = (u32, Vec<u8>);

pub fn parse_chunk_elements(data: &[u8]) -> Result<(bool, Vec<ChunkElement>)> {
    let table = parse_raw_container_table(data, 0, true)?;
    let elements = extract_elements_from_table(data, &table);
    Ok((table.has_magic, elements))
}

pub fn build_chunk_from_elements(has_magic: bool, elements: &[ChunkElement]) -> Vec<u8> {
    build_chunk_from_elements_with_endian(has_magic, elements, Endian::Little)
}

pub fn build_chunk_from_elements_with_endian(
    has_magic: bool,
    elements: &[ChunkElement],
    endian: Endian,
) -> Vec<u8> {
    let mut table = Vec::new();
    if has_magic {
        table.extend_from_slice(magic::CONTAINER_MAGIC);
    }
    let entries = elements
        .iter()
        .map(|(id, data)| (*id, false, data.as_slice()));
    table.extend(serialize_container_payload_with_endian(entries, endian));
    table
}

pub fn parse_typed_container(data: &[u8]) -> Result<(u32, Vec<ChunkElement>)> {
    if data.len() < 5 {
        bail!("Data is too short to be a typed container.");
    }
    let type_id = u32::from_le_bytes(data[0..4].try_into()?);
    let table = parse_raw_container_table(data, 4, false)?;
    let elements = extract_elements_from_table(data, &table);
    Ok((type_id, elements))
}

pub fn build_typed_container(type_id: u32, elements: &[ChunkElement]) -> Vec<u8> {
    build_typed_container_with_endian(type_id, elements, Endian::Little)
}

pub fn build_typed_container_with_endian(
    type_id: u32,
    elements: &[ChunkElement],
    endian: Endian,
) -> Vec<u8> {
    let mut out = Vec::new();
    let _ = endian.write_u32(&mut out, type_id);
    let entries = elements
        .iter()
        .map(|(id, data)| (*id, false, data.as_slice()));
    out.extend(serialize_container_payload_with_endian(entries, endian));
    out
}
