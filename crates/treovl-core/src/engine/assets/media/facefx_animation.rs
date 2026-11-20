//! The FaceFX animation sets.
//!
//! The facial animation of the characters is driven by FaceFX: an animation set is a
//! `.fxe` file that holds the curves of the face rig. The FaceFX runtime that ships
//! with the game is a 32 bit library, so the curves cannot be evaluated inside the
//! editor. They are extracted once with the helper (`examples/facefx_dump.rs`) and are
//! stored as JSON next to the `.fxe` file, which is what this module reads.

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

use crate::engine::assets::animation::{
    AnimationClip, BoneTrack, KeyframeRotation, KeyframeTranslation,
};
use crate::engine::math::{BoneRotation, Vector3, Vector4};

/// Version of the dump format the helper writes.
pub const FACEFX_ANIMATION_SET_VERSION: u32 = 1;

/// An animation set of FaceFX, as the helper dumped it.
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct FaceFxAnimationSet {
    pub version: u32,
    /// The `.fxe` file the rig was read from.
    pub actor_file: String,
    /// The name of the rig the curves belong to.
    pub rig_name: String,
    /// The bones of the face rig with their rest transform.
    pub bones: Vec<FaceFxBone>,
    /// The clips of the animation set.
    pub clips: Vec<FaceFxClip>,
}

/// One bone of the FaceFX rig.
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct FaceFxBone {
    pub name: String,
    /// The local translation of the bone.
    pub translation: Vector3,
    /// The local rotation of the bone, as a quaternion (x, y, z, w).
    pub rotation: Vector4,
}

/// One clip of the animation set.
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct FaceFxClip {
    pub name: String,
    pub duration_seconds: f32,
    /// The rate the curves were sampled with.
    pub frame_rate: f32,
    pub tracks: Vec<FaceFxTrack>,
}

/// The curve of one bone.
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct FaceFxTrack {
    pub bone_name: String,
    pub keys: Vec<FaceFxKey>,
}

/// One key of a curve.
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct FaceFxKey {
    pub time_seconds: f32,
    /// The local rotation of the bone, as a quaternion (x, y, z, w).
    pub rotation: Vector4,
    /// The local translation of the bone.
    pub translation: Vector3,
}

/// Turns one large FaceFX dump into one small, independent JSON per clip.
///
/// A full dump of a character can be ~100 MB and forces the GUI to reparse all clips
/// even when only one is selected. Each written file keeps the complete rig header
/// (`version`, `actor_file`, `rig_name`, `bones`) so it stays a valid animation set on
/// its own, with a single clip. The original file should be renamed to an extension
/// other than `.json` afterwards so the clip discoverer does not load both copies.
pub fn split_animation_set(
    set: &FaceFxAnimationSet,
    dir: &std::path::Path,
    stem: &str,
) -> Result<Vec<std::path::PathBuf>> {
    std::fs::create_dir_all(dir)?;
    let mut paths = Vec::with_capacity(set.clips.len());
    for (index, clip) in set.clips.iter().enumerate() {
        let mut single = set.clone();
        single.clips = vec![clip.clone()];

        let mut safe = String::new();
        for c in clip.name.chars() {
            let keep = c.is_ascii_alphanumeric() || c == '_' || c == '-';
            if safe.len() < 64 {
                safe.push(if keep { c } else { '_' });
            }
        }
        let safe = safe.trim_matches('_');
        let file = format!("{}__{:03}_{}.facefx.json", stem, index, safe);
        let path = dir.join(file);
        std::fs::write(&path, serde_json::to_vec(&single)?)?;
        paths.push(path);
    }
    Ok(paths)
}

/// Reads an animation set the FaceFX helper dumped.
pub fn parse_facefx_animation_set(data: &[u8]) -> Result<FaceFxAnimationSet> {
    let set: FaceFxAnimationSet =
        serde_json::from_slice(data).context("Failed to read the FaceFX animation set")?;

    if set.version != FACEFX_ANIMATION_SET_VERSION {
        bail!("Unsupported FaceFX animation set version {}", set.version);
    }

    Ok(set)
}

