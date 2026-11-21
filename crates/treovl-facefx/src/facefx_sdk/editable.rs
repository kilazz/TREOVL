//! Editable `FxFaceGraph` and the `FxCompiledFaceGraph::Compile` port.
//!
//! The editable graph is reconstructed from the editor-side code statically
//! linked into `Overlord2.exe.unpacked.exe` (`FxFaceGraph.cpp`,
//! `FxFaceGraphNode.cpp`, `FxFaceGraphNodeLink.cpp`). `compile()` is a faithful
//! Rust port of `FUN_00A5B800` (1780 bytes, `_preCompile` hook) and its helper
//! `FUN_00A59F50`:
//!
//! 1. collect terminal nodes (`outputsPtr == 0`),
//! 2. append leaf terminals first, registering each name → index,
//! 3. walk each terminal's input links post-order, appending previously unseen
//!    sources so every source gets a lower index than its consumer,
//! 4. resolve source `FxName`s to those integer indices and emit the 0x14-byte
//!    compiled links.
//!
//! `decompile()` is the inverse: compiled nodes become editable nodes (kind →
//! class name, floats → min/max, links → source names), so a shipped FXE can
//! be opened, edited as JSON, and compiled back.

use crate::facefx_graph_eval::{CompiledFaceGraph, GraphLink, GraphNode};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// Compiled node `kind` ↔ SDK class name (table at Overlord2.exe `0xBCB458`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NodeClass {
    Combiner,
    Delta,
    CurrentTime,
    GenericTarget,
    BonePose,
    MorphTarget,
    MaterialParameter,
    Morph,
}

impl NodeClass {
    pub fn from_kind(kind: u32) -> Option<Self> {
        Some(match kind {
            0 => Self::Combiner,
            1 => Self::Delta,
            2 => Self::CurrentTime,
            3 => Self::GenericTarget,
            4 => Self::BonePose,
            5 => Self::MorphTarget,
            6 => Self::MaterialParameter,
            7 => Self::Morph,
            _ => return None,
        })
    }
    pub fn kind(self) -> u32 {
        match self {
            Self::Combiner => 0,
            Self::Delta => 1,
            Self::CurrentTime => 2,
            Self::GenericTarget => 3,
            Self::BonePose => 4,
            Self::MorphTarget => 5,
            Self::MaterialParameter => 6,
            Self::Morph => 7,
        }
    }
    pub fn class_name(self) -> &'static str {
        match self {
            Self::Combiner => "FxCombinerNode",
            Self::Delta => "FxDeltaNode",
            Self::CurrentTime => "FxCurrentTimeNode",
            Self::GenericTarget => "FxGenericTargetNode",
            Self::BonePose => "FxBonePoseNode",
            Self::MorphTarget => "FxMorphTargetNode",
            Self::MaterialParameter => "FUnrealFaceFXMaterialParameterNode",
            Self::Morph => "FUnrealFaceFXMorphNode",
        }
    }
}

/// The 11 link-function types, in SDK registration order (`LFT_Invalid = -1`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LinkFn {
    Null,
    Linear,
    Quadratic,
    Cubic,
    Sqrt,
    Negate,
    Inverse,
    OneClamp,
    Constant,
    Corrective,
    ClampedLinear,
}

impl LinkFn {
    pub fn from_id(id: u32) -> Option<Self> {
        Some(match id {
            0 => Self::Null,
            1 => Self::Linear,
            2 => Self::Quadratic,
            3 => Self::Cubic,
            4 => Self::Sqrt,
            5 => Self::Negate,
            6 => Self::Inverse,
            7 => Self::OneClamp,
            8 => Self::Constant,
            9 => Self::Corrective,
            10 => Self::ClampedLinear,
            _ => return None,
        })
    }
    pub fn id(self) -> u32 {
        match self {
            Self::Null => 0,
            Self::Linear => 1,
            Self::Quadratic => 2,
            Self::Cubic => 3,
            Self::Sqrt => 4,
            Self::Negate => 5,
            Self::Inverse => 6,
            Self::OneClamp => 7,
            Self::Constant => 8,
            Self::Corrective => 9,
            Self::ClampedLinear => 10,
        }
    }
}

/// One editable link: a source `FxName` (string), an `LFT_` type and its
/// parameter object (up to 8 floats in the compiled form).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EditableLink {
    pub source: String,
    pub link_fn: LinkFn,
    #[serde(default)]
    pub params: Vec<f32>,
}

/// An editable user property. Full binary layout is not needed for editing —
/// the raw 0x20-byte record is preserved for roundtrip fidelity.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EditableProperty {
    pub name: String,
    /// Raw 0x20-byte on-disk record (hex serialized by serde as numbers).
    #[serde(default)]
    pub raw: Vec<u8>,
}

