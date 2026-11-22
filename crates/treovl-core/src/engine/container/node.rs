use serde::{Deserialize, Serialize};
use std::path::Path;

use crate::engine::format::{extract_slices_from_table, magic, parse_raw_container_table};

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct PrpNode {
    pub id: u32,
    pub is_large: bool,
    pub is_container: bool,
    pub has_magic: bool,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub file_path: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub children: Vec<PrpNode>,
}

/// Shared container test. Both the unpacker and the baseline reader use this so
/// the leaf set of an archive can never drift between them.
/// `(id, is_large, payload)` triples returned by a container table.
pub type ContainerSlices<'a> = Vec<(u32, bool, &'a [u8])>;

pub fn container_slices(data: &[u8], is_root: bool) -> Option<(bool, ContainerSlices<'_>)> {
    if data.is_empty() {
        return None;
    }
    if !is_root && !data.starts_with(magic::CONTAINER_MAGIC) && (data[0] & 0x80) == 0 {
        return None;
    }
    let table = parse_raw_container_table(data, 0, true).ok()?;
    let slices = extract_slices_from_table(data, &table);
    if slices.len() != table.entries.len() {
        return None;
    }
    Some((table.has_magic, slices))
}

/// One leaf: its node id, its structural path from the root (`0/26/32`) and its
/// bytes. The 1-based index of a leaf is exactly the `NNNN` of its
/// `chunk_NNNN_*.bin` file.
pub type Leaf<'a> = (u32, String, &'a [u8]);

/// Every leaf of an archive payload in traversal order.
pub fn collect_leaves(payload: &[u8]) -> Vec<Leaf<'_>> {
    fn walk<'a>(
        data: &'a [u8],
        node_id: u32,
        path: String,
        is_root: bool,
        out: &mut Vec<Leaf<'a>>,
    ) {
        if let Some((_, children)) = container_slices(data, is_root) {
            for (id, _, slice) in children {
                let child_path = format!("{path}/{id}");
                walk(slice, id, child_path, false, out);
            }
        } else {
            out.push((node_id, path, data));
        }
    }
    let mut out = Vec::new();
    walk(payload, 0, "0".to_string(), true, &mut out);
    out
}

pub fn parse_node(
    data: &[u8],
    node_id: u32,
    is_large: bool,
    is_root: bool,
    chunk_counter: &mut u32,
    output_dir: &Path,
) -> PrpNode {
    if let Some((has_magic, children)) = container_slices(data, is_root) {
        let mut nodes = Vec::with_capacity(children.len());
        for (child_id, child_is_large, child_slice) in children {
            nodes.push(parse_node(
                child_slice,
                child_id,
                child_is_large,
                false,
                chunk_counter,
                output_dir,
            ));
        }
        PrpNode {
            id: node_id,
            is_large,
            is_container: true,
            has_magic,
            file_path: None,
            children: nodes,
        }
    } else {
        save_leaf(data, node_id, is_large, chunk_counter, output_dir)
    }
}

fn save_leaf(data: &[u8], node_id: u32, is_large: bool, counter: &mut u32, dir: &Path) -> PrpNode {
    *counter += 1;
    let filename = format!("chunk_{:04}_id0x{:X}.bin", counter, node_id);
    // Only the working bytes live on disk. The pristine baseline is the source
    // archive itself (see `baseline.rs`), not a second copy of every leaf.
    let working_path = dir.join("data").join(&filename);
    let _ = std::fs::write(&working_path, data);

    PrpNode {
        id: node_id,
        is_large,
        is_container: false,
        has_magic: false,
        file_path: Some(format!("data/{}", filename)),
        children: Vec::new(),
    }
}
