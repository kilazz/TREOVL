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
use crate::engine::assets::media::facefx_graph_eval::{
    AnimClip, BoneModifier, parse_anim_clips, parse_bone_modifiers, parse_compiled_face_graph,
};
use crate::engine::assets::media::facefx_mapping::FACEFX_RIG_MAPPINGS;
use crate::engine::assets::media::facefx_type_map::{
    curve_for_type, derive_type_curve_table_for_rig, load_type_maps,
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
    let mut all_clips = Vec::new();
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
            {
                if clip_matches(display_name, mesh_stem, &clip) {
                    clips.push(clip.clone());
                }
                all_clips.push(clip);
            }
        }
    }
    if clips.is_empty() {
        clips = all_clips;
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

/// Builds a `FaceFxAnimationSet` JSON-ready value from an animation-set FXE and
/// its sibling face graph, entirely without FaceFXDLL. Used by the unpack
/// processor to write static `.facefx.json` dumps next to the `.fxe` files.
pub fn build_static_facefx_animation_set(
    fxe_path: &Path,
    rig_name: &str,
) -> Option<crate::engine::assets::media::facefx_animation::FaceFxAnimationSet> {
    use crate::engine::assets::media::facefx_animation::{
        FACEFX_ANIMATION_SET_VERSION, FaceFxAnimationSet, FaceFxBone, FaceFxClip, FaceFxKey,
        FaceFxTrack,
    };
    let data = fs::read(fxe_path).ok()?;
    let (names, _) = parse_facefx_name_table(&data)?;
    let clips = parse_anim_clips(&data, &names);
    if clips.is_empty() {
        return None;
    }
    // Sibling face graph for bone modifiers (ready t+q deltas).
    let face_graph = find_sibling_face_graph(fxe_path)
        .and_then(|p| fs::read(&p).ok())
        .and_then(|d| parse_compiled_face_graph(&d).map(|g| (g, d)));
    let mod_info: Vec<(String, String, BoneModifier)> = match &face_graph {
        Some((g, d)) => parse_bone_modifiers(d, g.names.len() as u32)
            .into_iter()
            .filter_map(|m| {
                let bone = g.names.get(m.bone_index as usize).cloned()?;
                let node = g.nodes.get(m.node_index as usize)?;
                let curve = g.names.get(node.name_idx as usize).cloned()?;
                Some((bone, curve, m))
            })
            .collect(),
        None => Vec::new(),
    };
    // Rest bones from the face graph (or from modifier bone names).
    let bones: Vec<FaceFxBone> = match &face_graph {
        Some((g, _)) => g
            .names
            .iter()
            .map(|n| FaceFxBone {
                name: n.clone(),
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
            })
            .collect(),
        None => Vec::new(),
    };
    // Build clips with per-bone tracks from modifiers.
    let built: Vec<FaceFxClip> = clips
        .iter()
        .filter_map(|clip| {
            if mod_info.is_empty() {
                return None;
            }
            let mut bones_set: Vec<String> = Vec::new();
            for (b, _, _) in &mod_info {
                if !bones_set.contains(b) {
                    bones_set.push(b.clone());
                }
            }
            let mut times: Vec<f32> = Vec::new();
            for c in &clip.curves {
                for k in &c.keys {
                    if !times.iter().any(|t| (*t - k.time).abs() < 1e-5) {
                        times.push(k.time);
                    }
                }
            }
            times.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            if times.is_empty() {
                return None;
            }
            let tracks = bones_set
                .iter()
                .map(|bone| FaceFxTrack {
                    bone_name: bone.clone(),
                    keys: times
                        .iter()
                        .map(|t| {
                            let mut translation = [0.0f32, 0.0f32, 0.0f32];
                            let mut acc = FfxQuat {
                                w: -1.0,
                                x: 0.0,
                                y: 0.0,
                                z: 0.0,
                            };
                            for (b, curve_name, m) in &mod_info {
                                if b != bone {
                                    continue;
                                }
                                let w = clip
                                    .curves
                                    .iter()
                                    .find(|c| &c.name == curve_name)
                                    .and_then(|c| interpolate_weight(c, *t))
                                    .unwrap_or(0.0);
                                // FaceFX's internal "identity" quaternion is (-1,0,0,0):
                                // modifier quats carry qw≈-1 for translation-only entries.
                                const FACEFX_IDENTITY: FfxQuat = FfxQuat {
                                    w: -1.0,
                                    x: 0.0,
                                    y: 0.0,
                                    z: 0.0,
                                };
                                acc = apply_facefx_modifier(
                                    FACEFX_IDENTITY,
                                    FfxQuat::IDENTITY,
                                    m.rotation,
                                    w,
                                    m.translation,
                                    acc,
                                    &mut translation,
                                );
                            }
                            // DLL output convention: (-x, y, z, -w, -tx, ty, tz)
                            FaceFxKey {
                                time_seconds: *t,
                                translation: Vector3 {
                                    x: -translation[0],
                                    y: translation[1],
                                    z: translation[2],
                                },
                                rotation: Vector4 {
                                    x: -acc.x,
                                    y: acc.y,
                                    z: acc.z,
                                    w: -acc.w,
                                },
                            }
                        })
                        .collect(),
                })
                .collect();
            Some(FaceFxClip {
                name: clip.name.clone(),
                duration_seconds: times.last().copied().unwrap_or(0.0),
                frame_rate: 30.0,
                tracks,
            })
        })
        .collect();
    if built.is_empty() {
        return None;
    }
    Some(FaceFxAnimationSet {
        version: FACEFX_ANIMATION_SET_VERSION,
        actor_file: fxe_path.to_string_lossy().into_owned(),
        rig_name: rig_name.to_string(),
        bones,
        clips: built,
    })
}

/// Resolves a FaceFX contribution `type` to its curve name for a rig in a project.
///
/// It prefers a `<rig>.types.json` file written by the differential probe next to
/// the FaceFX dumps (new rigs) and falls back to the embedded tables for the
/// shipped rigs. This is the static-parser bridge for the 24-byte contribution
/// records, which store only the numeric source-node id.
pub fn facefx_curve_name_for_type(project_dir: &Path, rig: &str, type_id: u32) -> Option<String> {
    let face_dir = project_dir.join("assets").join("facefx");
    let maps = load_type_maps(&face_dir);
    if let Some(curve) = curve_for_type(rig, type_id, &maps) {
        return Some(curve);
    }
    // No .types.json / embedded binding: derive it statically from the face
    // graph FXE plus the rig's embedded bone mapping. No FaceFXDLL needed.
    if let Ok(entries) = fs::read_dir(&face_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("fxe") {
                continue;
            }
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or_default();
            if !name.contains("_face") {
                continue;
            }
            let Ok(bytes) = fs::read(&path) else { continue };
            let table = derive_type_curve_table_for_rig(&bytes, rig);
            if let Some((_, curve)) = table.into_iter().find(|(t, _)| *t == type_id) {
                return Some(curve);
            }
        }
    }
    None
}