/// One editable graph node.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EditableNode {
    pub name: String,
    pub class: NodeClass,
    /// Compiled `floats[0]` = editable `min`, `floats[2]` = editable `max`.
    pub min: f32,
    pub max: f32,
    /// Editable `inputOperation` → compiled `flags` word.
    #[serde(default)]
    pub input_operation: u32,
    #[serde(default)]
    pub links: Vec<EditableLink>,
    #[serde(default)]
    pub properties: Vec<EditableProperty>,
}

impl EditableNode {
    pub fn new(name: impl Into<String>, class: NodeClass) -> Self {
        Self {
            name: name.into(),
            class,
            min: 0.0,
            max: 1.0,
            input_operation: 0,
            links: Vec::new(),
            properties: Vec::new(),
        }
    }
}

/// An editable group (FxFaceGraph `groups` array).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EditableGroup {
    pub name: String,
    #[serde(default)]
    pub nodes: Vec<String>,
}

/// The editable graph — the property-editor document.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EditableFaceGraph {
    /// The FXE name table, preserved so compiled `name_idx` values are stable.
    #[serde(default)]
    pub name_table: Vec<String>,
    pub nodes: Vec<EditableNode>,
    #[serde(default)]
    pub groups: Vec<EditableGroup>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum CompileError {
    DuplicateName(String),
    UnknownLinkSource(String),
    InvalidLinkFn(u32),
    InvalidNodeKind(u32),
    NodeCountMismatch { expected: usize, got: usize },
}

impl std::fmt::Display for CompileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::DuplicateName(n) => write!(f, "duplicate node name: {n}"),
            Self::UnknownLinkSource(n) => write!(f, "link source not found: {n}"),
            Self::InvalidLinkFn(id) => write!(f, "invalid link-function id: {id}"),
            Self::InvalidNodeKind(k) => write!(f, "invalid node kind: {k}"),
            Self::NodeCountMismatch { expected, got } => {
                write!(f, "node count mismatch: expected {expected}, got {got}")
            }
        }
    }
}
impl std::error::Error for CompileError {}

fn reciprocal(v: f32) -> f32 {
    if v == 0.0 { 1.0 } else { 1.0 / v }
}

/// Resolves a node's name to its FXE name-table index, appending it if new.
fn name_index(name_table: &mut Vec<String>, lookup: &mut HashMap<String, u32>, name: &str) -> u32 {
    if let Some(&i) = lookup.get(name) {
        return i;
    }
    let i = name_table.len() as u32;
    name_table.push(name.to_string());
    lookup.insert(name.to_string(), i);
    i
}

