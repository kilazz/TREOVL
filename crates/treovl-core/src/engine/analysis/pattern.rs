#![allow(dead_code)]

use serde_json::{Value, json};

use crate::engine::analysis::dictionary::DICTIONARY;

pub struct StrideAnalysis {
    pub detected_stride: usize,
    pub element_count: usize,
    pub pattern_type: &'static str,
    pub samples: Value,
}

/// Interpret a raw chunk multiple ways so downstream code can see all hypotheses.
fn interpret_chunk(chunk: &[u8]) -> Value {
    let mut map = serde_json::Map::new();
    let mut any_plausible = false;

    if chunk.len().is_multiple_of(4) {
        let mut floats_ok = true;
        let mut floats = Vec::with_capacity(chunk.len() / 4);
        let mut u32s = Vec::with_capacity(chunk.len() / 4);
        let mut crc_hits: Vec<Value> = Vec::new();

        for c in chunk.as_chunks::<4>().0 {
            let f = f32::from_le_bytes(*c);
            let u = u32::from_le_bytes(*c);
            if !(f.is_finite() && f.abs() < 1_000_000.0) {
                floats_ok = false;
            }
            floats.push(f);
            u32s.push(u);
            for (kind, name) in DICTIONARY.lookup_any(u) {
                crc_hits.push(json!({ "u32": u, "kind": kind, "crc_matches": name }));
            }
        }

        if floats_ok {
            map.insert("f32".into(), json!(floats));
            any_plausible = true;
        }
        map.insert("u32".into(), json!(u32s));

        if chunk.len().is_multiple_of(2) {
            let i16s: Vec<i16> = chunk
                .as_chunks::<2>()
                .0
                .iter()
                .map(|c| i16::from_le_bytes(*c))
                .collect();
            let as_f32: Vec<f32> = i16s.iter().map(|&v| v as f32 / 32767.0).collect();
            map.insert("i16".into(), json!(i16s));
            map.insert("i16_as_f32".into(), json!(as_f32));
        }

        if !crc_hits.is_empty() {
            map.insert("crc_hits".into(), Value::Array(crc_hits));
            any_plausible = true;
        }
    }

    if chunk.len().is_multiple_of(2) && !chunk.len().is_multiple_of(4) {
        let i16s: Vec<i16> = chunk
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| i16::from_le_bytes(*c))
            .collect();
        map.insert("i16".into(), json!(i16s));
    }

    map.insert("plausible".into(), json!(any_plausible));
    Value::Object(map)
}

fn classify_stride(stride: usize) -> &'static str {
    match stride {
        4 => "Scalar array (u32 / f32 / i16 pair)",
        8 => "Pair of scalars (u32×2, f32×2, or 4×i16)",
        12 => "Array of 3D Coordinates / Vector3",
        16 => "Vector4 / Quaternion / RGBA / 4×f32",
        24 => "Bounding box (Vec3 min + Vec3 max)",
        32 => "Structured vertex or entity record",
        48 => "3×Vector4 (matrix rows or basis vectors)",
        64 => "4×4 transformation matrix",
        128 => "Two 4×4 matrices (transform + inverse)",
        _ => "Regular structured array",
    }
}

pub fn analyze_stride_and_pattern(data: &[u8]) -> Option<StrideAnalysis> {
    if data.len() < 4 {
        return None;
    }

    let candidate_strides = [4, 8, 12, 16, 24, 32, 48, 64, 128];
    let mut best: Option<StrideAnalysis> = None;

    for &stride in &candidate_strides {
        if !data.len().is_multiple_of(stride) || data.len() / stride < 2 {
            continue;
        }

        let count = data.len() / stride;
        let sample_count = count.min(3);
        let mut samples = Vec::with_capacity(sample_count);
        let mut valid = true;

        for i in 0..sample_count {
            let chunk = &data[i * stride..(i + 1) * stride];
            let interp = interpret_chunk(chunk);
            if !interp["plausible"].as_bool().unwrap_or(false) {
                valid = false;
                break;
            }
            samples.push(interp);
        }

        if valid {
            let better = match &best {
                None => true,
                Some(b) => stride > b.detected_stride,
            };
            if better {
                best = Some(StrideAnalysis {
                    detected_stride: stride,
                    element_count: count,
                    pattern_type: classify_stride(stride),
                    samples: json!({ "elements": samples }),
                });
            }
        }
    }

    best
}
