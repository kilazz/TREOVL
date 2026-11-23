//! Author a new PRP project from scratch (no baseline archive needed).
//!
//! `new_project` creates an empty manifest + folders. `add_leaf` / `add_container`
//! grow the node tree and copy raw bytes into `data/`. `pack` then serializes
//! the tree with correct header data_size, container tables and footer CRC.
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::Path;

use super::header::{GameVersion, PrpHeader};
use super::node::PrpNode;
use super::project::ProjectManifest;
use super::sync::cache::{AssetSyncCache, read_state, write_state};
use crate::engine::format::Endian;

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct NewProjectOptions {
    pub name: String,
    pub major: u16,
    pub minor: u16,
    pub endian: Endian,
    pub has_footer: bool,
    pub footer_hash2: u32,
}

impl Default for NewProjectOptions {
    fn default() -> Self {
        Self {
            name: "NewPackage".into(),
            major: 6,
            minor: 70,
            endian: Endian::Little,
            has_footer: true,
            footer_hash2: 0x7C809B8B,
        }
    }
}

pub fn new_project(dir: &Path, opts: &NewProjectOptions) -> Result<ProjectManifest> {
    if dir.exists() && fs::read_dir(dir)?.next().is_some() {
        bail!("project directory is not empty: {}", dir.display());
    }
    fs::create_dir_all(dir.join("data"))?;
    fs::create_dir_all(dir.join("edit"))?;

    let manifest = ProjectManifest {
        header: PrpHeader {
            magic: "RPK".into(),
            major_version: opts.major,
            minor_version: opts.minor,
            file_id: 0,
            data_size: 0,
            pack_name: opts.name.clone(),
            endian: opts.endian,
        },
        has_footer: opts.has_footer,
        footer_hash2: opts.footer_hash2,
        endian: opts.endian,
        game: GameVersion::from_header(opts.major, opts.minor),
        root: PrpNode {
            id: 0,
            is_large: true,
            is_container: true,
            has_magic: false,
            file_path: None,
            children: Vec::new(),
        },
        omp_header: None,
    };
    save_manifest(dir, &manifest)?;
    write_state(dir, &AssetSyncCache::default())?;
    Ok(manifest)
}

pub fn load_manifest(dir: &Path) -> Result<ProjectManifest> {
    let path = dir.join("project.json");
    let text = fs::read_to_string(&path).with_context(|| format!("read {:?}", path))?;
    Ok(serde_json::from_str(&text)?)
}

pub fn save_manifest(dir: &Path, manifest: &ProjectManifest) -> Result<()> {
    let path = dir.join("project.json");
    let f = fs::File::create(&path)?;
    serde_json::to_writer_pretty(f, manifest)?;
    Ok(())
}

fn walk_mut<'a>(node: &'a mut PrpNode, path: &[u32]) -> Option<&'a mut PrpNode> {
    if path.is_empty() {
        return Some(node);
    }
    if !node.is_container {
        return None;
    }
    for child in &mut node.children {
        if child.id == path[0] {
            return walk_mut(child, &path[1..]);
        }
    }
    None
}

fn max_id(node: &PrpNode) -> u32 {
    let mut m = node.id;
    for c in &node.children {
        m = m.max(max_id(c));
    }
    m
}

/// Add a leaf with raw bytes copied from `src`. `parent` is a slash path of ids
/// from the root, e.g. "0/23" (empty or "0" means root).
pub fn add_leaf(dir: &Path, src: &Path, parent: &str, id: Option<u32>) -> Result<String> {
    let mut manifest = load_manifest(dir)?;
    let parent_parts: Vec<u32> = parent
        .split('/')
        .filter(|s| !s.is_empty() && *s != "0")
        .filter_map(|s| s.parse().ok())
        .collect();
    let next_id = max_id(&manifest.root).saturating_add(1);
    let parent_node = walk_mut(&mut manifest.root, &parent_parts)
        .ok_or_else(|| anyhow::anyhow!("parent node not found: {parent}"))?;
    if !parent_node.is_container {
        bail!("parent is not a container: {parent}");
    }
    let node_id = id.unwrap_or(next_id);
    if parent_node.children.iter().any(|c| c.id == node_id) {
        bail!("node id already exists in parent: 0x{node_id:X}");
    }
    let parent_path = if parent_parts.is_empty() {
        "0".to_string()
    } else {
        format!(
            "0/{}",
            parent_parts
                .iter()
                .map(|i| i.to_string())
                .collect::<Vec<_>>()
                .join("/")
        )
    };

    // append to tree first, then renumber all leaves so chunk indices stay stable
    parent_node.children.push(PrpNode {
        id: node_id,
        is_large: node_id > 255,
        is_container: false,
        has_magic: false,
        file_path: Some(String::new()),
        children: Vec::new(),
    });

    // stage bytes at a temporary location; renumber_chunks will place them
    let tmp = dir.join("data").join(format!("__staging_{node_id:X}.bin"));
    fs::copy(src, &tmp).with_context(|| format!("stage {:?} -> {:?}", src, tmp))?;
    let staged = fs::read(&tmp)?;
    let result = renumber_chunks(dir, &mut manifest);
    let _ = fs::remove_file(&tmp);
    result?;
    // write staged bytes into the final path of the new node
    let final_node = find_node(&manifest.root, &parent_parts, node_id)
        .ok_or_else(|| anyhow::anyhow!("new node vanished"))?;
    let rel = final_node
        .file_path
        .as_ref()
        .context("new node has no file_path")?;
    let dest = dir.join(rel);
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).with_context(|| format!("create {:?}", parent))?;
    }
    fs::write(&dest, staged).with_context(|| format!("write {:?}", dest))?;
    save_manifest(dir, &manifest)?;
    Ok(format!("{}/{}", parent_path, node_id))
}

