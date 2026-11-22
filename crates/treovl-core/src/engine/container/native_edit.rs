//! Native editing of archive leaves, without a JSON projection.
//!
//! A leaf is either a typed container (`u32 type_id` + element table) or a
//! plain container (`01 01 00` magic + element table) or raw bytes. This module
//! exposes those elements directly so the GUI can edit the real binary layout
//! and still round-trip byte-exactly.

use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};
use std::path::Path;

use super::sync;
use crate::engine::assets::{
    build_chunk_from_elements_with_endian, parse_chunk_elements, parse_typed_container,
};
use crate::engine::format::Endian;

/// One raw element of a leaf container.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NativeElement {
    pub id: u32,
    pub large: bool,
    pub raw: Vec<u8>,
}

/// A leaf opened for native editing.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NativeLeaf {
    /// Relative path of the leaf file under the project, e.g.
    /// `data/0/26/32/chunk_0657_id0x20.bin`.
    pub chunk_rel_path: String,
    /// Structural path of the leaf in the archive tree, e.g. `0/26/32`.
    pub leaf_path: String,
    pub bytes: Vec<u8>,
    /// `Some(id)` when the leaf is a typed container.
    pub type_id: Option<u32>,
    /// Whether a plain container begins with the `01 01 00` magic.
    pub has_magic: bool,
    pub is_container: bool,
    pub elements: Vec<NativeElement>,
}

