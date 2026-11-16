//! Tests for the FaceFX animation sets.

use std::fs;
use std::path::PathBuf;

use TREOVL::engine::assets::media::facefx_animation::{
    FACEFX_ANIMATION_SET_VERSION, FaceFxAnimationSet, FaceFxBone, FaceFxClip, FaceFxKey,
    FaceFxTrack, facefx_animation_set_to_clips, parse_facefx_animation_set,
};
use TREOVL::engine::math::{Vector3, Vector4};
use TREOVL::engine::project::discover_companion_animations;

/// A temporary directory that is removed when the guard is dropped.
struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("treovl_facefx_{name}"));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("temp dir");
        TempDir(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// An animation set with one clip that moves the jaw.
fn sample_set() -> FaceFxAnimationSet {
    FaceFxAnimationSet {
        version: FACEFX_ANIMATION_SET_VERSION,
        actor_file: "chunk_0063_id0x0_face.fxe".into(),
        rig_name: "minionmaster".into(),
        bones: vec![FaceFxBone {
            name: "Jaw".into(),
            translation: Vector3 {
                x: 0.0,
                y: 1.0,
                z: 0.0,
            },
            rotation: Vector4 {
                x: 0.0,
                y: 0.0,
                z: 0.0,
                w: 1.0,
            },
        }],
        clips: vec![FaceFxClip {
            name: "idle_minionmaster".into(),
            duration_seconds: 1.0,
            frame_rate: 30.0,
            tracks: vec![FaceFxTrack {
                bone_name: "Jaw".into(),
                keys: vec![FaceFxKey {
                    time_seconds: 0.0,
                    rotation: Vector4 {
                        x: 0.0,
                        y: 0.0,
                        z: 0.0,
                        w: 1.0,
                    },
                    translation: Vector3 {
                        x: 0.0,
                        y: 1.0,
                        z: 0.0,
                    },
                }],
            }],
        }],
    }
}

#[test]
fn a_dump_survives_the_round_trip() {
    let set = sample_set();
    let json = serde_json::to_string(&set).expect("json");
    let read = parse_facefx_animation_set(json.as_bytes()).expect("set");

    assert_eq!(read.rig_name, "minionmaster");
    assert_eq!(read.clips.len(), 1);
    assert_eq!(read.bones[0].name, "Jaw");
}

#[test]
fn the_translations_become_offsets_to_the_rest_pose() {
    let mut set = sample_set();
    // The jaw moves down by a tenth of a unit during the clip.
    set.clips[0].tracks[0].keys[0].translation.y = 0.9;

    let clips = facefx_animation_set_to_clips(&set);
    let track = &clips[0].bone_tracks[0];

    assert!(clips[0].translations_are_deltas);
    assert!((track.translations[0].position.y - (-0.1)).abs() < 1.0e-6);
}

#[test]
fn the_clips_of_a_project_are_discovered() {
    let dir = TempDir::new("clips");
    let facefx = dir.0.join("assets").join("facefx");
    fs::create_dir_all(&facefx).expect("facefx dir");
    let json = serde_json::to_string(&sample_set()).expect("json");
    fs::write(facefx.join("minionmaster.facefx.json"), json).expect("write");

    let clips = discover_companion_animations("Minion Master", "polySurface21", Some(&dir.0));

    assert_eq!(clips.len(), 1, "the FaceFX clip was not found");
    assert_eq!(clips[0].name, "idle_minionmaster");
    assert_eq!(clips[0].target_rig, "minionmaster");
    assert_eq!(clips[0].bone_tracks[0].bone_name, "Jaw");
}
