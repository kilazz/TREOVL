//! Shared foundation for the TREOVL crates: binary format primitives,
//! math types, chunk-container helpers and the animation clip data model.
//!
//! These types live here so that higher-level crates (notably `treovl-facefx`)
//! can use them without depending on the full `treovl-core` asset pipeline.

pub mod animation;
pub mod data;
pub mod format;
pub mod math;

/// One element of a typed/chunk container: `(id, payload)`.
pub type ChunkElement = (u32, Vec<u8>);

/// Parses a chunk container: `(has_magic, elements)`.
pub fn parse_chunk_elements(data: &[u8]) -> anyhow::Result<(bool, Vec<ChunkElement>)> {
    let table = format::parse_raw_container_table(data, 0, true)?;
    let elements = format::extract_elements_from_table(data, &table);
    Ok((table.has_magic, elements))
}

/// Parses a typed container: `(type_id, elements)`.
pub fn parse_typed_container(data: &[u8]) -> anyhow::Result<(u32, Vec<ChunkElement>)> {
    if data.len() < 5 {
        anyhow::bail!("Data is too short to be a typed container.");
    }
    let type_id = u32::from_le_bytes(data[0..4].try_into()?);
    let table = format::parse_raw_container_table(data, 4, false)?;
    let elements = format::extract_elements_from_table(data, &table);
    Ok((type_id, elements))
}

pub fn build_chunk_from_elements(has_magic: bool, elements: &[ChunkElement]) -> Vec<u8> {
    build_chunk_from_elements_with_endian(has_magic, elements, format::Endian::Little)
}

pub fn build_chunk_from_elements_with_endian(
    has_magic: bool,
    elements: &[ChunkElement],
    endian: format::Endian,
) -> Vec<u8> {
    let mut table = Vec::new();
    if has_magic {
        table.extend_from_slice(format::magic::CONTAINER_MAGIC);
    }
    let entries = elements
        .iter()
        .map(|(id, data)| (*id, false, data.as_slice()));
    table.extend_from_slice(&format::serialize_container_payload_with_endian(
        entries, endian,
    ));
    table
}

pub fn build_typed_container(type_id: u32, elements: &[ChunkElement]) -> Vec<u8> {
    build_typed_container_with_endian(type_id, elements, format::Endian::Little)
}

pub fn build_typed_container_with_endian(
    type_id: u32,
    elements: &[ChunkElement],
    endian: format::Endian,
) -> Vec<u8> {
    let mut out = Vec::new();
    let _ = endian.write_u32(&mut out, type_id);
    let entries = elements
        .iter()
        .map(|(id, data)| (*id, false, data.as_slice()));
    out.extend_from_slice(&format::serialize_container_payload_with_endian(
        entries, endian,
    ));
    out
}