/// Reads the FaceFX animation sets of a project.
///
/// The sets are the files the FaceFX helper writes next to the `.fxe` files: the lip
/// sync of the characters is not part of the animation chunks of the game.
fn discover_facefx_clips(base_dir: &Path) -> Vec<AnimationClip> {
    let mut facefx_dir = base_dir.join("assets").join("facefx");
    if !facefx_dir.exists()
        || fs::read_dir(&facefx_dir)
            .ok()
            .and_then(|mut i| i.next())
            .is_none()
    {
        // O2 keeps FaceFX data in Resources/FaceFX (loose .fxe/.fxa animation
        // sets) rather than the extracted-project assets/facefx layout.
        let alt = base_dir.join("Resources").join("FaceFX");
        if alt.exists() {
            facefx_dir = alt;
        } else if !facefx_dir.exists() {
            return Vec::new();
        }
    }

    // Collect names of animation-set FXE that already have a `.facefx.json`
    // dump (written at unpack or by the DLL helper). Those clips are read from
    // the dump, so parsing the .fxe too would duplicate every animation.
    let mut dumped_stems: Vec<String> = Vec::new();
    let mut json_paths: Vec<std::path::PathBuf> = Vec::new();
    let mut fxe_paths: Vec<std::path::PathBuf> = Vec::new();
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
                let name = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or_default();
                if name.ends_with(".facefx.json") || name.ends_with(".full") {
                    // Derive the animation-set stem from the dump filename:
                    // `<stem>.facefx.json` or `<stem>__NNN_<clip>.facefx.json`.
                    let base = name.strip_suffix(".facefx.json").unwrap_or(name);
                    let stem = base.split("__").next().unwrap_or(base);
                    if !dumped_stems.iter().any(|s| s == stem) {
                        dumped_stems.push(stem.to_string());
                    }
                    json_paths.push(path);
                }
            }
            Some("fxe") => fxe_paths.push(path),
            _ => {}
        }
    }

    let mut clips = Vec::new();
    for path in json_paths {
        let Ok(bytes) = fs::read(&path) else { continue };
        let Ok(set) = parse_facefx_animation_set(&bytes) else {
            continue;
        };
        clips.extend(facefx_animation_set_to_clips(&set));
    }
    // Only parse .fxe natively when no dump exists for that animation set.
    for path in fxe_paths {
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        if name.contains("_face") {
            continue; // face-graph, not an animation set
        }
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default();
        if dumped_stems.iter().any(|s| s == stem) {
            continue; // dump already provided these clips
        }
        let Ok(bytes) = fs::read(&path) else { continue };
        clips.extend(native_facefx_clips(&bytes, &path));
    }
    clips
}

