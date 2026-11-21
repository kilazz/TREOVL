//! Semantic classification of compiled FaceFX graph nodes.
//!
//! The shipped O1/O2 graphs contain only `CombinerNode` (kind 0) and
//! `BonePoseNode` (kind 4) — the `FxMorphTargetNode` / `FxPhonemeMap` /
//! material-parameter node kinds from the SDK RTTI are never used in game
//! data. Morph targets, visemes (phonemes) and material-style channels are
//! encoded as *named* nodes instead:
//!
//! - `AU4-Brow Lowerer Left`, `AU10-Upper Lip Raiser` — FACS Action Units
//!   (morph targets),
//! - `Visime_T,S`, `Visime_R`, `Visime_IH` — lip-sync visemes / phonemes,
//! - other named nodes are ordinary bone-pose drivers or combiners.
//!
//! This module classifies nodes by name + kind and exposes the evaluated
//! value of each semantic channel per frame. No FaceFXDLL or editable graph
//! is needed.

use super::facefx_graph_eval::{CompiledFaceGraph, evaluate_graph};
use std::collections::HashMap;

/// Semantic role of a compiled graph node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeSemantic {
    /// FACS Action Unit / named morph target (`AU*`, `*-Jaw Drop`, ...).
    MorphTarget,
    /// Lip-sync viseme / phoneme (`Visime_*`).
    Phoneme,
    /// Ordinary bone-pose driver (kind 4, no special name).
    BonePose,
    /// Combiner / intermediate node (kind 0).
    Combiner,
    /// SDK kind 6 (material parameter) — not present in shipped files.
    MaterialParameter,
    /// SDK kind 5/7 (morph node) — not present in shipped files.
    MorphNode,
    Other,
}

impl NodeSemantic {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::MorphTarget => "morph_target",
            Self::Phoneme => "phoneme",
            Self::BonePose => "bone_pose",
            Self::Combiner => "combiner",
            Self::MaterialParameter => "material_parameter",
            Self::MorphNode => "morph_node",
            Self::Other => "other",
        }
    }
}

/// Classifies a node by name and compiled kind. Name patterns take priority
/// because shipped data encodes morphs/visemes as `BonePoseNode` kind 4.
pub fn classify_node(name: &str, kind: u32) -> NodeSemantic {
    let upper = name.to_ascii_uppercase();
    if upper.starts_with("VISIME_") || upper.starts_with("PHONEME_") {
        NodeSemantic::Phoneme
    } else if upper.starts_with("AU") && name.len() > 2 && name.as_bytes()[2].is_ascii_digit() {
        NodeSemantic::MorphTarget
    } else if kind == 6 {
        NodeSemantic::MaterialParameter
    } else if kind == 5 || kind == 7 {
        NodeSemantic::MorphNode
    } else if kind == 4 {
        NodeSemantic::BonePose
    } else if kind == 0 {
        NodeSemantic::Combiner
    } else {
        NodeSemantic::Other
    }
}

/// A classified node with its index in the compiled graph.
#[derive(Debug, Clone, PartialEq)]
pub struct SemanticNode {
    pub node_index: usize,
    pub name: String,
    pub kind: u32,
    pub semantic: NodeSemantic,
}

/// Classifies every node of a compiled graph and indexes the semantic groups.
#[derive(Debug, Clone)]
pub struct SemanticGraph {
    pub nodes: Vec<SemanticNode>,
    pub morph_targets: Vec<usize>,
    pub phonemes: Vec<usize>,
    pub material_params: Vec<usize>,
    pub morph_nodes: Vec<usize>,
}

impl SemanticGraph {
    pub fn from_graph(graph: &CompiledFaceGraph) -> Self {
        let mut out = Self {
            nodes: Vec::with_capacity(graph.nodes.len()),
            morph_targets: Vec::new(),
            phonemes: Vec::new(),
            material_params: Vec::new(),
            morph_nodes: Vec::new(),
        };
        for (i, node) in graph.nodes.iter().enumerate() {
            let name = graph
                .names
                .get(node.name_idx as usize)
                .cloned()
                .unwrap_or_default();
            let semantic = classify_node(&name, node.kind);
            match semantic {
                NodeSemantic::MorphTarget => out.morph_targets.push(i),
                NodeSemantic::Phoneme => out.phonemes.push(i),
                NodeSemantic::MaterialParameter => out.material_params.push(i),
                NodeSemantic::MorphNode => out.morph_nodes.push(i),
                _ => {}
            }
            out.nodes.push(SemanticNode {
                node_index: i,
                name,
                kind: node.kind,
                semantic,
            });
        }
        out
    }

    /// Evaluates the graph for one frame and returns the current value of
    /// every semantic channel, keyed by node name.
    pub fn sample(
        &self,
        graph: &mut CompiledFaceGraph,
        curve_values: &HashMap<String, f32>,
    ) -> HashMap<String, f32> {
        evaluate_graph(graph, curve_values);
        self.nodes
            .iter()
            .filter_map(|n| {
                graph
                    .values
                    .get(n.node_index)
                    .copied()
                    .map(|v| (n.name.clone(), v))
            })
            .collect()
    }

    /// The phoneme/viseme bindings: `(phoneme label, node index, node name)`.
    pub fn phoneme_bindings(&self) -> Vec<(String, usize, String)> {
        self.phonemes
            .iter()
            .filter_map(|&i| self.nodes.get(i))
            .map(|n| (n.name.clone(), n.node_index, n.name.clone()))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::facefx_graph_eval::parse_compiled_face_graph;

    #[test]
    fn classify_by_name_and_kind() {
        assert_eq!(
            classify_node("AU4-Brow Lowerer Left", 4),
            NodeSemantic::MorphTarget
        );
        assert_eq!(classify_node("AU26-Jaw Drop", 4), NodeSemantic::MorphTarget);
        assert_eq!(classify_node("Visime_T,S", 4), NodeSemantic::Phoneme);
        assert_eq!(classify_node("PHONEME_OO", 0), NodeSemantic::Phoneme);
        assert_eq!(classify_node("Eyebrow_Outer_L", 4), NodeSemantic::BonePose);
        assert_eq!(classify_node("browscombiner", 0), NodeSemantic::Combiner);
        assert_eq!(
            classify_node("mat_param", 6),
            NodeSemantic::MaterialParameter
        );
        assert_eq!(classify_node("morph", 5), NodeSemantic::MorphNode);
    }

    #[test]
    fn classify_real_graph() {
        // borius.fxa has 8 Visime_* nodes + many AU* morph targets.
        let path =
            r"E:\Games\SteamLibrary\steamapps\common\Overlord II\Resources\FaceFX\borius.fxa";
        let Ok(d) = std::fs::read(path) else {
            return;
        };
        let g = parse_compiled_face_graph(&d).expect("graph");
        let s = SemanticGraph::from_graph(&g);
        assert!(!s.phonemes.is_empty(), "borius has Visime_* nodes");
        assert!(!s.morph_targets.is_empty(), "borius has AU* nodes");
        assert!(s.phoneme_bindings().iter().any(|b| b.0.contains("Visime")));
    }
}
