//! Discovery of the animations that belong to a mesh or a package.

use std::fs;
use std::path::Path;

use crate::engine::assets::animation::{AnimationClip, parse_animation_clip};
use crate::engine::assets::animation::{BoneTrack, KeyframeRotation, KeyframeTranslation};
use crate::engine::assets::media::facefx_animation::{
    facefx_animation_set_to_clips, parse_facefx_animation_set,
};
use crate::engine::assets::media::facefx_archive::{
    parse_facefx_curve_palette, parse_facefx_name_table, parse_facefx_named_curves,
};
use crate::engine::math::{BoneRotation, Vector3, Vector4};

use super::normalize_asset_tag;

/// Reads only the body animations of a project (animation chunks).
pub fn discover_body_animations(
    display_name: &str,
    mesh_stem: &str,
    project_dir: Option<&Path>,
) -> Vec<AnimationClip> {
    let base_dir = match project_dir {
        Some(d) => d,
        None => return Vec::new(),
    };
    let mut clips = Vec::new();
    let chunks_dir = base_dir.join("chunks");
    if chunks_dir.exists()
        && let Ok(entries) = fs::read_dir(&chunks_dir)
    {
        for e in entries.flatten() {
            let path = e.path();
            if path.is_file()
                && path.extension().is_some_and(|ext| ext == "bin")
                && let Ok(bytes) = fs::read(&path)
                && let Ok(clip) = parse_animation_clip(&bytes)
                && clip_matches(display_name, mesh_stem, &clip)
            {
                clips.push(clip);
            }
        }
    }
    clips.sort_by(|a, b| a.name.cmp(&b.name));
    clips.dedup_by(|a, b| a.name == b.name);
    clips
}

/// Reads only the FaceFX animation sets of a project.
pub fn discover_facefx_animations(
    display_name: &str,
    mesh_stem: &str,
    project_dir: Option<&Path>,
) -> Vec<AnimationClip> {
    let base_dir = match project_dir {
        Some(d) => d,
        None => return Vec::new(),
    };
    let mut clips = Vec::new();
    for clip in discover_facefx_clips(base_dir) {
        if clip_matches(display_name, mesh_stem, &clip) {
            clips.push(clip);
        }
    }
    clips
}

/// Reads the FaceFX animation sets of a project.
///
/// The sets are the files the FaceFX helper writes next to the `.fxe` files: the lip
/// sync of the characters is not part of the animation chunks of the game.
fn discover_facefx_clips(base_dir: &Path) -> Vec<AnimationClip> {
    let facefx_dir = base_dir.join("assets").join("facefx");
    if !facefx_dir.exists() {
        return Vec::new();
    }

    let mut clips = Vec::new();
    for entry in fs::read_dir(&facefx_dir)
        .ok()
        .into_iter()
        .flatten()
        .flatten()
    {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        match path.extension().and_then(|e| e.to_str()) {
            Some("json") => {
                let Ok(bytes) = fs::read(&path) else {
                    continue;
                };
                // Dumps written by the FaceFX helper.
                let Ok(set) = parse_facefx_animation_set(&bytes) else {
                    continue;
                };
                clips.extend(facefx_animation_set_to_clips(&set));
            }
            Some("fxe") => {
                let Ok(bytes) = fs::read(&path) else {
                    continue;
                };
                clips.extend(native_facefx_clips(&bytes, &path));
            }
            _ => {}
        }
    }
    clips
}

