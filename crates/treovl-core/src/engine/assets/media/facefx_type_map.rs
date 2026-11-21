//! Static and discovered `type → curve name` tables for FaceFX face graphs.
//!
//! The `type` field of a 24-byte contribution record is a per-rig source-node id
//! assigned at FaceFX authoring time (`FxFaceGraph::Compile`). It is not stored
//! as a table in the shipped `.fxe` files, so it is recovered once per rig with
//! a differential runtime probe (`python/facefx_mapping_probe.py`). This module
//! embeds the bindings known for the shipped rigs and also loads `<rig>.types.json`
//! files written next to the FaceFX dumps for rigs discovered later.
//!
//! See `docs/TREOVL.md` §6.10 for the reverse engineering behind this.

use std::collections::HashMap;
use std::fs;
use std::path::Path;

/// One `type → curve name` binding.
pub struct FaceFxTypeBinding {
    pub type_id: u32,
    pub curve: &'static str,
}

/// A rig's complete type-to-curve table (embedded, known at build time).
pub struct FaceFxTypeTable {
    pub rig: &'static str,
    pub bindings: &'static [FaceFxTypeBinding],
}

/// Bindings recovered from the differential probe for `minionmaster`
/// (`python/out/minionmaster.json` + `chunk_0063_id0x0_face.fxe`), confirmed by
/// exact translation-vector matching. These are the authoritative bindings
/// documented in §6.10.
pub static MINIONMASTER_TYPES: &[FaceFxTypeBinding] = &[
    FaceFxTypeBinding {
        type_id: 99,
        curve: "AU4-Brow Lowerer Right",
    },
    FaceFxTypeBinding {
        type_id: 95,
        curve: "AU4-Brow Lowerer Left",
    },
    FaceFxTypeBinding {
        type_id: 94,
        curve: "Eyebrow_Raise_Right",
    },
    FaceFxTypeBinding {
        type_id: 79,
        curve: "AU10-Upper Lip Raiser",
    },
    FaceFxTypeBinding {
        type_id: 31,
        curve: "AU30-Jaw Sideways",
    },
    FaceFxTypeBinding {
        type_id: 15,
        curve: "Wink_Right",
    },
];

/// Bindings recovered for `scarecrow` (§6.10).
pub static SCARECROW_TYPES: &[FaceFxTypeBinding] = &[
    FaceFxTypeBinding {
        type_id: 6,
        curve: "Size",
    },
    FaceFxTypeBinding {
        type_id: 7,
        curve: "Church",
    },
    FaceFxTypeBinding {
        type_id: 14,
        curve: "Cage",
    },
    FaceFxTypeBinding {
        type_id: 40,
        curve: "OpenWide",
    },
];

/// All embedded type tables. A rig not listed here can still be supplied at
/// runtime via a `<rig>.types.json` file (see [`load_type_maps`]).
pub static FACEFX_TYPE_TABLES: &[FaceFxTypeTable] = &[
    FaceFxTypeTable {
        rig: "minionmaster",
        bindings: MINIONMASTER_TYPES,
    },
    FaceFxTypeTable {
        rig: "scarecrow",
        bindings: SCARECROW_TYPES,
    },
];

/// Looks up a curve name for `type_id` in an embedded table whose rig name is a
/// substring of `rig_lower` (case-insensitive).
pub fn embedded_curve_for_type(rig: &str, type_id: u32) -> Option<&'static str> {
    let lower = rig.to_lowercase();
    FACEFX_TYPE_TABLES
        .iter()
        .find(|table| lower.contains(table.rig))
        .and_then(|table| table.bindings.iter().find(|b| b.type_id == type_id))
        .map(|b| b.curve)
}

/// A type map discovered at runtime from a `<rig>.types.json` file.
#[derive(Debug, Clone, Default)]
pub struct DiscoveredTypeMap {
    pub rig: String,
    pub bindings: HashMap<u32, String>,
}

impl DiscoveredTypeMap {
    /// Reads a `<rig>.types.json` file of the shape
    /// `{"rig": "name", "types": {"99": "AU4-Brow Lowerer Right", ...}}`.
    pub fn from_json(bytes: &[u8]) -> Option<Self> {
        #[derive(serde::Deserialize)]
        struct Raw {
            rig: String,
            types: HashMap<String, String>,
        }
        let raw: Raw = serde_json::from_slice(bytes).ok()?;
        let bindings = raw
            .types
            .into_iter()
            .filter_map(|(k, v)| k.parse::<u32>().ok().map(|k| (k, v)))
            .collect();
        Some(Self {
            rig: raw.rig,
            bindings,
        })
    }
}

/// Loads every `*.types.json` file in `facefx_dir`, keyed by lowercased rig name.
pub fn load_type_maps(facefx_dir: &Path) -> HashMap<String, DiscoveredTypeMap> {
    let mut out = HashMap::new();
    let Ok(entries) = fs::read_dir(facefx_dir) else {
        return out;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if !name.ends_with(".types.json") {
            continue;
        }
        let Ok(bytes) = fs::read(&path) else {
            continue;
        };
        if let Some(map) = DiscoveredTypeMap::from_json(&bytes) {
            out.insert(map.rig.to_lowercase(), map);
        }
    }
    out
}

/// Looks up a curve name for `type_id`, preferring a discovered map and falling
/// back to the embedded tables.
pub fn curve_for_type(
    rig: &str,
    type_id: u32,
    discovered: &HashMap<String, DiscoveredTypeMap>,
) -> Option<String> {
    let lower = rig.to_lowercase();
    for (key, map) in discovered {
        if lower.contains(key)
            && let Some(curve) = map.bindings.get(&type_id)
        {
            return Some(curve.clone());
        }
    }
    embedded_curve_for_type(rig, type_id).map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_minionmaster_bindings() {
        assert_eq!(
            embedded_curve_for_type("minionmaster", 99),
            Some("AU4-Brow Lowerer Right")
        );
        assert_eq!(
            embedded_curve_for_type("minionmaster", 31),
            Some("AU30-Jaw Sideways")
        );
        assert_eq!(embedded_curve_for_type("minionmaster", 42), None);
        assert_eq!(embedded_curve_for_type("scarecrow", 6), Some("Size"));
    }

    #[test]
    fn discovered_map_overrides_embedded() {
        let json = br#"{"rig":"minionmaster","types":{"99":"Override Curve"}}"#;
        let map = DiscoveredTypeMap::from_json(json).expect("map");
        let mut maps = HashMap::new();
        maps.insert("minionmaster".to_string(), map);
        assert_eq!(
            curve_for_type("minionmaster", 99, &maps).as_deref(),
            Some("Override Curve")
        );
        assert_eq!(
            curve_for_type("minionmaster", 31, &maps).as_deref(),
            Some("AU30-Jaw Sideways")
        );
    }

    #[test]
    fn malformed_json_is_rejected() {
        assert!(DiscoveredTypeMap::from_json(b"not json").is_none());
    }
}