/// Turns the clips of an animation set into the clips the viewport plays.
///
/// The tracks of a FaceFX clip carry the **local** transform of a bone, which is what
/// the skinning expects, so the curves can be handed over unchanged. The translations
/// are relative to the rest pose of the FaceFX rig, which is not the rest pose of the
/// mesh, so they are turned into offsets that are added to the mesh instead.
pub fn facefx_animation_set_to_clips(set: &FaceFxAnimationSet) -> Vec<AnimationClip> {
    let rest: std::collections::HashMap<&str, Vector3> = set
        .bones
        .iter()
        .map(|bone| (bone.name.as_str(), bone.translation))
        .collect();

    set.clips
        .iter()
        .map(|clip| AnimationClip {
            name: clip.name.clone(),
            target_rig: set.rig_name.clone(),
            frame_rate: clip.frame_rate,
            duration_seconds: clip.duration_seconds,
            bone_tracks: clip
                .tracks
                .iter()
                .map(|track| {
                    let rest_translation = rest.get(track.bone_name.as_str()).copied();
                    BoneTrack {
                        bone_name: track.bone_name.clone(),
                        translations: track
                            .keys
                            .iter()
                            .map(|key| KeyframeTranslation {
                                time_seconds: key.time_seconds,
                                position: offset_of(key.translation, rest_translation),
                            })
                            .collect(),
                        rotations: track
                            .keys
                            .iter()
                            .map(|key| KeyframeRotation {
                                time_seconds: key.time_seconds,
                                rotation_euler: BoneRotation::default(),
                                rotation_quat: key.rotation,
                            })
                            .collect(),
                        offset_to_rest: true,
                    }
                })
                .collect(),
            offsets_to_rest_pose: true,
        })
        .collect()
}

/// The offset of a translation to the rest pose of the rig.
fn offset_of(translation: Vector3, rest: Option<Vector3>) -> Vector3 {
    match rest {
        Some(rest) => Vector3 {
            x: translation.x - rest.x,
            y: translation.y - rest.y,
            z: translation.z - rest.z,
        },
        None => translation,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set_json() -> String {
        r#"{
            "version": 1,
            "actor_file": "chunk_0063_id0x0_face.fxe",
            "rig_name": "minionmaster",
            "bones": [
                {
                    "name": "Jaw",
                    "translation": {"x": 0.0, "y": 1.0, "z": 0.0},
                    "rotation": {"x": 0.0, "y": 0.0, "z": 0.0, "w": 1.0}
                }
            ],
            "clips": [
                {
                    "name": "idle",
                    "duration_seconds": 0.5,
                    "frame_rate": 30.0,
                    "tracks": [
                        {
                            "bone_name": "Jaw",
                            "keys": [
                                {
                                    "time_seconds": 0.0,
                                    "rotation": {"x": 0.0, "y": 0.0, "z": 0.0, "w": 1.0},
                                    "translation": {"x": 0.0, "y": 1.0, "z": 0.0}
                                }
                            ]
                        }
                    ]
                }
            ]
        }"#
        .to_string()
    }

    #[test]
    fn a_dumped_set_is_read() {
        let set = parse_facefx_animation_set(set_json().as_bytes()).expect("set");
        assert_eq!(set.rig_name, "minionmaster");
        assert_eq!(set.bones.len(), 1);
        assert_eq!(set.clips.len(), 1);
    }

    #[test]
    fn the_clips_carry_the_local_transforms() {
        let set = parse_facefx_animation_set(set_json().as_bytes()).expect("set");
        let clips = facefx_animation_set_to_clips(&set);

        assert_eq!(clips.len(), 1);
        let clip = &clips[0];
        assert_eq!(clip.name, "idle");
        assert_eq!(clip.target_rig, "minionmaster");
        assert_eq!(clip.duration_seconds, 0.5);
        assert_eq!(clip.bone_tracks.len(), 1);
        assert_eq!(clip.bone_tracks[0].bone_name, "Jaw");
        assert_eq!(clip.bone_tracks[0].rotations.len(), 1);
        assert_eq!(clip.bone_tracks[0].rotations[0].rotation_quat.w, 1.0);
    }

    #[test]
    fn an_unknown_version_is_rejected() {
        let json = set_json().replace("\"version\": 1", "\"version\": 99");
        assert!(parse_facefx_animation_set(json.as_bytes()).is_err());
    }
}
