//! Writes an `AnimationClip` JSON back into an Overlord animation container.
//!
//! The writer is deliberately conservative: the baseline chunk is the
//! template, unknown elements are copied verbatim and only the keyframe blobs
//! of tracks present in the JSON are re-encoded. That keeps the container
//! layout (and the game's expectations) intact.

use anyhow::{Result, bail};
use treovl_base::format::write_length_prefixed_string;

use crate::engine::assets::{build_chunk_from_elements, parse_chunk_elements};
use crate::engine::format::magic;

use super::clip::{AnimationClip, BoneTrack};

fn micros(seconds: f32) -> u32 {
    if seconds.is_finite() && seconds > 0.0 {
        (seconds * 1_000_000.0).round().clamp(0.0, u32::MAX as f32) as u32
    } else {
        0
    }
}

fn element(bytes: &[u8], id: u32) -> Option<Vec<u8>> {
    parse_chunk_elements(bytes)
        .ok()
        .and_then(|(_, els)| els.into_iter().find(|(eid, _)| *eid == id).map(|(_, d)| d))
}

fn tag20(bytes: &[u8]) -> Vec<u8> {
    element(bytes, 20).unwrap_or_else(|| vec![0u8; 4])
}

fn translation_bytes(track: &BoneTrack) -> Vec<u8> {
    let mut out = Vec::with_capacity(4 + track.translations.len() * 16);
    out.extend_from_slice(&(track.translations.len() as u32).to_le_bytes());
    for key in &track.translations {
        out.extend_from_slice(&micros(key.time_seconds).to_le_bytes());
        for value in [key.position.x, key.position.y, key.position.z] {
            out.extend_from_slice(&value.to_le_bytes());
        }
    }
    out
}

fn rotation_bytes(track: &BoneTrack) -> (Vec<u8>, Vec<u8>) {
    let count = track.rotations.len();
    let mut keys = Vec::with_capacity(count * 6);
    let mut signs = vec![0u8; count.div_ceil(8)];
    for (i, key) in track.rotations.iter().enumerate() {
        let q = &key.rotation_quat;
        let component = |v: f32| -> i16 {
            (v.clamp(-1.0, 1.0) * 32767.0)
                .round()
                .clamp(-32768.0, 32767.0) as i16
        };
        keys.extend_from_slice(&component(q.x).to_le_bytes());
        keys.extend_from_slice(&component(q.y).to_le_bytes());
        keys.extend_from_slice(&component(q.z).to_le_bytes());
        if q.w < 0.0 {
            signs[i >> 3] |= 1 << (i & 7);
        }
    }
    (keys, signs)
}

fn build_translation_entry(track: &BoneTrack, baseline: &[u8]) -> Vec<u8> {
    let tag = tag20(baseline);
    let mut els = vec![
        (20u32, tag),
        (
            21u32,
            (track.translations.len() as u32).to_le_bytes().to_vec(),
        ),
        (22u32, translation_bytes(track)),
    ];
    // Keep unknown fields from the original element 24 container.
    if let Ok((_, old)) = parse_chunk_elements(baseline) {
        for (id, raw) in old {
            if !matches!(id, 20..=22) {
                els.push((id, raw));
            }
        }
    }
    build_chunk_from_elements(false, &els)
}

fn build_rotation_entry(track: &BoneTrack, baseline: &[u8]) -> Vec<u8> {
    let tag = tag20(baseline);
    let inner_source = element(baseline, 21).unwrap_or_default();
    let mut inner = Vec::new();
    let (keys, signs) = rotation_bytes(track);
    inner.push((22u32, (track.rotations.len() as u32).to_le_bytes().to_vec()));
    inner.push((23u32, keys));
    inner.push((24u32, signs));
    if let Ok((_, old)) = parse_chunk_elements(&inner_source) {
        for (id, raw) in old {
            if !matches!(id, 22..=24) {
                inner.push((id, raw));
            }
        }
    }
    let mut els = vec![
        (20u32, tag),
        (21u32, build_chunk_from_elements(false, &inner)),
    ];
    if let Ok((_, old)) = parse_chunk_elements(baseline) {
        for (id, raw) in old {
            if !matches!(id, 20..=21) {
                els.push((id, raw));
            }
        }
    }
    build_chunk_from_elements(false, &els)
}

fn build_bone_entry(track: &BoneTrack, baseline: &[u8]) -> Vec<u8> {
    let payload = if baseline.starts_with(magic::ANIM_TRACK) {
        &baseline[4..]
    } else {
        baseline
    };
    let old = parse_chunk_elements(payload)
        .ok()
        .map(|(_, els)| els)
        .unwrap_or_default();
    let mut els: Vec<(u32, Vec<u8>)> = Vec::new();
    for (id, raw) in &old {
        let new = match *id {
            20 => Some(write_length_prefixed_string(&track.bone_name)),
            24 => Some(build_translation_entry(track, raw)),
            25 => Some(build_rotation_entry(track, raw)),
            _ => None,
        };
        els.push((*id, new.unwrap_or_else(|| raw.clone())));
    }
    if !old.iter().any(|(id, _)| *id == 24) {
        els.push((24, build_translation_entry(track, &[])));
    }
    if !old.iter().any(|(id, _)| *id == 25) {
        els.push((25, build_rotation_entry(track, &[])));
    }
    let mut out = magic::ANIM_TRACK.to_vec();
    out.extend(build_chunk_from_elements(false, &els));
    out
}