fn endian_of(project_dir: &Path) -> Endian {
    std::fs::read_to_string(project_dir.join("project.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .and_then(|v| v.get("endian").and_then(|e| serde_json::from_value::<Endian>(e.clone()).ok()))
        .unwrap_or(Endian::Little)
}

/// Opens a leaf by its relative path and decodes its element table.
pub fn open_leaf(project_dir: &Path, chunk_rel_path: &str) -> Result<NativeLeaf> {
    let full = project_dir.join(chunk_rel_path);
    let bytes = std::fs::read(&full)?;
    let leaf_path = std::path::Path::new(chunk_rel_path)
        .parent()
        .and_then(|p| p.strip_prefix("data").ok())
        .map(|p| p.to_string_lossy().trim_matches(['/', '\\']).replace('\\', "/"))
        .unwrap_or_default();

    let mut leaf = NativeLeaf {
        chunk_rel_path: chunk_rel_path.to_string(),
        leaf_path,
        bytes: bytes.clone(),
        type_id: None,
        has_magic: false,
        is_container: false,
        elements: Vec::new(),
    };

    if let Ok((type_id, elems)) = parse_typed_container(&bytes) {
        leaf.type_id = Some(type_id);
        leaf.is_container = true;
        leaf.elements = elems
            .into_iter()
            .map(|(id, raw)| NativeElement {
                id,
                large: false,
                raw,
            })
            .collect();
    } else if let Ok((has_magic, elems)) = parse_chunk_elements(&bytes) {
        leaf.has_magic = has_magic;
        leaf.is_container = true;
        leaf.elements = elems
            .into_iter()
            .map(|(id, raw)| NativeElement {
                id,
                large: false,
                raw,
            })
            .collect();
    }
    Ok(leaf)
}

/// Rebuilds a leaf from edited elements and writes it back.
pub fn save_leaf(
    project_dir: &Path,
    chunk_rel_path: &str,
    type_id: Option<u32>,
    has_magic: bool,
    elements: &[NativeElement],
) -> Result<()> {
    let endian = endian_of(project_dir);
    let entries: Vec<(u32, Vec<u8>)> = elements
        .iter()
        .map(|e| (e.id, e.raw.clone()))
        .collect();
    let bytes = if let Some(id) = type_id {
        let refs: Vec<(u32, bool, &[u8])> = entries
            .iter()
            .map(|(id, raw)| (*id, false, raw.as_slice()))
            .collect();
        let mut out = Vec::new();
        let _ = endian.write_u32(&mut out, id);
        out.extend(crate::engine::format::serialize_container_payload_with_endian(
            refs,
            endian,
        ));
        out
    } else {
        build_chunk_from_elements_with_endian(has_magic, &entries, endian)
    };
    write_leaf_bytes(project_dir, chunk_rel_path, &bytes)
}

/// Writes raw bytes to a leaf and marks its cached asset as unchanged so the
/// next `pack` does not rebuild it from the pristine baseline.
pub fn write_leaf_bytes(
    project_dir: &Path,
    chunk_rel_path: &str,
    bytes: &[u8],
) -> Result<()> {
    if !chunk_rel_path.starts_with("data/") {
        bail!("leaf path must start with data/: {chunk_rel_path}");
    }
    let full = project_dir.join(chunk_rel_path);
    if let Some(parent) = full.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(&full, bytes)?;
    sync::mark_leaf_custom(project_dir, chunk_rel_path)?;
    Ok(())
}

/// Reverts one element's raw bytes in memory; kept as a small helper for the
/// GUI so it can offer "restore element" without touching the file.
pub fn restore_element(leaf: &mut NativeLeaf, id: u32) -> Result<()> {
    let baseline_bytes = leaf.bytes.clone();
    let parsed = if leaf.type_id.is_some() {
        parse_typed_container(&baseline_bytes).ok().map(|(_, e)| e)
    } else {
        parse_chunk_elements(&baseline_bytes).ok().map(|(_, e)| e)
    }
    .ok_or_else(|| anyhow::anyhow!("leaf has no parseable element table"))?;
    let original = parsed
        .into_iter()
        .find(|(eid, _)| *eid == id)
        .map(|(_, raw)| raw)
        .ok_or_else(|| anyhow::anyhow!("element {id} not found in original leaf"))?;
    let target = leaf
        .elements
        .iter_mut()
        .find(|e| e.id == id)
        .ok_or_else(|| anyhow::anyhow!("element {id} not found"))?;
    target.raw = original;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::assets::build_typed_container;
    use std::fs;

    #[test]
    fn open_and_save_a_typed_leaf_is_byte_exact() {
        let dir = tempfile::tempdir().unwrap();
        let rel = "data/0/1/chunk_0001_id0x1.bin";
        let full = dir.path().join(rel);
        fs::create_dir_all(full.parent().unwrap()).unwrap();
        let original = build_typed_container(
            0x0041_0002,
            &[
                (20, b"name".to_vec()),
                (61, vec![1, 2, 3, 4]),
            ],
        );
        fs::write(&full, &original).unwrap();

        let leaf = open_leaf(dir.path(), rel).unwrap();
        assert_eq!(leaf.type_id, Some(0x0041_0002));
        assert_eq!(leaf.elements.len(), 2);
        save_leaf(
            dir.path(),
            rel,
            leaf.type_id,
            leaf.has_magic,
            &leaf.elements,
        )
        .unwrap();
        assert_eq!(fs::read(&full).unwrap(), original);
    }

    #[test]
    fn editing_one_element_keeps_the_other_intact() {
        let dir = tempfile::tempdir().unwrap();
        let rel = "data/0/1/chunk_0001_id0x1.bin";
        let full = dir.path().join(rel);
        fs::create_dir_all(full.parent().unwrap()).unwrap();
        let original = build_typed_container(
            0x0041_0002,
            &[(20, b"name".to_vec()), (61, vec![1, 2, 3, 4])],
        );
        fs::write(&full, &original).unwrap();

        let mut leaf = open_leaf(dir.path(), rel).unwrap();
        leaf.elements[1].raw = vec![9, 8, 7, 6];
        save_leaf(
            dir.path(),
            rel,
            leaf.type_id,
            leaf.has_magic,
            &leaf.elements,
        )
        .unwrap();
        let saved = open_leaf(dir.path(), rel).unwrap();
        assert_eq!(saved.elements[0].raw, b"name");
        assert_eq!(saved.elements[1].raw, vec![9, 8, 7, 6]);
    }
}
