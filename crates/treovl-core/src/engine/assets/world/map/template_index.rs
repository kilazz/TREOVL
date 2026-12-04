//! Minimal map template/pack resolution abstraction ported from TowerHeart
//! (`src/formats/map/placement.hpp` + TemplateIndex). Kept as pure functions
//! on primitive TREOVL types so it does not depend on TowerHeart's full
//! ObjectTemplate/TemplateIndex implementation.

use std::collections::HashMap;

/// A placed structure with a numeric state (e.g. intact/destroyed).
#[derive(Debug, Clone, Default)]
pub struct MapStructure {
    pub name: String,
    pub state: u32,
}

/// Count how many structures are in each state.
pub fn structure_state_counts(structures: &[MapStructure]) -> HashMap<u32, usize> {
    let mut counts = HashMap::new();
    for s in structures {
        *counts.entry(s.state).or_insert(0) += 1;
    }
    counts
}

/// Resolve the pack name that holds a given model, given a list of
/// (model_name, pack_name) pairs.
pub fn model_pack_for<'a>(pairs: &'a [(String, String)], model: &str) -> Option<&'a str> {
    pairs
        .iter()
        .find(|(m, _)| m == model)
        .map(|(_, p)| p.as_str())
}

/// Resolve pack names for a list of global ids, given a (global_id, pack_name)
/// lookup table.
pub fn packs_for_global_id(lookup: &[(u32, String)], ids: &[u32]) -> Vec<String> {
    let mut out = Vec::new();
    for id in ids {
        if let Some((_, pack)) = lookup.iter().find(|(g, _)| g == id) {
            if !out.contains(pack) {
                out.push(pack.clone());
            }
        }
    }
    out
}

/// Resolve pack names referenced by a resource table (list of global ids).
pub fn packs_of_resource_table(lookup: &[(u32, String)], table: &[u32]) -> Vec<String> {
    packs_for_global_id(lookup, table)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_states() {
        let s = vec![
            MapStructure { name: "a".into(), state: 0 },
            MapStructure { name: "b".into(), state: 1 },
            MapStructure { name: "c".into(), state: 0 },
        ];
        let c = structure_state_counts(&s);
        assert_eq!(c.get(&0), Some(&2));
        assert_eq!(c.get(&1), Some(&1));
    }

    #[test]
    fn model_pack() {
        let pairs = vec![("chest".to_string(), "props.prp".to_string())];
        assert_eq!(model_pack_for(&pairs, "chest"), Some("props.prp"));
        assert_eq!(model_pack_for(&pairs, "missing"), None);
    }

    #[test]
    fn packs_for_ids() {
        let lookup = vec![(1u32, "a.prp".to_string()), (2, "b.prp".to_string())];
        let out = packs_for_global_id(&lookup, &[1, 2, 1]);
        assert_eq!(out, vec!["a.prp".to_string(), "b.prp".to_string()]);
    }

    #[test]
    fn packs_of_table() {
        let lookup = vec![(7u32, "x.prp".to_string())];
        assert_eq!(packs_of_resource_table(&lookup, &[7]), vec!["x.prp".to_string()]);
    }
}