/// Add an empty container node under `parent`.
pub fn add_container(dir: &Path, parent: &str, id: Option<u32>) -> Result<String> {
    let mut manifest = load_manifest(dir)?;
    let parent_parts: Vec<u32> = parent
        .split('/')
        .filter(|s| !s.is_empty() && *s != "0")
        .filter_map(|s| s.parse().ok())
        .collect();
    let next_id = max_id(&manifest.root).saturating_add(1);
    let parent_node = walk_mut(&mut manifest.root, &parent_parts)
        .ok_or_else(|| anyhow::anyhow!("parent node not found: {parent}"))?;
    if !parent_node.is_container {
        bail!("parent is not a container: {parent}");
    }
    let node_id = id.unwrap_or(next_id);
    if parent_node.children.iter().any(|c| c.id == node_id) {
        bail!("node id already exists in parent: 0x{node_id:X}");
    }
    parent_node.children.push(PrpNode {
        id: node_id,
        is_large: node_id > 255,
        is_container: true,
        has_magic: false,
        file_path: None,
        children: Vec::new(),
    });
    save_manifest(dir, &manifest)?;
    let prefix = if parent_parts.is_empty() {
        String::new()
    } else {
        format!(
            "{}/",
            parent_parts
                .iter()
                .map(|i| i.to_string())
                .collect::<Vec<_>>()
                .join("/")
        )
    };
    Ok(format!("0/{prefix}{node_id}"))
}

fn find_node<'a>(root: &'a PrpNode, parent: &[u32], id: u32) -> Option<&'a PrpNode> {
    let mut node = root;
    for p in parent {
        node = node.children.iter().find(|c| c.id == *p)?;
    }
    node.children.iter().find(|c| c.id == id)
}

/// Renumber every leaf 1..N in traversal order and rename data files accordingly.
fn renumber_chunks(dir: &Path, manifest: &mut ProjectManifest) -> Result<()> {
    let mut renames: Vec<(String, String)> = Vec::new();
    fn visit(
        node: &mut PrpNode,
        parent_path: &str,
        counter: &mut usize,
        renames: &mut Vec<(String, String)>,
    ) {
        if !node.is_container {
            *counter += 1;
            let name = format!("chunk_{:04}_id0x{:X}.bin", *counter, node.id);
            let rel = format!("data/{parent_path}/{name}");
            if node.file_path.as_deref() != Some(rel.as_str()) {
                if let Some(old) = node.file_path.take()
                    && !old.is_empty()
                {
                    renames.push((old, rel.clone()));
                }
                node.file_path = Some(rel);
            }
            return;
        }
        for child in &mut node.children {
            let p = format!("{parent_path}/{}", child.id);
            visit(child, &p, counter, renames);
        }
    }
    let mut counter = 0;
    visit(&mut manifest.root, "0", &mut counter, &mut renames);

    // apply renames on disk where source exists; for new leaves the staging file
    // is handled by the caller, so missing sources are tolerated.
    for (old, new) in &renames {
        let from = dir.join(old);
        let to = dir.join(new);
        if from.exists() {
            if let Some(parent) = to.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::rename(from, to)?;
        }
    }

    // update state.json chunk_rel_path values by old path
    if let Some(mut cache) = read_state(dir)? {
        let mut remap: HashMap<String, String> = HashMap::new();
        for (old, new) in &renames {
            remap.insert(old.clone(), new.clone());
        }
        for entry in cache.entries.values_mut() {
            if let Some(new) = remap.get(&entry.chunk_rel_path) {
                entry.chunk_rel_path = new.clone();
            }
        }
        write_state(dir, &cache)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn default_options_are_overlord1() {
        let o = NewProjectOptions::default();
        assert_eq!(o.major, 6);
        assert_eq!(o.minor, 70);
        assert!(o.has_footer);
    }
}
