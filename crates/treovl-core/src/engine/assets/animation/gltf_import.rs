//! Reads a glTF 2.0 GLB animation back into an Overlord animation container.
//!
//! This is the Blender roundtrip counterpart of `gltf_export.rs`: the GLB is
//! parsed with a small self-contained reader, keyframes are converted back to
//! engine space, and the existing JSON importer writes the ANIM_CLIP chunk.

use anyhow::{Result, bail};
use glam::Quat;
use serde_json::Value;
use std::collections::HashMap;

use treovl_base::animation::{AnimationClip, BoneTrack, KeyframeRotation, KeyframeTranslation};
use treovl_base::math::{BoneRotation, Vector3, Vector4};

use super::gltf_export::gltf_basis_quat;
use super::import::import_animation_from_json;
use super::parse_animation_clip;

const GLB_MAGIC: u32 = 0x46546C67; // "glTF"
const CHUNK_JSON: u32 = 0x4E4F534A;
const CHUNK_BIN: u32 = 0x004E4942;

fn parse_glb(data: &[u8]) -> Result<(Value, &[u8])> {
    if data.len() < 12 {
        bail!("GLB is too short");
    }
    let magic = u32::from_le_bytes(data[0..4].try_into()?);
    if magic != GLB_MAGIC {
        bail!("not a GLB file");
    }
    let mut pos = 12usize;
    let mut json = None;
    let mut bin: &[u8] = &[];
    while pos + 8 <= data.len() {
        let len = u32::from_le_bytes(data[pos..pos + 4].try_into()?) as usize;
        let kind = u32::from_le_bytes(data[pos + 4..pos + 8].try_into()?);
        let start = pos + 8;
        let end = start.saturating_add(len).min(data.len());
        match kind {
            CHUNK_JSON => {
                let text = &data[start..end];
                let text = std::str::from_utf8(text)?.trim_end_matches([' ', '\0']);
                json = Some(serde_json::from_str(text)?);
            }
            CHUNK_BIN => bin = &data[start..end],
            _ => {}
        }
        pos = end;
    }
    let json = json.ok_or_else(|| anyhow::anyhow!("GLB has no JSON chunk"))?;
    Ok((json, bin))
}

fn components(kind: &str) -> usize {
    match kind {
        "SCALAR" => 1,
        "VEC2" => 2,
        "VEC3" => 3,
        "VEC4" => 4,
        _ => 0,
    }
}

fn component_size(component_type: u32) -> Result<usize> {
    match component_type {
        5120 | 5121 => Ok(1),
        5122 | 5123 => Ok(2),
        5125 | 5126 => Ok(4),
        _ => bail!("unsupported glTF component type {component_type}"),
    }
}

fn read_component(bin: &[u8], component_type: u32, normalized: bool) -> Result<f32> {
    if component_type == 5126 {
        if bin.len() < 4 {
            bail!("short FLOAT accessor");
        }
        return Ok(f32::from_le_bytes(bin[0..4].try_into()?));
    }
    if component_type == 5123 {
        if bin.len() < 2 {
            bail!("short USHORT accessor");
        }
        let v = u16::from_le_bytes(bin[0..2].try_into()?) as f32;
        return Ok(if normalized { v / 65535.0 } else { v });
    }
    if component_type == 5125 {
        if bin.len() < 4 {
            bail!("short UINT accessor");
        }
        return Ok(u32::from_le_bytes(bin[0..4].try_into()?) as f32);
    }
    bail!("unsupported glTF component type {component_type}");
}

/// Reads one accessor as rows of up to four floats.
pub fn read_accessor(json: &Value, bin: &[u8], index: usize) -> Result<Vec<[f32; 4]>> {
    let accessors = json
        .get("accessors")
        .and_then(Value::as_array)
        .ok_or_else(|| anyhow::anyhow!("GLB has no accessors"))?;
    let views = json
        .get("bufferViews")
        .and_then(Value::as_array)
        .ok_or_else(|| anyhow::anyhow!("GLB has no bufferViews"))?;
    let accessor = accessors
        .get(index)
        .ok_or_else(|| anyhow::anyhow!("accessor {index} missing"))?;
    let view_index = accessor
        .get("bufferView")
        .and_then(Value::as_u64)
        .ok_or_else(|| anyhow::anyhow!("accessor {index} has no bufferView"))? as usize;
    let view = views
        .get(view_index)
        .ok_or_else(|| anyhow::anyhow!("bufferView {view_index} missing"))?;
    let count = accessor
        .get("count")
        .and_then(Value::as_u64)
        .unwrap_or(0) as usize;
    let comp_type = accessor
        .get("componentType")
        .and_then(Value::as_u64)
        .unwrap_or(5126) as u32;
    let normalized = accessor
        .get("normalized")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let n = components(
        accessor
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or("SCALAR"),
    );
    if n == 0 {
        bail!("unsupported accessor type");
    }
    let elem_size = component_size(comp_type)?;
    let stride = view
        .get("byteStride")
        .and_then(Value::as_u64)
        .map(|s| s as usize)
        .unwrap_or(elem_size * n);
    let view_offset = view
        .get("byteOffset")
        .and_then(Value::as_u64)
        .unwrap_or(0) as usize;
    let acc_offset = accessor
        .get("byteOffset")
        .and_then(Value::as_u64)
        .unwrap_or(0) as usize;

    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let base = view_offset + acc_offset + i * stride;
        let mut row = [0f32; 4];
        for (c, slot) in row.iter_mut().enumerate().take(n) {
            let at = base + c * elem_size;
            let slice = bin
                .get(at..at + elem_size)
                .ok_or_else(|| anyhow::anyhow!("accessor {index} row {i} out of bounds"))?;
            *slot = read_component(slice, comp_type, normalized)?;
        }
        out.push(row);
    }
    Ok(out)
}