/// Builds viewable animation clips from a `.fxe` animation set without the runtime.
///
/// Pipeline: the animation-set FXE holds the per-clip curve weights; the face
/// graph FXE (a sibling `*_face.fxe` in the same directory) holds the bone
/// modifiers with ready translation/rotation deltas. Both are read statically,
/// so no FaceFXDLL is needed. Falls back to the embedded `FACEFX_RIG_MAPPINGS`
/// when no face graph is available.
fn native_facefx_clips(data: &[u8], path: &Path) -> Vec<AnimationClip> {
    let (names, _) = match parse_facefx_name_table(data) {
        Some(v) => v,
        None => return Vec::new(),
    };
    let clips = parse_anim_clips(data, &names);
    if clips.is_empty() {
        return Vec::new();
    }
    let group_name = names.first().cloned().unwrap_or_else(|| {
        path.file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string()
    });

    // Try to find a sibling face-graph FXE and build static bone modifiers.
    let face_graph = find_sibling_face_graph(path)
        .and_then(|p| fs::read(&p).ok())
        .and_then(|d| parse_compiled_face_graph(&d).map(|g| (g, d)));
    let modifiers: Vec<BoneModifier> = match &face_graph {
        Some((g, d)) => parse_bone_modifiers(d, g.names.len() as u32),
        None => Vec::new(),
    };
    // Name of each modifier's bone and the curve whose weight drives it.
    let mod_info: Vec<(String, String, BoneModifier)> = match &face_graph {
        Some((g, _)) => modifiers
            .into_iter()
            .filter_map(|m| {
                let bone = g.names.get(m.bone_index as usize).cloned()?;
                let node = g.nodes.get(m.node_index as usize)?;
                let curve = g.names.get(node.name_idx as usize).cloned()?;
                Some((bone, curve, m))
            })
            .collect(),
        None => Vec::new(),
    };

    let mut out = Vec::new();
    for clip in clips {
        if let Some(anim) = build_clip_from_weights(&clip, &group_name, &mod_info, &names) {
            out.push(anim);
        }
    }
    // Fallback: if no static modifiers, use embedded mapping for clip 0 only.
    if out.is_empty()
        && let Some(anim) = native_facefx_clips_embedded(data, path, &names)
    {
        out.push(anim);
    }
    out
}

/// Finds a sibling `*_face.fxe` next to an animation-set FXE.
fn find_sibling_face_graph(path: &Path) -> Option<std::path::PathBuf> {
    let dir = path.parent()?;
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or_default();
    let entries = fs::read_dir(dir).ok()?;
    let mut fallback = None;
    for e in entries.flatten() {
        let p = e.path();
        let n = p.file_name().and_then(|x| x.to_str()).unwrap_or_default();
        // O1: chunk_*_face.fxe. O2: <character>.fxa (the face graph/actor file).
        if n.contains("_face") && n.ends_with(".fxe") {
            return Some(p);
        }
        if n.ends_with(".fxa") {
            // Prefer an exact stem match; the folder holds one .fxa per rig.
            if p.file_stem().and_then(|s| s.to_str()) == Some(stem) {
                return Some(p);
            }
            if fallback.is_none() {
                fallback = Some(p);
            }
        }
    }
    fallback
}