/// Re-encodes an edited animation JSON using the baseline chunk as a template.
pub fn import_animation_from_json(json: &str, baseline: &[u8]) -> Result<Vec<u8>> {
    let clip: AnimationClip = serde_json::from_str(json)?;
    let payload = if baseline.starts_with(magic::ANIM_CLIP) {
        &baseline[4..]
    } else {
        baseline
    };
    let (_, root) = parse_chunk_elements(payload)?;

    let mut named: Vec<(u32, Vec<u8>)> = Vec::new();
    for (id, raw) in &root {
        let new = match *id {
            20 => Some(write_length_prefixed_string(&clip.target_rig)),
            21 => Some(write_length_prefixed_string(&clip.name)),
            30 => Some(clip.frame_rate.to_le_bytes().to_vec()),
            31 => Some(
                (micros(clip.duration_seconds) as u64)
                    .to_le_bytes()
                    .to_vec(),
            ),
            _ => None,
        };
        named.push((*id, new.unwrap_or_else(|| raw.clone())));
    }
    if !root.iter().any(|(id, _)| *id == 20) {
        named.push((20, write_length_prefixed_string(&clip.target_rig)));
    }
    if !root.iter().any(|(id, _)| *id == 21) {
        named.push((21, write_length_prefixed_string(&clip.name)));
    }
    if !root.iter().any(|(id, _)| *id == 30) {
        named.push((30, clip.frame_rate.to_le_bytes().to_vec()));
    }
    if !root.iter().any(|(id, _)| *id == 31) {
        named.push((
            31,
            (micros(clip.duration_seconds) as u64)
                .to_le_bytes()
                .to_vec(),
        ));
    }

    // Rebuild element 1 -> sub 10, replacing matching bone tracks.
    let old_root = root;
    let mut root_out: Vec<(u32, Vec<u8>)> = Vec::new();
    for (id, raw) in old_root {
        if id != 1 {
            if let Some((_, data)) = named.iter().find(|(nid, _)| *nid == id) {
                root_out.push((id, data.clone()));
            }
            continue;
        }
        let sub = parse_chunk_elements(&raw)
            .ok()
            .map(|(_, e)| e)
            .unwrap_or_default();
        let mut sub_out: Vec<(u32, Vec<u8>)> = Vec::new();
        for (sid, sdata) in sub {
            if sid != 10 {
                sub_out.push((sid, sdata));
                continue;
            }
            let entries = parse_chunk_elements(&sdata)
                .ok()
                .map(|(_, e)| e)
                .unwrap_or_default();
            let mut entries_out: Vec<(u32, Vec<u8>)> = Vec::new();
            let mut used = vec![false; clip.bone_tracks.len()];
            for (_, bytes) in &entries {
                let payload = if bytes.starts_with(magic::ANIM_TRACK) {
                    &bytes[4..]
                } else {
                    bytes.as_slice()
                };
                let name = element(payload, 20)
                    .and_then(|b| treovl_base::format::read_length_prefixed_string(&b))
                    .unwrap_or_default();
                let found = clip
                    .bone_tracks
                    .iter()
                    .enumerate()
                    .find(|(i, t)| t.bone_name == name && !used[*i])
                    .map(|(i, _)| i);
                let bytes = match found {
                    Some(i) => {
                        used[i] = true;
                        build_bone_entry(&clip.bone_tracks[i], bytes)
                    }
                    None => bytes.clone(),
                };
                entries_out.push((1u32, bytes));
            }
            sub_out.push((10, build_chunk_from_elements(false, &entries_out)));
        }
        root_out.push((1, build_chunk_from_elements(false, &sub_out)));
    }
    for (id, data) in named {
        if !root_out.iter().any(|(rid, _)| *rid == id) {
            root_out.push((id, data));
        }
    }

    if clip.bone_tracks.is_empty() {
        bail!("animation JSON has no bone tracks");
    }
    let mut out = magic::ANIM_CLIP.to_vec();
    out.extend(build_chunk_from_elements(false, &root_out));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translation_keys_are_encoded_with_explicit_times() {
        let track = BoneTrack {
            bone_name: "Jaw".to_string(),
            translations: vec![super::super::clip::KeyframeTranslation {
                time_seconds: 0.5,
                position: treovl_base::math::Vector3 {
                    x: 1.0,
                    y: 2.0,
                    z: 3.0,
                },
            }],
            rotations: Vec::new(),
            offset_to_rest: false,
        };
        let data = translation_bytes(&track);
        assert_eq!(data.len(), 20);
        assert_eq!(u32::from_le_bytes(data[0..4].try_into().unwrap()), 1);
        assert_eq!(u32::from_le_bytes(data[4..8].try_into().unwrap()), 500_000);
    }
}
