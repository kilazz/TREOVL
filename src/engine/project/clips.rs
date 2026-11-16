//! Discovery of the animations that belong to a mesh or a package.

use std::fs;
use std::path::Path;

use crate::engine::assets::animation::{AnimationClip, parse_animation_clip};

use super::normalize_asset_tag;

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

    let pkg_name = display_name
        .split(']')
        .next()
        .map(|s| s.trim_start_matches('['))
        .unwrap_or(display_name);

    let norm_pkg = normalize_asset_tag(pkg_name);
    let norm_stem = normalize_asset_tag(mesh_stem);
    let norm_disp = normalize_asset_tag(display_name);

    if chunks_dir.exists()
        && let Ok(entries) = fs::read_dir(&chunks_dir)
    {
        for e in entries.flatten() {
            let path = e.path();
            if path.is_file()
                && path.extension().is_some_and(|ext| ext == "bin")
                && let Ok(bytes) = fs::read(&path)
                && let Ok(clip) = parse_animation_clip(&bytes)
            {
                let norm_rig = normalize_asset_tag(&clip.target_rig);
                let norm_clip = normalize_asset_tag(&clip.name);

                let is_match = !norm_pkg.is_empty()
                    && (norm_rig.contains(&norm_pkg) || norm_pkg.contains(&norm_rig))
                    || norm_disp.contains(&norm_rig)
                    || norm_rig.contains(&norm_stem)
                    || norm_clip.contains(&norm_stem)
                    || norm_disp.contains("beetle")
                        && (norm_rig.contains("beetle") || norm_clip.contains("beetle"))
                    || norm_disp.contains("minion")
                        && (norm_rig.contains("minion") || norm_clip.contains("minion"))
                    || norm_disp.contains("scarecrow")
                        && (norm_rig.contains("scarecrow") || norm_clip.contains("scarecrow"));

                if is_match {
                    clips.push(clip);
                }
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

    clips.sort_by(|a, b| a.name.cmp(&b.name));
    clips.dedup_by(|a, b| a.name == b.name);
    clips
}
