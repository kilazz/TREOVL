//! Resource graph: identity-aware dependency model built from `named_map.json`.
//!
//! Unlike the legacy `DependencyGraph` (17 hardcoded HashMaps keyed by file
//! stems), every vertex here is a **chunk** with its engine key (tag20 string),
//! canonical path, edit path and storage leaf path. Edges are typed and carry
//! their evidence source. The graph answers:
//!   - what tree exists?           -> nodes grouped by category
//!   - who depends on whom?        -> edges + reverse edges
//!   - where do I edit a resource? -> node.edit_path
//!   - what breaks if I change it? -> reverse edges
//!
//! The engine resolves the same tag20 key with `stricmp` (`FUN_0044cf70`),
//! so `by_key` is the authoritative lookup used by the game itself.
use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use crate::engine::container::sync::read_state;

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub enum Relation {
    /// Source HLSL sampler declaration binds to a texture resource.
    SamplerTexture,
    /// A typed-container field stores a tag20/tag62 reference.
    FieldReference,
    /// HLSL include chain (VSTypes/VSProc/PSTypes/PSProc).
    ShaderInclude,
    /// Legacy JSON binding from a smart asset (mesh/material/sound link).
    AssetLink,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ResourceEdge {
    pub from: String,
    pub to: String,
    pub relation: Relation,
    pub label: String,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ResourceNode {
    pub chunk: String,
    /// Engine's case-insensitive resource key (tag20 string), e.g. `[15]0\1`.
    pub key: String,
    /// Developer-like path from named_map, e.g. `15/0/1_Burning_Head_Normal.json`.
    pub canonical: String,
    /// Actual editable file, e.g. `edit/vfx/Burning_Head_Normal.json`.
    pub edit_path: String,
    pub category: String,
    pub kind: String,
    pub leaf_path: String,
    pub source: String,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct ResourceGraph {
    pub nodes: BTreeMap<String, ResourceNode>,
    pub edges: Vec<ResourceEdge>,
    /// tag20 key (lowercased) -> chunk id
    pub by_key: HashMap<String, String>,
    /// canonical path -> chunk id
    pub by_canonical: HashMap<String, String>,
    /// edit path -> chunk id
    pub by_edit_path: HashMap<String, String>,
}

fn lower(s: &str) -> String {
    s.to_lowercase()
}

impl ResourceGraph {
    /// Collect all chunk references found in a length-prefixed ASCII string.
    fn refs_in_string(s: &str, out: &mut Vec<String>) {
        if s.starts_with('[') && s.contains(']') {
            out.push(s.to_string());
        }
    }

    /// Parse HLSL sampler bindings from an exported .hlsl file.
    fn samplers_from_hlsl(text: &str, out: &mut Vec<String>) {
        for line in text.lines() {
            let l = line.trim_start();
            if l.starts_with("sampler") || l.starts_with("Sampler") {
                // sampler2D DiffuseS : register(s0);
                let name = l
                    .split_whitespace()
                    .nth(1)
                    .unwrap_or("")
                    .trim_end_matches(&[';', ':'][..]);
                if !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                    out.push(format!("sampler:{name}"));
                }
            }
        }
    }

    /// Build the graph from a project's `named_map.json`, `state.json` and edit files.
    pub fn build(project: &Path) -> Result<Self> {
        let map_path = project.join("named_map.json");
        if !map_path.exists() {
            bail!("named_map.json missing; run export_named first");
        }
        let map: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&map_path)?)?;
        let state = read_state(project)?;

        // edit path -> chunk, from state.json
        let mut edit_to_chunk: HashMap<String, String> = HashMap::new();
        if let Some(cache) = &state {
            for (asset, entry) in &cache.entries {
                let chunk = Path::new(&entry.chunk_rel_path)
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string();
                edit_to_chunk.insert(asset.clone(), chunk);
            }
        }

        let mut g = ResourceGraph::default();
        let entries = map["entries"]
            .as_object()
            .ok_or_else(|| anyhow::anyhow!("entries object missing"))?;

        for (canonical, v) in entries {
            let chunk = v["chunk"].as_str().unwrap_or_default().to_string();
            if chunk.is_empty() {
                continue;
            }
            let key = v["key"].as_str().unwrap_or_default().to_string();
            let category = v["category"].as_str().unwrap_or_default().to_string();
            let leaf_path = v["leaf_path"].as_str().unwrap_or_default().to_string();
            let kind = v["kind"].as_str().unwrap_or("Generic").to_string();
            let source = v["source"].as_str().unwrap_or_default().to_string();

            // find the matching edit path from state.json via chunk
            let edit_path = edit_to_chunk
                .iter()
                .find(|(_, c)| **c == chunk)
                .map(|(p, _)| p.clone())
                .unwrap_or_default();

            let node = ResourceNode {
                chunk: chunk.clone(),
                key: key.clone(),
                canonical: canonical.clone(),
                edit_path: edit_path.clone(),
                category: category.clone(),
                kind,
                leaf_path,
                source,
            };
            g.nodes.insert(chunk.clone(), node);
            if !key.is_empty() {
                g.by_key.insert(lower(&key), chunk.clone());
            }
            g.by_canonical.insert(canonical.clone(), chunk.clone());
            if !edit_path.is_empty() {
                g.by_edit_path.insert(edit_path, chunk.clone());
            }
        }

        // Edges from HLSL sampler declarations in exported shader files
        for (chunk, node) in &g.nodes {
            if node.edit_path.ends_with(".hlsl")
                || node.edit_path.ends_with(".fpa")
                || node.edit_path.ends_with(".fva")
            {
                let p = project.join(&node.edit_path);
                if let Ok(text) = std::fs::read_to_string(&p) {
                    let mut samplers = Vec::new();
                    Self::samplers_from_hlsl(&text, &mut samplers);
                    for s in samplers {
                        g.edges.push(ResourceEdge {
                            from: chunk.clone(),
                            to: s,
                            relation: Relation::SamplerTexture,
                            label: "sampler binding".into(),
                        });
                    }
                }
            }
        }

        // Edges from field references in exported JSON assets
        for (chunk, node) in &g.nodes {
            if node.edit_path.ends_with(".json") {
                let p = project.join(&node.edit_path);
                if let Ok(text) = std::fs::read_to_string(&p)
                    && let Ok(v) = serde_json::from_str::<serde_json::Value>(&text)
                {
                    let mut refs = Vec::new();
                    Self::collect_json_refs(&v, &mut refs);
                    for r in refs {
                        g.edges.push(ResourceEdge {
                            from: chunk.clone(),
                            to: r.clone(),
                            relation: Relation::FieldReference,
                            label: "field reference".into(),
                        });
                    }
                }
            }
        }

        // Resolve edges whose target is a known engine key to a chunk id
        for e in &mut g.edges {
            if let Some(target) = g.by_key.get(&lower(&e.to)) {
                e.to = target.clone();
            }
        }
        Ok(g)
    }

    fn collect_json_refs(v: &serde_json::Value, out: &mut Vec<String>) {
        match v {
            serde_json::Value::String(s) => Self::refs_in_string(s, out),
            serde_json::Value::Array(a) => {
                for x in a {
                    Self::collect_json_refs(x, out);
                }
            }
            serde_json::Value::Object(o) => {
                for x in o.values() {
                    Self::collect_json_refs(x, out);
                }
            }
            _ => {}
        }
    }

    /// Tag20 references stored as length-prefixed ASCII strings in a binary
    /// record (`[CATEGORY]GROUP\INDEX`).
    fn refs_in_bytes(data: &[u8]) -> Vec<String> {
        let mut out = Vec::new();
        let mut offset = 0usize;
        while offset + 4 <= data.len() {
            let len = u32::from_le_bytes(data[offset..offset + 4].try_into().unwrap()) as usize;
            if (3..=256).contains(&len)
                && offset + 4 + len <= data.len()
                && data[offset + 4] == b'['
            {
                let bytes = &data[offset + 4..offset + 4 + len];
                if bytes.iter().all(|b| (0x20..0x7f).contains(b))
                    && let Ok(text) = std::str::from_utf8(bytes)
                {
                    Self::refs_in_string(text, &mut out);
                }
            }
            offset += 1;
        }
        out.sort();
        out.dedup();
        out
    }

    /// Builds the graph from a scanned asset library (unpacked or pack
    /// backed) instead of a project's `named_map.json`: every asset is a node
    /// and the tag20 references inside its bytes are the edges.
    pub fn from_library(library: &crate::engine::project::AssetLibrary) -> Self {
        let mut g = ResourceGraph::default();
        for asset in &library.assets {
            let chunk = asset.chunk_path.display().to_string();
            let node = ResourceNode {
                chunk: chunk.clone(),
                key: asset.key.clone(),
                canonical: asset.leaf_path.clone(),
                edit_path: String::new(),
                category: asset.category.clone(),
                kind: asset.kind.label().to_string(),
                leaf_path: asset.leaf_path.clone(),
                source: asset.source.clone(),
            };
            if !asset.key.is_empty() {
                g.by_key.entry(lower(&asset.key)).or_insert(chunk.clone());
            }
            g.by_canonical
                .insert(asset.leaf_path.clone(), chunk.clone());
            g.nodes.insert(chunk.clone(), node);
        }
        for asset in &library.assets {
            let Some(bytes) = library.read_asset(asset) else {
                continue;
            };
            let from = asset.chunk_path.display().to_string();
            for reference in Self::refs_in_bytes(&bytes) {
                g.edges.push(ResourceEdge {
                    from: from.clone(),
                    to: reference,
                    relation: Relation::FieldReference,
                    label: "field reference".into(),
                });
            }
        }
        for edge in &mut g.edges {
            if let Some(target) = g.by_key.get(&lower(&edge.to)) {
                edge.to = target.clone();
            }
        }
        g
    }

    /// Incoming edges (who depends on `chunk`).
    pub fn dependents(&self, chunk: &str) -> Vec<&ResourceEdge> {
        self.edges.iter().filter(|e| e.to == chunk).collect()
    }
    /// Outgoing edges (what `chunk` depends on).
    pub fn dependencies(&self, chunk: &str) -> Vec<&ResourceEdge> {
        self.edges.iter().filter(|e| e.from == chunk).collect()
    }
    /// Resolve a resource by its engine key (case-insensitive, as the engine does).
    pub fn resolve_key(&self, key: &str) -> Option<&ResourceNode> {
        self.by_key.get(&lower(key)).and_then(|c| self.nodes.get(c))
    }
    /// Convert legacy `AssetLink` stems into chunk ids using name matching.
    pub fn compat_links_for_stem(&self, stem: &str) -> Vec<(String, String, String)> {
        let mut out = Vec::new();
        for (chunk, node) in &self.nodes {
            let base = Path::new(&node.canonical)
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy();
            let edit_base = Path::new(&node.edit_path)
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy();
            if !base.eq_ignore_ascii_case(stem) && !edit_base.eq_ignore_ascii_case(stem) {
                continue;
            }
            for e in &self.edges {
                if e.from == *chunk {
                    let target = self
                        .nodes
                        .get(&e.to)
                        .map(|n| n.canonical.clone())
                        .unwrap_or_else(|| e.to.clone());
                    out.push((
                        format!("{:?}: {}", e.relation, e.label),
                        target,
                        node.category.clone(),
                    ));
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lower_is_case_insensitive() {
        assert_eq!(lower("[SYSTEM]TX\\17"), lower("[system]tx\\17"));
    }
    #[test]
    fn refs_detect_addresses_only() {
        let mut v = Vec::new();
        ResourceGraph::refs_in_string("[15]0\\1", &mut v);
        ResourceGraph::refs_in_string("plain_name", &mut v);
        assert_eq!(v, vec!["[15]0\\1".to_string()]);
    }
    #[test]
    fn byte_refs_find_length_prefixed_tags() {
        let tag = b"[CRATES]MESH\\6";
        let mut data = Vec::new();
        data.extend_from_slice(&(tag.len() as u32).to_le_bytes());
        data.extend_from_slice(tag);
        data.extend_from_slice(&[0u8; 8]);
        assert_eq!(
            ResourceGraph::refs_in_bytes(&data),
            vec!["[CRATES]MESH\\6".to_string()]
        );
    }
}
