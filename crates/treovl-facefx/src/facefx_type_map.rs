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

/// Looks up a curve name for `type_id` in discovered `<rig>.types.json` maps.
/// Shipped rigs without a map are resolved by static FXE reconstruction in
/// `treovl-core`, so no embedded fallback table is kept here.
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
    None
}

// ---------------------------------------------------------------------------
// Static reconstruction from the on-disk face graph
// ---------------------------------------------------------------------------

use crate::facefx_mapping::{FACEFX_RIG_MAPPINGS, FaceFxRigMapping};

/// Rounds a translation component to 5 decimals for exact float matching
/// between the on-disk deltas and the probed bone contributions.
fn quant(v: f32) -> i64 {
    (v as f64 * 100_000.0).round() as i64
}

/// Reconstructs `type → curve name` **statically** from a compiled face graph
/// (`.fxe`) and a rig's embedded bone mapping, without FaceFXDLL.
///
/// Each 24-byte contribution record in the face graph is
/// `[u32 type][u32 bone_name_index][f32 x][f32 y][f32 z][f32 w]`. `bone_name_index`
/// is 1-based. The `(bone name, translation delta)` pair is matched against the
/// `FaceFxBoneContribution` entries of every curve in `mapping`; a match binds
/// that record's `type` to the curve. This reproduces exactly the bindings that
/// the differential runtime probe found (e.g. 13 on `minionmaster`), but reads
/// them from the shipped file.
pub fn derive_type_curve_table_static(
    face_graph: &[u8],
    mapping: &FaceFxRigMapping,
) -> Vec<(u32, String)> {
    let bones = &mapping.rest_bones;
    // Pre-index curve translations by (bone, quantized delta).
    let mut lookup: std::collections::HashMap<(String, (i64, i64, i64)), String> =
        std::collections::HashMap::new();
    for track in &mapping.mappings {
        for contribution in &track.bones {
            let t = contribution.translation;
            let key = (
                contribution.bone.clone(),
                (quant(t.x), quant(t.y), quant(t.z)),
            );
            lookup.entry(key).or_insert_with(|| track.curve.clone());
        }
    }

    // Scan every 4-byte offset for plausible contribution records. The 24-byte
    // stream has no stored start and can be unaligned; `second` is a 1-based
    // bone index whose on-disk range can exceed the rig's visible bone count,
    // so classify by shape and validate the index only when matching below.
    let mut votes: std::collections::HashMap<u32, std::collections::HashMap<String, usize>> =
        std::collections::HashMap::new();
    let limit = face_graph.len().saturating_sub(24);
    let mut o = 0usize;
    while o <= limit {
        let first = u32::from_le_bytes([
            face_graph[o],
            face_graph[o + 1],
            face_graph[o + 2],
            face_graph[o + 3],
        ]);
        let second = u32::from_le_bytes([
            face_graph[o + 4],
            face_graph[o + 5],
            face_graph[o + 6],
            face_graph[o + 7],
        ]);
        let vals = [
            f32::from_le_bytes([
                face_graph[o + 8],
                face_graph[o + 9],
                face_graph[o + 10],
                face_graph[o + 11],
            ]),
            f32::from_le_bytes([
                face_graph[o + 12],
                face_graph[o + 13],
                face_graph[o + 14],
                face_graph[o + 15],
            ]),
            f32::from_le_bytes([
                face_graph[o + 16],
                face_graph[o + 17],
                face_graph[o + 18],
                face_graph[o + 19],
            ]),
            f32::from_le_bytes([
                face_graph[o + 20],
                face_graph[o + 21],
                face_graph[o + 22],
                face_graph[o + 23],
            ]),
        ];
        let finite = vals.iter().all(|v| v.is_finite() && v.abs() < 1.0e3);
        // A contribution has x/y/z deltas of meaningful magnitude and w near -1.
        // Bone-rest records put the quaternion component (~-1) in values[2].
        let contribution_shape = (-1.05..=-0.95).contains(&vals[3])
            && vals[0].abs() < 0.5
            && vals[1].abs() < 0.5
            && vals[2].abs() < 0.5
            && vals[..3].iter().any(|v| v.abs() > 0.003);
        if first != 0
            && first < 200
            && first != 0x8000_0000
            && (1..200).contains(&second)
            && finite
            && contribution_shape
        {
            let idx = second as usize;
            if idx <= bones.len() {
                let bone = bones[idx - 1].name.as_str();
                let key = (
                    bone.to_string(),
                    (quant(vals[0]), quant(vals[1]), quant(vals[2])),
                );
                if let Some(curve) = lookup.get(&key) {
                    *votes
                        .entry(first)
                        .or_default()
                        .entry(curve.clone())
                        .or_default() += 1;
                }
            }
        }
        o += 1; // records are not necessarily 4-byte aligned
    }

    // Winner per type, deterministic order.
    let mut out: Vec<(u32, String)> = votes
        .into_iter()
        .filter_map(|(t, c)| {
            c.into_iter()
                .max_by_key(|(_, n)| *n)
                .map(|(curve, _)| (t, curve))
        })
        .collect();
    out.sort_by_key(|(t, _)| *t);
    out
}