/// Port of `FUN_00A5B800`. Produces a compiled graph whose node order matches
/// the SDK: terminals first (leaves before consumers), then post-order walks
/// of every terminal's dependency tree.
pub fn compile(editable: &EditableFaceGraph) -> Result<CompiledFaceGraph, CompileError> {
    let name_table = editable.name_table.clone();
    let mut lookup: HashMap<String, u32> = HashMap::new();
    for (i, n) in name_table.iter().enumerate() {
        if lookup.insert(n.clone(), i as u32).is_some() {
            return Err(CompileError::DuplicateName(n.clone()));
        }
    }

    // Index editable nodes by name (the SDK uses a djb2 name hash; a HashMap
    // has identical lookup semantics for our purposes).
    let mut by_name: HashMap<&str, usize> = HashMap::new();
    for (i, node) in editable.nodes.iter().enumerate() {
        if by_name.insert(&node.name, i).is_some() {
            return Err(CompileError::DuplicateName(node.name.clone()));
        }
    }

    // Terminal nodes = those with no outgoing links (nothing consumes them).
    // We derive outputs from the links themselves rather than storing an
    // outputsPtr, which is equivalent.
    let mut has_output: HashSet<usize> = HashSet::new();
    for node in &editable.nodes {
        for link in &node.links {
            let src = *by_name
                .get(link.source.as_str())
                .ok_or_else(|| CompileError::UnknownLinkSource(link.source.clone()))?;
            has_output.insert(src);
        }
    }
    let terminals: Vec<usize> = (0..editable.nodes.len())
        .filter(|i| !has_output.contains(i))
        .collect();

    // Compiled output order: source node index for each editable node.
    let mut compiled_order: Vec<usize> = Vec::with_capacity(editable.nodes.len());
    let mut emitted: HashSet<usize> = HashSet::new();

    let emit = |idx: usize, compiled_order: &mut Vec<usize>, emitted: &mut HashSet<usize>| {
        if emitted.insert(idx) {
            compiled_order.push(idx);
        }
    };

    // Recursive post-order walk over input links.
    fn walk(
        idx: usize,
        editable: &EditableFaceGraph,
        by_name: &HashMap<&str, usize>,
        compiled_order: &mut Vec<usize>,
        emitted: &mut HashSet<usize>,
    ) {
        if emitted.contains(&idx) {
            return;
        }
        // Mark first to avoid cycles.
        emitted.insert(idx);
        for link in &editable.nodes[idx].links {
            if let Some(&src) = by_name.get(link.source.as_str()) {
                walk(src, editable, by_name, compiled_order, emitted);
            }
        }
        compiled_order.push(idx);
    }

    // Pass 1: leaf terminals (linkCount == 0).
    for &t in &terminals {
        if editable.nodes[t].links.is_empty() {
            emit(t, &mut compiled_order, &mut emitted);
        }
    }
    // Pass 2: every terminal's dependency tree, post-order.
    for &t in &terminals {
        walk(t, editable, &by_name, &mut compiled_order, &mut emitted);
    }
    // Any nodes not reachable from a terminal (e.g. in a cycle) still get a
    // slot so the SDK's 1:1 assert holds.
    for i in 0..editable.nodes.len() {
        if !emitted.contains(&i) {
            walk(i, editable, &by_name, &mut compiled_order, &mut emitted);
        }
    }

    if compiled_order.len() != editable.nodes.len() {
        return Err(CompileError::NodeCountMismatch {
            expected: editable.nodes.len(),
            got: compiled_order.len(),
        });
    }

    // Map editable node index → compiled index.
    let mut compiled_index: HashMap<usize, u32> = HashMap::new();
    for (ci, &ei) in compiled_order.iter().enumerate() {
        compiled_index.insert(ei, ci as u32);
    }

    // Build compiled nodes.
    let mut nodes = Vec::with_capacity(compiled_order.len());
    let mut names = name_table.clone();
    for &ei in &compiled_order {
        let enode = &editable.nodes[ei];
        let name_idx = name_index(&mut names, &mut lookup, &enode.name);
        let links = enode
            .links
            .iter()
            .map(|l| {
                let src_e = *by_name
                    .get(l.source.as_str())
                    .ok_or_else(|| CompileError::UnknownLinkSource(l.source.clone()))?;
                let src = *compiled_index
                    .get(&src_e)
                    .ok_or_else(|| CompileError::UnknownLinkSource(l.source.clone()))?;
                Ok(GraphLink {
                    src,
                    link_type: l.link_fn.id(),
                    params: l.params.clone(),
                })
            })
            .collect::<Result<Vec<_>, CompileError>>()?;
        let mut props_raw = Vec::new();
        for p in &enode.properties {
            props_raw.extend_from_slice(&p.raw);
        }
        nodes.push(GraphNode {
            kind: enode.class.kind(),
            name_idx,
            floats: [
                enode.min,
                reciprocal(enode.min),
                enode.max,
                reciprocal(enode.max),
            ],
            flags: enode.input_operation,
            links,
            props_raw,
        });
    }

    let values = vec![0.0; nodes.len()];
    Ok(CompiledFaceGraph {
        nodes,
        names,
        values,
        array_offset: 0,
        array_end: 0,
    })
}

/// Inverse of [`compile`]: opens a shipped compiled graph as an editable one.
pub fn decompile(graph: &CompiledFaceGraph) -> EditableFaceGraph {
    let nodes = graph
        .nodes
        .iter()
        .map(|n| {
            let name = graph
                .names
                .get(n.name_idx as usize)
                .cloned()
                .unwrap_or_default();
            let links = n
                .links
                .iter()
                .map(|l| EditableLink {
                    source: graph
                        .nodes
                        .get(l.src as usize)
                        .and_then(|src| graph.names.get(src.name_idx as usize))
                        .cloned()
                        .unwrap_or_default(),
                    link_fn: LinkFn::from_id(l.link_type).unwrap_or(LinkFn::Null),
                    params: l.params.clone(),
                })
                .collect();
            let class = NodeClass::from_kind(n.kind).unwrap_or(NodeClass::Combiner);
            let mut props = Vec::new();
            for chunk in n.props_raw.chunks(32) {
                if chunk.len() == 32 {
                    props.push(EditableProperty {
                        name: String::new(),
                        raw: chunk.to_vec(),
                    });
                }
            }
            EditableNode {
                name,
                class,
                min: n.floats[0],
                max: n.floats[2],
                input_operation: n.flags,
                links,
                properties: props,
            }
        })
        .collect();
    EditableFaceGraph {
        name_table: graph.names.clone(),
        nodes,
        groups: Vec::new(),
    }
}

/// Serializes an editable graph to a JSON document for the property editor.
pub fn to_json(graph: &EditableFaceGraph) -> Result<String, serde_json::Error> {
    serde_json::to_string_pretty(graph)
}

