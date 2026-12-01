//! FaceFX link-function to bone mappings, loaded from a data file.
//!
//! The bindings were derived once with differential runtime probes
//! (`python/facefx_mapping_probe.py`) and are stored as JSON in
//! `assets/facefx_rig_mappings.json`. Loading them through `include_str!`
//! keeps the crate self-contained and byte-identical to the former Rust
//! literals, while making the table editable without touching code.

use std::sync::LazyLock;

use serde::Deserialize;
use treovl_base::math::{Vector3, Vector4};

#[derive(Debug, Clone)]
pub struct FaceFxBoneTrackMapping {
    pub curve: String,
    pub bones: Vec<FaceFxBoneContribution>,
}

#[derive(Debug, Clone)]
pub struct FaceFxBoneContribution {
    pub bone: String,
    pub translation: Vector3,
    pub rotation: Vector4,
}

#[derive(Debug, Clone)]
pub struct FaceFxRestBone {
    pub name: String,
    pub translation: Vector3,
    pub rotation: Vector4,
}

#[derive(Debug, Clone)]
pub struct FaceFxRigMapping {
    pub rig: String,
    pub rest_bones: Vec<FaceFxRestBone>,
    pub mappings: Vec<FaceFxBoneTrackMapping>,
}

#[derive(Deserialize)]
struct RawBone {
    name: String,
    translation: [f32; 3],
    rotation: [f32; 4],
}

#[derive(Deserialize)]
struct RawContribution {
    bone: String,
    translation: [f32; 3],
    rotation: [f32; 4],
}

#[derive(Deserialize)]
struct RawCurve {
    curve: String,
    bones: Vec<RawContribution>,
}

#[derive(Deserialize)]
struct RawRig {
    rig: String,
    rest_bones: Vec<RawBone>,
    mappings: Vec<RawCurve>,
}

#[derive(Deserialize)]
struct RawMappings {
    rigs: Vec<RawRig>,
}

fn rest_bone(raw: RawBone) -> FaceFxRestBone {
    FaceFxRestBone {
        name: raw.name,
        translation: Vector3 {
            x: raw.translation[0],
            y: raw.translation[1],
            z: raw.translation[2],
        },
        rotation: Vector4 {
            x: raw.rotation[0],
            y: raw.rotation[1],
            z: raw.rotation[2],
            w: raw.rotation[3],
        },
    }
}

fn contribution(raw: RawContribution) -> FaceFxBoneContribution {
    FaceFxBoneContribution {
        bone: raw.bone,
        translation: Vector3 {
            x: raw.translation[0],
            y: raw.translation[1],
            z: raw.translation[2],
        },
        rotation: Vector4 {
            x: raw.rotation[0],
            y: raw.rotation[1],
            z: raw.rotation[2],
            w: raw.rotation[3],
        },
    }
}

/// All authored rig mappings, parsed once from the embedded JSON table.
pub static FACEFX_RIG_MAPPINGS: LazyLock<Vec<FaceFxRigMapping>> = LazyLock::new(|| {
    let embedded = include_str!("../assets/facefx_rig_mappings.json");
    let text = treovl_base::data::load_data("facefx_rig_mappings.json", embedded);
    let parsed = serde_json::from_str(&text).or_else(|_| serde_json::from_str(embedded));
    let raw: RawMappings = parsed.expect("embedded facefx_rig_mappings.json must be valid");
    raw.rigs
        .into_iter()
        .map(|rig| FaceFxRigMapping {
            rig: rig.rig,
            rest_bones: rig.rest_bones.into_iter().map(rest_bone).collect(),
            mappings: rig
                .mappings
                .into_iter()
                .map(|curve| FaceFxBoneTrackMapping {
                    curve: curve.curve,
                    bones: curve.bones.into_iter().map(contribution).collect(),
                })
                .collect(),
        })
        .collect()
});

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_file_keeps_all_three_rigs() {
        assert_eq!(FACEFX_RIG_MAPPINGS.len(), 3);
        assert_eq!(FACEFX_RIG_MAPPINGS[0].rig, "minionmaster");
        assert!(!FACEFX_RIG_MAPPINGS[0].rest_bones.is_empty());
        assert!(!FACEFX_RIG_MAPPINGS[1].mappings.is_empty());
    }
}