/// Builds a viewable animation clip from a `.fxe` animation set without the runtime.
fn native_facefx_clips(data: &[u8], path: &Path) -> Vec<AnimationClip> {
    let (names, off) = match parse_facefx_name_table(data) {
        Some(v) => v,
        None => return Vec::new(),
    };
    let (palette, curves_off) = match parse_facefx_curve_palette(data, off) {
        Some(v) => v,
        None => return Vec::new(),
    };
    let named = parse_facefx_named_curves(data, &names, &palette, curves_off);
    let group_name = names.first().cloned().unwrap_or_else(|| {
        path.file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string()
    });
    let mut duration = 0.0f32;
    let bone_tracks: Vec<BoneTrack> = named
        .into_iter()
        .filter(|n| !n.block.keys.is_empty())
        .map(|n| {
            let mut translations = Vec::new();
            let mut rotations = Vec::new();
            for key in &n.block.keys {
                let time = key.first().copied().unwrap_or(0.0);
                let value = key.get(1).copied().unwrap_or(0.0);
                duration = duration.max(time);
                translations.push(KeyframeTranslation {
                    time_seconds: time,
                    position: Vector3 {
                        x: value,
                        y: 0.0,
                        z: 0.0,
                    },
                });
                rotations.push(KeyframeRotation {
                    time_seconds: time,
                    rotation_euler: BoneRotation::default(),
                    rotation_quat: Vector4 {
                        x: 0.0,
                        y: 0.0,
                        z: 0.0,
                        w: 1.0,
                    },
                });
            }
            BoneTrack {
                bone_name: n.name,
                translations,
                rotations,
            }
        })
        .collect();

    if bone_tracks.is_empty() {
        return Vec::new();
    }
    vec![AnimationClip {
        name: group_name.clone(),
        target_rig: group_name.clone(),
        frame_rate: 30.0,
        duration_seconds: duration,
        bone_tracks,
        offsets_to_rest_pose: false,
    }]
}

/// Whether a clip belongs to the mesh that is shown.
fn clip_matches(display_name: &str, mesh_stem: &str, clip: &AnimationClip) -> bool {
    let pkg_name = display_name
        .split(']')
        .next()
        .map(|s| s.trim_start_matches('['))
        .unwrap_or(display_name);

    let norm_pkg = normalize_asset_tag(pkg_name);
    let norm_stem = normalize_asset_tag(mesh_stem);
    let norm_disp = normalize_asset_tag(display_name);
    let norm_rig = normalize_asset_tag(&clip.target_rig);
    let norm_clip = normalize_asset_tag(&clip.name);

    !norm_pkg.is_empty() && (norm_rig.contains(&norm_pkg) || norm_pkg.contains(&norm_rig))
        || norm_disp.contains(&norm_rig)
        || norm_rig.contains(&norm_stem)
        || norm_clip.contains(&norm_stem)
        || norm_disp.contains("beetle")
            && (norm_rig.contains("beetle") || norm_clip.contains("beetle"))
        || norm_disp.contains("minion")
            && (norm_rig.contains("minion") || norm_clip.contains("minion"))
        || norm_disp.contains("scarecrow")
            && (norm_rig.contains("scarecrow") || norm_clip.contains("scarecrow"))
}

pub fn discover_companion_animations(
    display_name: &str,
    mesh_stem: &str,
    project_dir: Option<&Path>,
) -> Vec<AnimationClip> {
    let base_dir = match project_dir {
        Some(d) => d,
        None => return Vec::new(),
    };

    let mut clips = Vec::new();
    let chunks_dir = base_dir.join("chunks");

    if chunks_dir.exists()
        && let Ok(entries) = fs::read_dir(&chunks_dir)
    {
        for e in entries.flatten() {
            let path = e.path();
            if path.is_file()
                && path.extension().is_some_and(|ext| ext == "bin")
                && let Ok(bytes) = fs::read(&path)
                && let Ok(clip) = parse_animation_clip(&bytes)
                && clip_matches(display_name, mesh_stem, &clip)
            {
                clips.push(clip);
            }
        }

        if clips.is_empty() {
            for e in fs::read_dir(&chunks_dir)
                .ok()
                .into_iter()
                .flatten()
                .flatten()
            {
                let path = e.path();
                if path.is_file()
                    && path.extension().is_some_and(|ext| ext == "bin")
                    && let Ok(bytes) = fs::read(&path)
                    && let Ok(clip) = parse_animation_clip(&bytes)
                {
                    clips.push(clip);
                }
            }
        }
    }

    // The lip sync of the characters comes from FaceFX and lives outside the chunks.
    for clip in discover_facefx_clips(base_dir) {
        if clip_matches(display_name, mesh_stem, &clip) {
            clips.push(clip);
        }
    }

    clips.sort_by(|a, b| a.name.cmp(&b.name));
    clips.dedup_by(|a, b| a.name == b.name);
    clips
}