/// Convenience wrapper: derives the type table for the rig whose name is a
/// substring of `rig` using the embedded bone mapping, or returns an empty
/// vector when the rig has no embedded mapping.
pub fn derive_type_curve_table_for_rig(face_graph: &[u8], rig: &str) -> Vec<(u32, String)> {
    let lower = rig.to_lowercase();
    let Some(mapping) = FACEFX_RIG_MAPPINGS
        .iter()
        .find(|m| lower.contains(&m.rig) || m.rig.contains(&lower))
    else {
        return Vec::new();
    };
    derive_type_curve_table_static(face_graph, mapping)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discovered_map_lookup_has_no_embedded_fallback() {
        assert_eq!(curve_for_type("minionmaster", 99, &HashMap::new()), None);
        let json = br#"{"rig":"minionmaster","types":{"99":"Override Curve"}}"#;
        let map = DiscoveredTypeMap::from_json(json).expect("map");
        let mut maps = HashMap::new();
        maps.insert("minionmaster".to_string(), map);
        assert_eq!(
            curve_for_type("minionmaster", 99, &maps).as_deref(),
            Some("Override Curve")
        );
        assert_eq!(curve_for_type("minionmaster", 31, &maps), None);
    }

    #[test]
    fn malformed_json_is_rejected() {
        assert!(DiscoveredTypeMap::from_json(b"not json").is_none());
    }

    #[test]
    fn static_reader_derives_type_curve_from_contribution_records() {
        use crate::facefx_mapping::{
            FaceFxBoneContribution, FaceFxBoneTrackMapping, FaceFxRestBone,
        };
        use treovl_base::math::{Vector3, Vector4};

        let track = vec![FaceFxBoneTrackMapping {
            curve: "TestCurve".to_string(),
            bones: vec![FaceFxBoneContribution {
                bone: "TestBone".to_string(),
                translation: Vector3 {
                    x: 0.0,
                    y: -0.0222,
                    z: 0.0,
                },
                rotation: Vector4 {
                    x: 0.0,
                    y: 0.0,
                    z: 0.0,
                    w: 0.0,
                },
            }],
        }];
        let bones = vec![FaceFxRestBone {
            name: "TestBone".to_string(),
            translation: Vector3 {
                x: 0.0,
                y: 0.0,
                z: 0.0,
            },
            rotation: Vector4 {
                x: 0.0,
                y: 0.0,
                z: 0.0,
                w: 1.0,
            },
        }];
        let mapping = FaceFxRigMapping {
            rig: "test".to_string(),
            rest_bones: bones,
            mappings: track,
        };

        // One contribution record at an unaligned offset: type 99, bone 1
        // (1-based), delta (0,-0.0222,0), w=-1.
        let mut data = vec![0u8; 0x40];
        let o = 5usize;
        data[o..o + 4].copy_from_slice(&99u32.to_le_bytes());
        data[o + 4..o + 8].copy_from_slice(&1u32.to_le_bytes());
        for (i, v) in [0.0f32, -0.0222, 0.0, -1.0].iter().enumerate() {
            data[o + 8 + i * 4..o + 12 + i * 4].copy_from_slice(&v.to_le_bytes());
        }

        let table = derive_type_curve_table_static(&data, &mapping);
        assert_eq!(table, vec![(99, "TestCurve".to_string())]);
    }
}