/// Builds one AnimationClip from a parsed clip's curve weights + static modifiers.
fn build_clip_from_weights(
    clip: &AnimClip,
    rig: &str,
    mod_info: &[(String, String, BoneModifier)],
    names: &[String],
) -> Option<AnimationClip> {
    if mod_info.is_empty() {
        return None;
    }
    // Collect unique bone names and all key times from the clip.
    let mut bone_names: Vec<String> = Vec::new();
    for (bone, _, _) in mod_info {
        if !bone_names.contains(bone) {
            bone_names.push(bone.clone());
        }
    }
    let mut key_times: Vec<f32> = Vec::new();
    for curve in &clip.curves {
        for k in &curve.keys {
            if !key_times.iter().any(|t| (*t - k.time).abs() < 1e-5) {
                key_times.push(k.time);
            }
        }
    }
    key_times.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    if key_times.is_empty() {
        return None;
    }
    let duration = key_times.last().copied().unwrap_or(0.0);
    let _ = names;

    let bone_tracks: Vec<BoneTrack> = bone_names
        .iter()
        .map(|bone| {
            let mut translations = Vec::new();
            let mut rotations = Vec::new();
            for time in &key_times {
                let mut tx = 0.0f32;
                let mut ty = 0.0f32;
                let mut tz = 0.0f32;
                let mut qx = 0.0f32;
                let mut qy = 0.0f32;
                let mut qz = 0.0f32;
                let mut qw = 0.0f32;
                for (b, curve_name, m) in mod_info {
                    if b != bone {
                        continue;
                    }
                    // Find the clip curve matching this modifier's curve name and
                    // interpolate its weight at `time`.
                    let weight = clip
                        .curves
                        .iter()
                        .find(|c| &c.name == curve_name)
                        .and_then(|c| interpolate_weight(c, *time))
                        .unwrap_or(0.0);
                    tx += m.translation[0] * weight;
                    ty += m.translation[1] * weight;
                    tz += m.translation[2] * weight;
                    qx += m.rotation[0] * weight;
                    qy += m.rotation[1] * weight;
                    qz += m.rotation[2] * weight;
                    qw += m.rotation[3] * weight;
                }
                translations.push(KeyframeTranslation {
                    time_seconds: *time,
                    position: Vector3 {
                        x: tx,
                        y: ty,
                        z: tz,
                    },
                });
                rotations.push(KeyframeRotation {
                    time_seconds: *time,
                    rotation_euler: BoneRotation::default(),
                    rotation_quat: Vector4 {
                        x: qx,
                        y: qy,
                        z: qz,
                        w: qw,
                    },
                });
            }
            BoneTrack {
                bone_name: bone.clone(),
                translations,
                rotations,
                offset_to_rest: true,
            }
        })
        .filter(|t| !t.translations.is_empty())
        .collect();

    if bone_tracks.is_empty() {
        return None;
    }
    Some(AnimationClip {
        name: clip.name.clone(),
        target_rig: rig.to_string(),
        frame_rate: 30.0,
        duration_seconds: duration,
        bone_tracks,
        offsets_to_rest_pose: true,
    })
}

/// FaceFX quaternion (w, x, y, z) — the in-memory component order used by
/// `FFXActorInstanceRetrieveBoneTransform`.
#[derive(Debug, Clone, Copy)]
struct FfxQuat {
    w: f32,
    x: f32,
    y: f32,
    z: f32,
}

impl FfxQuat {
    const IDENTITY: Self = Self {
        w: 1.0,
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };

    /// FaceFX left-handed Hamilton product (cross term negated).
    fn mul(self, b: Self) -> Self {
        Self {
            w: self.w * b.w - self.x * b.x - self.y * b.y - self.z * b.z,
            x: self.w * b.x + b.w * self.x + self.z * b.y - self.y * b.z,
            y: self.w * b.y + b.w * self.y + self.x * b.z - self.z * b.x,
            z: self.w * b.z + b.w * self.z + self.y * b.x - self.x * b.y,
        }
    }

    fn dot(self, b: Self) -> f32 {
        self.w * b.w + self.x * b.x + self.y * b.y + self.z * b.z
    }

    fn neg(self) -> Self {
        Self {
            w: -self.w,
            x: -self.x,
            y: -self.y,
            z: -self.z,
        }
    }