/// Parses an edited JSON document back into an editable graph.
pub fn from_json(json: &str) -> Result<EditableFaceGraph, serde_json::Error> {
    serde_json::from_str(json)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn class_and_linkfn_tables() {
        for k in 0..=7 {
            let c = NodeClass::from_kind(k).unwrap();
            assert_eq!(c.kind(), k);
            assert!(!c.class_name().is_empty());
        }
        assert_eq!(NodeClass::from_kind(8), None);
        for id in 0..=10 {
            assert_eq!(LinkFn::from_id(id).unwrap().id(), id);
        }
        assert_eq!(LinkFn::from_id(11), None);
    }

    #[test]
    fn compile_assigns_sources_before_consumers() {
        let g = EditableFaceGraph {
            name_table: vec![],
            nodes: vec![
                EditableNode::new("consumer", NodeClass::Combiner),
                EditableNode::new("source", NodeClass::BonePose),
            ],
            groups: vec![],
        };
        // consumer links to source.
        let mut g = g;
        g.nodes[0].links.push(EditableLink {
            source: "source".into(),
            link_fn: LinkFn::Linear,
            params: vec![],
        });
        let compiled = compile(&g).unwrap();
        assert_eq!(compiled.nodes.len(), 2);
        // Source must come first (lower index).
        let src_idx = compiled.names.iter().position(|n| n == "source").unwrap() as u32;
        assert_eq!(compiled.nodes[0].name_idx, src_idx);
        assert_eq!(compiled.nodes[1].links[0].src, 0);
    }

    #[test]
    fn decompile_compile_roundtrip_preserves_structure() {
        let path =
            r"E:\Games\SteamLibrary\steamapps\common\Overlord II\Resources\FaceFX\borius.fxa";
        let Ok(data) = std::fs::read(path) else {
            return;
        };
        let original =
            crate::facefx_graph_eval::parse_compiled_face_graph(&data)
                .expect("graph");
        let editable = decompile(&original);
        let rebuilt = compile(&editable).expect("compile");
        assert_eq!(rebuilt.nodes.len(), original.nodes.len());
        // Structural equality: kinds, names, flags, floats, links.
        for (a, b) in original.nodes.iter().zip(rebuilt.nodes.iter()) {
            assert_eq!(a.kind, b.kind);
            assert_eq!(a.floats, b.floats);
            assert_eq!(a.flags, b.flags);
            assert_eq!(a.links.len(), b.links.len());
            // Names may be re-indexed; compare by resolved name.
            let an = original.names.get(a.name_idx as usize);
            let bn = rebuilt.names.get(b.name_idx as usize);
            assert_eq!(an, bn);
        }
    }

    /// Mass validation: every shipped O2 face graph (.fxa and *_face.fxe in
    /// Resources/FaceFX) must survive decompile → compile → serialize with a
    /// byte-identical node array. This is the strongest proof that the Compile
    /// port matches the SDK for all shipped data, not just a sample.
    #[test]
    fn all_shipped_graphs_roundtrip_byte_exact() {
        let dir = r"E:\Games\SteamLibrary\steamapps\common\Overlord II\Resources\FaceFX";
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        let mut checked = 0usize;
        let mut failures = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            let is_graph =
                name.ends_with(".fxa") || (name.ends_with(".fxe") && name.contains("_face"));
            if !is_graph {
                continue;
            }
            let Ok(data) = std::fs::read(&path) else {
                continue;
            };
            let Some(original) =
                crate::facefx_graph_eval::parse_compiled_face_graph(&data)
            else {
                continue;
            };
            let editable = decompile(&original);
            let Ok(rebuilt) = compile(&editable) else {
                failures.push(format!("{name}: compile failed"));
                continue;
            };
            let original_bytes =
                crate::facefx_graph_eval::serialize_node_array(&original);
            let rebuilt_bytes =
                crate::facefx_graph_eval::serialize_node_array(&rebuilt);
            if original_bytes != rebuilt_bytes {
                failures.push(format!("{name}: node array differs"));
            }
            checked += 1;
        }
        assert!(
            checked >= 20,
            "expected >= 20 shipped graphs, checked {checked}"
        );
        assert!(failures.is_empty(), "roundtrip failures: {failures:?}");
        eprintln!("mass roundtrip OK: {checked} graphs byte-identical");
    }

    #[test]
    fn json_roundtrip() {
        let g = EditableFaceGraph {
            name_table: vec!["a".into(), "b".into()],
            nodes: vec![EditableNode::new("a", NodeClass::BonePose)],
            groups: vec![],
        };
        let json = to_json(&g).unwrap();
        let back = from_json(&json).unwrap();
        assert_eq!(back, g);
    }
}