fn is_root(name: &str) -> bool {
    name.eq_ignore_ascii_case("root") || name.eq_ignore_ascii_case("bip01")
}

/// Rebuilds the clip from a GLB using the baseline for metadata and rig name.
pub fn import_animation_from_glb(glb: &[u8], baseline: &[u8]) -> Result<Vec<u8>> {
    let (json, bin) = parse_glb(glb)?;
    let base_clip = parse_animation_clip(baseline)?;

    let nodes = json
        .get("nodes")
        .and_then(Value::as_array)
        .ok_or_else(|| anyhow::anyhow!("GLB has no nodes"))?;
    let node_name = |idx: usize| -> String {
        nodes
            .get(idx)
            .and_then(|n| n.get("name"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string()
    };

    let animations = json
        .get("animations")
        .and_then(Value::as_array)
        .ok_or_else(|| anyhow::anyhow!("GLB has no animations"))?;
    let anim = animations
        .first()
        .ok_or_else(|| anyhow::anyhow!("GLB animation list is empty"))?;
    let samplers = anim
        .get("samplers")
        .and_then(Value::as_array)
        .ok_or_else(|| anyhow::anyhow!("animation has no samplers"))?;
    let channels = anim
        .get("channels")
        .and_then(Value::as_array)
        .ok_or_else(|| anyhow::anyhow!("animation has no channels"))?;

    let basis = gltf_basis_quat();
    let basis_inv = basis.inverse();

    let mut tracks: Vec<BoneTrack> = Vec::new();
    let mut by_name: HashMap<String, usize> = HashMap::new();
    for channel in channels {
        let sampler_idx = channel
            .get("sampler")
            .and_then(Value::as_u64)
            .unwrap_or(0) as usize;
        let node_idx = channel
            .get("target")
            .and_then(|t| t.get("node"))
            .and_then(Value::as_u64)
            .unwrap_or(0) as usize;
        let path = channel
            .get("target")
            .and_then(|t| t.get("path"))
            .and_then(Value::as_str)
            .unwrap_or("");
        let name = node_name(node_idx);
        if name.is_empty() {
            continue;
        }
        let sampler = samplers
            .get(sampler_idx)
            .ok_or_else(|| anyhow::anyhow!("sampler {sampler_idx} missing"))?;
        let time_idx = sampler
            .get("input")
            .and_then(Value::as_u64)
            .unwrap_or(0) as usize;
        let value_idx = sampler
            .get("output")
            .and_then(Value::as_u64)
            .unwrap_or(0) as usize;
        let times = read_accessor(&json, bin, time_idx)?;
        let values = read_accessor(&json, bin, value_idx)?;
        let count = times.len().min(values.len());

        let track_idx = if let Some(&i) = by_name.get(&name) {
            i
        } else {
            tracks.push(BoneTrack {
                bone_name: name.clone(),
                translations: Vec::new(),
                rotations: Vec::new(),
                offset_to_rest: false,
            });
            let i = tracks.len() - 1;
            by_name.insert(name.clone(), i);
            i
        };
        let track = &mut tracks[track_idx];
        match path {
            "translation" => {
                for i in 0..count {
                    let v = values[i];
                    let (x, y, z) = if is_root(&name) {
                        (v[0], -v[2], v[1])
                    } else {
                        (v[0], v[1], v[2])
                    };
                    track.translations.push(KeyframeTranslation {
                        time_seconds: times[i][0],
                        position: Vector3 { x, y, z },
                    });
                }
            }
            "rotation" => {
                for i in 0..count {
                    let v = values[i];
                    let gltf_q = Quat::from_xyzw(v[0], v[1], v[2], v[3]);
                    // Export applies the basis change only to root bones.
                    let raw = if is_root(&name) {
                        basis_inv * gltf_q * basis
                    } else {
                        gltf_q
                    };
                    track.rotations.push(KeyframeRotation {
                        time_seconds: times[i][0],
                        rotation_euler: BoneRotation::default(),
                        rotation_quat: Vector4 {
                            x: raw.x,
                            y: raw.y,
                            z: raw.z,
                            w: raw.w,
                        },
                    });
                }
            }
            _ => {}
        }
    }

    if tracks.is_empty() {
        bail!("GLB has no usable translation/rotation channels");
    }
    let clip = AnimationClip {
        name: base_clip.name,
        target_rig: base_clip.target_rig,
        frame_rate: base_clip.frame_rate,
        duration_seconds: base_clip.duration_seconds,
        bone_tracks: tracks,
        offsets_to_rest_pose: base_clip.offsets_to_rest_pose,
    };
    let text = serde_json::to_string(&clip)?;
    import_animation_from_json(&text, baseline)
}
