//! Discovery of the animations that belong to a mesh or a package.

use std::fs;
use std::path::Path;

use crate::engine::assets::animation::{AnimationClip, parse_animation_clip};
use crate::engine::assets::media::facefx_animation::{
    facefx_animation_set_to_clips, parse_facefx_animation_set,
};

use super::normalize_asset_tag;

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
        if !path.is_file() || !path.extension().is_some_and(|ext| ext == "json") {
            continue;
        }
        let Ok(bytes) = fs::read(&path) else {
            continue;
        };
        // Only the dumps of the FaceFX helper are of interest, the other files of the
        // folder describe the asset itself.
        let Ok(set) = parse_facefx_animation_set(&bytes) else {
            continue;
        };
        clips.extend(facefx_animation_set_to_clips(&set));
    }
    clips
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