    fn norm(self) -> Self {
        let n2 = self.dot(self);
        if (n2 - 1.0).abs() <= 1.1920929e-7 {
            return self;
        }
        let n = n2.sqrt();
        if n >= 1.1920929e-7 {
            Self {
                w: self.w / n,
                x: self.x / n,
                y: self.y / n,
                z: self.z / n,
            }
        } else {
            Self::IDENTITY
        }
    }
}

/// Applies the DLL's exact modifier math: sign selection, lerp/slerp of the
/// base quaternion toward the modifier, multiply through C and the accumulator,
/// and accumulate weighted translation. Returns (rotation, translation).
fn apply_facefx_modifier(
    base: FfxQuat,
    c: FfxQuat,
    modifier_rot: [f32; 4], // (x, y, z, w)
    weight: f32,
    modifier_trans: [f32; 3],
    acc: FfxQuat,
    translation: &mut [f32; 3],
) -> FfxQuat {
    let eps = 1.1920929e-7f32;
    if !(weight >= eps || weight <= -eps) {
        return acc;
    }
    let mq = FfxQuat {
        x: modifier_rot[0],
        y: modifier_rot[1],
        z: modifier_rot[2],
        w: modifier_rot[3],
    };
    // Sign selection: negate the BASE COPY when |B+q| < |B-q|.
    let mut b = base;
    let add2 = FfxQuat {
        w: b.w + mq.w,
        x: b.x + mq.x,
        y: b.y + mq.y,
        z: b.z + mq.z,
    }
    .dot(FfxQuat {
        w: b.w + mq.w,
        x: b.x + mq.x,
        y: b.y + mq.y,
        z: b.z + mq.z,
    });
    let sub2 = FfxQuat {
        w: b.w - mq.w,
        x: b.x - mq.x,
        y: b.y - mq.y,
        z: b.z - mq.z,
    }
    .dot(FfxQuat {
        w: b.w - mq.w,
        x: b.x - mq.x,
        y: b.y - mq.y,
        z: b.z - mq.z,
    });
    if add2 < sub2 {
        b = b.neg();
    }
    let dot = b.dot(mq);
    let r = if dot > 0.55 {
        // Plain componentwise lerp.
        FfxQuat {
            w: (1.0 - weight) * b.w + weight * mq.w,
            x: (1.0 - weight) * b.x + weight * mq.x,
            y: (1.0 - weight) * b.y + weight * mq.y,
            z: (1.0 - weight) * b.z + weight * mq.z,
        }
    } else {
        // Slerp.
        let theta = dot.clamp(-1.0, 1.0).acos();
        let sin_theta = theta.sin();
        if sin_theta.abs() <= eps {
            b
        } else {
            let inv = 1.0 / sin_theta;
            let k0 = ((1.0 - weight) * theta).sin() * inv;
            let k1 = (weight * theta).sin() * inv;
            FfxQuat {
                w: k0 * b.w + k1 * mq.w,
                x: k0 * b.x + k1 * mq.x,
                y: k0 * b.y + k1 * mq.y,
                z: k0 * b.z + k1 * mq.z,
            }
        }
    };
    // Accumulate: acc = (r ⊗ c) ⊗ acc
    let next_acc = r.mul(c).mul(acc).norm();
    translation[0] += weight * modifier_trans[0];
    translation[1] += weight * modifier_trans[1];
    translation[2] += weight * modifier_trans[2];
    next_acc
}

/// Linear interpolation of a clip curve's value at `time`.
fn interpolate_weight(
    curve: &crate::engine::assets::media::facefx_graph_eval::ClipCurve,
    time: f32,
) -> Option<f32> {
    let keys = &curve.keys;
    if keys.is_empty() {
        return None;
    }
    if time <= keys[0].time {
        return Some(keys[0].value);
    }
    if time >= keys.last()?.time {
        return Some(keys.last()?.value);
    }
    for i in 0..keys.len() - 1 {
        if time >= keys[i].time && time <= keys[i + 1].time {
            let t0 = keys[i].time;
            let t1 = keys[i + 1].time;
            let f = if (t1 - t0).abs() < 1e-6 {
                0.0
            } else {
                (time - t0) / (t1 - t0)
            };
            return Some(keys[i].value + (keys[i + 1].value - keys[i].value) * f);
        }
    }
    None
}

/// Legacy fallback: the embedded bone mapping (clip 0 only, known rigs).
fn native_facefx_clips_embedded(
    data: &[u8],
    path: &Path,
    names: &[String],
) -> Option<AnimationClip> {
    let (palette, curves_off) = parse_facefx_curve_palette(data, name_table_offset(data, names))?;
    let named = parse_facefx_named_curves(data, names, &palette, curves_off);
    let group_name = names.first().cloned().unwrap_or_else(|| {
        path.file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string()
    });
    let rig_lower = group_name.to_lowercase();
    let rig_mapping = FACEFX_RIG_MAPPINGS
        .iter()
        .find(|m| rig_lower.contains(m.rig))?;
    let mut duration = 0.0f32;
    for n in &named {
        for key in &n.block.keys {
            if let Some(time) = key.first() {
                duration = duration.max(*time);
            }
        }
    }
    let key_times: Vec<f32> = named
        .first()
        .map(|n| n.block.keys.iter().map(|k| k[0]).collect())
        .unwrap_or_default();
    let bone_tracks: Vec<BoneTrack> = rig_mapping
        .rest_bones
        .iter()
        .map(|rest| {
            let mut translations = Vec::new();
            let mut rotations = Vec::new();
            for time in &key_times {
                let mut pos = rest.translation;
                let mut rot = rest.rotation;
                for n in &named {
                    let Some(mapping) = rig_mapping.mappings.iter().find(|m| m.curve == n.name)
                    else {
                        continue;
                    };
                    for contribution in mapping.bones {
                        if contribution.bone != rest.name {
                            continue;
                        }
                        let Some(key) = n.block.keys.iter().find(|k| k[0] == *time) else {
                            continue;
                        };
                        let w = key.get(1).copied().unwrap_or(0.0);
                        pos.x += contribution.translation.x * w;
                        pos.y += contribution.translation.y * w;
                        pos.z += contribution.translation.z * w;
                        rot.x += contribution.rotation.x * w;
                        rot.y += contribution.rotation.y * w;
                        rot.z += contribution.rotation.z * w;
                        rot.w += contribution.rotation.w * w;
                    }
                }
                translations.push(KeyframeTranslation {
                    time_seconds: *time,
                    position: pos,
                });
                rotations.push(KeyframeRotation {
                    time_seconds: *time,
                    rotation_euler: BoneRotation::default(),
                    rotation_quat: rot,
                });
            }
            BoneTrack {
                bone_name: rest.name.to_string(),
                translations,
                rotations,
                offset_to_rest: false,
            }
        })
        .filter(|t| !t.translations.is_empty())
        .collect();
    if bone_tracks.is_empty() {
        return None;
    }
    Some(AnimationClip {
        name: group_name.clone(),
        target_rig: group_name,
        frame_rate: 30.0,
        duration_seconds: duration,
        bone_tracks,
        offsets_to_rest_pose: false,
    })
}

/// Returns the offset right after the name table (needed by the palette reader).
fn name_table_offset(data: &[u8], names: &[String]) -> usize {
    if names.is_empty() {
        return 0;
    }
    // Find the first name's length prefix.
    let first = &names[0];
    let pat = first.as_bytes();
    for i in 0..data.len().saturating_sub(pat.len() + 4) {
        if u32::from_le_bytes(data[i..i + 4].try_into().unwrap()) as usize == pat.len()
            && &data[i + 4..i + 4 + pat.len()] == pat
        {
            return i + 4 + pat.len();
        }
    }
    0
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

#[cfg(test)]
mod quat_tests {
    use super::*;

    #[test]
    fn facefx_quat_left_handed_mul() {
        let a = FfxQuat {
            w: 0.5,
            x: 0.5,
            y: 0.5,
            z: 0.5,
        };
        let i = FfxQuat::IDENTITY;
        let r = a.mul(i);
        assert!((r.w - a.w).abs() < 1e-6 && (r.x - a.x).abs() < 1e-6);
    }

    #[test]
    fn slerp_translation_modifier_scales_weight() {
        let base = FfxQuat {
            w: -1.0,
            x: 0.0,
            y: 0.0,
            z: 0.0,
        };
        let mut t = [0.0f32; 3];
        let _acc = apply_facefx_modifier(
            base,
            FfxQuat::IDENTITY,
            [0.0, 0.0, 0.0, -1.0],
            0.5,
            [0.0, -0.0222, 0.0],
            base,
            &mut t,
        );
        assert!((t[1] + 0.0111).abs() < 1e-6); // weight * translation
    }
}
