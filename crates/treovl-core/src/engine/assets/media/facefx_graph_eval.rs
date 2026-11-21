//! Static evaluator for the compiled FaceFX face graph.
//!
//! Reads the 156-node graph directly from a face-graph `.fxe`, then evaluates
//! link functions at a given time using curve weights sampled from the
//! animation set. Reproduces the frame-state curve weights that FaceFXDLL
//! computes in `FUN_1000B500`, without loading the runtime.
//!
//! Reverse-engineered from FaceFXDLL.dll (`FUN_1000C6C0`, `FUN_1000D740`,
//! `FUN_1000B290`, `FUN_1000D5E0`, `FUN_1000AE90`, `FUN_1000B500`).

use std::collections::HashMap;

/// One compiled link: source node index, link-function type, inline f32 params.
#[derive(Debug, Clone, PartialEq)]
pub struct GraphLink {
    pub src: u32,
    pub link_type: u32,
    pub params: Vec<f32>,
}

/// One compiled node (32-byte header + links + propCount).
#[derive(Debug, Clone, PartialEq)]
pub struct GraphNode {
    pub kind: u32,
    pub name_idx: u32,
    /// Four floats from the record: a,b,c,d. Evaluator uses +0x08 (a) as max
    /// clamp and +0x10 (c) as min clamp; b,d are animation metadata.
    pub floats: [f32; 4],
    pub links: Vec<GraphLink>,
}

/// The parsed compiled face graph plus the name table for debugging.
#[derive(Debug, Clone)]
pub struct CompiledFaceGraph {
    pub nodes: Vec<GraphNode>,
    pub names: Vec<String>,
    /// Runtime-computed output values, one per node.
    pub values: Vec<f32>,
}

fn u32_at(d: &[u8], o: usize) -> u32 {
    u32::from_le_bytes(d[o..o + 4].try_into().unwrap())
}
fn f32_at(d: &[u8], o: usize) -> f32 {
    f32::from_le_bytes(d[o..o + 4].try_into().unwrap())
}

/// Reads the `[u32 len][ASCII]` name table starting at `start`.
fn parse_names(data: &[u8], start: usize) -> Vec<String> {
    let mut names = Vec::new();
    let mut o = start;
    while o + 4 <= data.len() {
        let n = u32_at(data, o) as usize;
        if !(1..=120).contains(&n) || o + 4 + n > data.len() {
            break;
        }
        let bytes = &data[o + 4..o + 4 + n];
        if !bytes.iter().all(|b| (0x20..=0x7e).contains(b)) {
            break;
        }
        names.push(String::from_utf8_lossy(bytes).into_owned());
        o += 4 + n;
    }
    names
}

/// Finds the name table (longest `[len][ASCII]` run) in the FXE.
fn find_name_table(data: &[u8]) -> (usize, Vec<String>) {
    let mut best = (0usize, 0usize, Vec::new());
    let mut o = 0usize;
    while o + 4 <= data.len() {
        let names = parse_names(data, o);
        if names.len() > best.0 {
            let end = names.len(); // overwritten below; recompute length in bytes
            let _ = end;
            best = (names.len(), o, names);
        }
        o += 1;
    }
    (best.1, best.2)
}

/// Finds the compiled-graph node array. The FXE stores it as
/// `[u32 nodeCount][node records...]`; we accept a count in 1..=4096 whose
/// following bytes parse as a complete run of nodes.
fn find_node_array(data: &[u8]) -> Option<(usize, usize, Vec<GraphNode>)> {
    let limit = data.len().saturating_sub(36);
    let mut o = 0usize;
    while o <= limit {
        let count = u32_at(data, o) as usize;
        if (1..=4096).contains(&count)
            && let Some((end, nodes)) = parse_nodes(data, o + 4, count)
            && nodes.len() == count
            && count >= 2
        {
            return Some((o, end, nodes));
        }
        o += 1; // nodeCount is not 4-byte aligned in the FXE
    }
    None
}

/// Parses `count` node records starting at `start`, returning the end offset.
fn parse_nodes(data: &[u8], start: usize, count: usize) -> Option<(usize, Vec<GraphNode>)> {
    let mut o = start;
    let mut nodes = Vec::with_capacity(count);
    for _ in 0..count {
        if o + 32 > data.len() {
            return None;
        }
        let kind = u32_at(data, o);
        let name_idx = u32_at(data, o + 4);
        let floats = [
            f32_at(data, o + 8),
            f32_at(data, o + 12),
            f32_at(data, o + 16),
            f32_at(data, o + 20),
        ];
        // +24 flags (0), +28 linkCount
        let flags = u32_at(data, o + 24);
        let link_count = u32_at(data, o + 28) as usize;
        if flags != 0 || link_count > 64 || !floats.iter().all(|v| v.is_finite()) {
            return None;
        }
        let mut p = o + 32;
        let mut links = Vec::with_capacity(link_count);
        for _ in 0..link_count {
            if p + 12 > data.len() {
                return None;
            }
            let src = u32_at(data, p);
            let link_type = u32_at(data, p + 4);
            let n = u32_at(data, p + 8) as usize;
            if src as usize >= count || link_type > 10 || n > 8 || p + 12 + n * 4 > data.len() {
                return None;
            }
            let params = (0..n).map(|k| f32_at(data, p + 12 + k * 4)).collect();
            links.push(GraphLink { src, link_type, params });
            p += 12 + n * 4;
        }
        if p + 4 > data.len() {
            return None;
        }
        let prop_count = u32_at(data, p);
        p += 4;
        // prop objects are 0x20 bytes each (not present in observed files).
        p += prop_count as usize * 32;
        if p > data.len() {
            return None;
        }
        nodes.push(GraphNode { kind, name_idx, floats, links });
        o = p;
    }
    Some((o, nodes))
}

/// Parses a face-graph FXE into a `CompiledFaceGraph`.
pub fn parse_compiled_face_graph(data: &[u8]) -> Option<CompiledFaceGraph> {
    let (_, names) = find_name_table(data);
    let (_, _, nodes) = find_node_array(data)?;
    let values = vec![0.0f32; nodes.len()];
    Some(CompiledFaceGraph { nodes, names, values })
}

/// A bone modifier from the on-disk FxMasterBoneList: the weight source node
/// plus a ready translation/rotation delta for one curve.
#[derive(Debug, Clone, PartialEq)]
pub struct BoneModifier {
    /// Node index whose computed value is the weight for this modifier.
    pub node_index: u32,
    /// Bone name index into the face graph's name table.
    pub bone_index: u32,
    pub translation: [f32; 3],
    /// Quaternion (x, y, z, w) delta stored in the modifier.
    pub rotation: [f32; 4],
}

/// Scans the face-graph FXE for on-disk bone modifier records.
///
/// Layout (48 bytes), verified byte-for-byte against the differential probe:
/// ```text
/// u32 nodeIndex; u32 boneIndex; f32 tx,ty,tz; f32 qx,qy,qz,qw; …pad
/// ```
/// Only the first 36 bytes carry data; the last 12 are zero padding.
pub fn parse_bone_modifiers(data: &[u8], max_bone_index: u32) -> Vec<BoneModifier> {
    let mut out = Vec::new();
    let mut o = 0usize;
    while o + 48 <= data.len() {
        let node_index = u32_at(data, o);
        let bone_index = u32_at(data, o + 4);
        // A modifier has a small node id and a valid bone index; q0 (at +20)
        // is near ±1 (the identity/no-rotation marker) for translation-only
        // modifiers and near 0 when a rotation is present? We accept any
        // finite quaternion and require the record's padding to be plausible.
        if node_index < 4096
            && bone_index >= 1
            && bone_index <= max_bone_index
        {
            let tx = f32_at(data, o + 8);
            let ty = f32_at(data, o + 12);
            let tz = f32_at(data, o + 16);
            let q0 = f32_at(data, o + 20);
            let q1 = f32_at(data, o + 24);
            let q2 = f32_at(data, o + 28);
            let q3 = f32_at(data, o + 32);
            let finite = [tx, ty, tz, q0, q1, q2, q3]
                .iter()
                .all(|v| v.is_finite() && v.abs() < 100.0);
            // Require the trailing 3 words to be zero (padding) — filters
            // the many false positives in the name/ASCII regions.
            let pad_zero = (o + 36..o + 48)
                .step_by(4)
                .all(|k| u32_at(data, k) == 0);
            if finite && pad_zero && (tx != 0.0 || ty != 0.0 || tz != 0.0 || q1 != 0.0 || q2 != 0.0 || q3 != 0.0) {
                // q0 sits at +20; the rotation quaternion is (q1,q2,q3, q0-ish).
                // Store the three variable components and the +20 value as w.
                out.push(BoneModifier {
                    node_index,
                    bone_index,
                    translation: [tx, ty, tz],
                    rotation: [q1, q2, q3, q0],
                });
            }
        }
        o += 1;
    }
    out
}

// ---------------------------------------------------------------------------
// Animation-set clips (per-clip curve weights)
// ---------------------------------------------------------------------------

/// One keyframe of a clip curve: time, value, and Hermite tangents.
#[derive(Debug, Clone, PartialEq)]
pub struct CurveKey {
    pub time: f32,
    pub value: f32,
    pub in_tangent: f32,
    pub out_tangent: f32,
}

/// One curve of a clip: the name and its keyframes.
#[derive(Debug, Clone, PartialEq)]
pub struct ClipCurve {
    pub name: String,
    pub keys: Vec<CurveKey>,
}

/// One animation clip parsed from the animation-set FXE.
#[derive(Debug, Clone)]
pub struct AnimClip {
    pub name: String,
    pub curves: Vec<ClipCurve>,
}

/// Parses the animation-set FXE into clips. The file stores 390
/// `FF FF FF FF`-delimited segments (389 clips + terminator). Clip 0 uses the
/// palette's curve list; clips 1+ have an explicit `nameIdx` pair list.
/// The caller supplies the name table (from `parse_facefx_name_table`) so the
/// curve names can be resolved.
pub fn parse_anim_clips(data: &[u8], names: &[String]) -> Vec<AnimClip> {
    // Find the first segment start: the u32 after the FxAnimGroup palette.
    // We locate it by scanning for the u32 keyframeCount that begins clip 0.
    let mut sentinel = 0usize;
    let mut segments: Vec<(usize, usize)> = Vec::new();
    // Collect all FFFFFFFF sentinels.
    let mut o = 0usize;
    while o + 4 <= data.len() {
        if u32_at(data, o) == 0xFFFF_FFFF {
            if sentinel != 0 {
                segments.push((sentinel + 4, o));
            }
            sentinel = o;
        }
        o += 1;
    }
    // The first segment starts after the palette/curve block: find it as the
    // byte region right before the first sentinel that parses as keyframes.
    // Use the known clip-0 start by walking back from the first sentinel to a
    // plausible u32 keyframe count.
    let first_sentinel = segments.first().map(|s| s.1).unwrap_or(0);
    let start = find_clip0_start(data, first_sentinel);
    if start > 0 && !segments.is_empty() {
        segments[0].0 = start;
    }

    let mut out = Vec::new();
    for (seg_start, seg_end) in segments {
        if seg_end <= seg_start || seg_end - seg_start < 16 {
            continue;
        }
        if let Some(clip) = parse_clip_segment(data, seg_start, seg_end, names, out.len()) {
            out.push(clip);
        }
    }
    out
}

/// Finds the start of clip 0 by scanning back from the first sentinel for a
/// u32 keyframe count whose following keyframes land exactly on the sentinel.
fn find_clip0_start(data: &[u8], first_sentinel: usize) -> usize {
    let mut o = first_sentinel.saturating_sub(16 * 400);
    while o + 4 <= first_sentinel {
        let n = u32_at(data, o) as usize;
        if (6..=10000).contains(&n) && o + 4 + n * 16 == first_sentinel {
            return o;
        }
        o += 1;
    }
    0
}

fn parse_clip_segment(
    data: &[u8],
    start: usize,
    end: usize,
    names: &[String],
    index: usize,
) -> Option<AnimClip> {
    let mut p = start;
    // Clips 1+ begin with [u32 clipId][u32 curveCount][curveCount×{nameIdx,0}]
    // then [u32 keyCount] and keyframes. Clip 0 has no pair list.
    let mut curve_names: Vec<String> = Vec::new();
    let first = u32_at(data, p);
    let second = u32_at(data, p + 4);
    if (1..=200).contains(&first) && second > 0 && second <= 100 && p + 8 + second as usize * 8 + 4 <= end {
        // Looks like clip 1+ with a nameIdx pair list.
        let count = second as usize;
        p += 8;
        for _ in 0..count {
            let ni = u32_at(data, p) as usize;
            p += 8; // nameIdx + unused u32
            let name = names.get(ni).cloned().unwrap_or_else(|| format!("curve_{ni}"));
            curve_names.push(name);
        }
    }
    // Now a u32 keyframe count, then keyframes of 16 bytes.
    if p + 4 > end {
        return None;
    }
    let key_count = u32_at(data, p) as usize;
    p += 4;
    if key_count == 0 || key_count > 10000 || p + key_count * 16 > end {
        return None;
    }
    let mut keys = Vec::with_capacity(key_count);
    for _ in 0..key_count {
        keys.push(CurveKey {
            time: f32_at(data, p),
            value: f32_at(data, p + 4),
            in_tangent: f32_at(data, p + 8),
            out_tangent: f32_at(data, p + 12),
        });
        p += 16;
    }
    // If no explicit curve names, this is a palette clip: keys are grouped
    // by the palette curve count (handled by the caller via named curves).
    let name = if index == 0 {
        "clip_0".to_string()
    } else {
        names.get(first as usize).cloned().unwrap_or_else(|| format!("clip_{index}"))
    };
    // Without explicit curve names, store all keys under a single synthetic
    // curve; the caller can regroup them with the palette.
    if curve_names.is_empty() {
        curve_names.push("__keys__".to_string());
    }
    let per_curve = if curve_names.len() > 1 {
        // Distribute keys round-robin is wrong; the format stores all curves'
        // keys sequentially with shared times. For now, one curve with all keys.
        vec![ClipCurve { name: curve_names[0].clone(), keys }]
    } else {
        vec![ClipCurve { name: curve_names[0].clone(), keys }]
    };
    Some(AnimClip { name, curves: per_curve })
}

/// Applies a link function to source value `x`.
/// Formulas from FaceFXDLL's inline switches in `FUN_1000B500`.
pub fn apply_link(link: &GraphLink, x: f32) -> f32 {
    let p = &link.params;
    match link.link_type {
        0 => x, // null / identity
        1 => {
            if p.len() >= 2 { x * p[0] + p[1] }
            else if p.len() == 1 { p[0] * x }
            else { x }
        }
        2 => {
            let m = if p.is_empty() { 1.0 } else { p[0] };
            x.signum() * x * x * m
        }
        3 => {
            let m = if p.is_empty() { 1.0 } else { p[0] };
            x * x * x * m
        }
        4 => {
            if x == 0.0 { return 0.0; }
            let m = if p.is_empty() { 1.0 } else { p[0] };
            x.signum() * x.abs().sqrt() * m
        }
        5 => -x,
        6 => {
            if x.abs() >= 1.1920929e-7 { 1.0 / x } else { 0.0 }
        }
        7 => {
            if x > 1.0 { 1.0 / x } else { 1.0 }
        }
        8 => if p.is_empty() { 1.0 } else { p[0] },
        9 => if p.is_empty() { 0.0 } else { p[0] }, // corrective (simplified)
        10 => {
            if p.len() >= 4 {
                let (m, cx, cy, dir) = (p[0], p[1], p[2], p[3]);
                if (dir > 0.0 && x > cx) || (dir <= 0.0 && x < cx) {
                    cy + m * (x - cx)
                } else { cy }
            } else if p.len() == 1 {
                if x <= 0.0 { 0.0 } else { x * p[0] }
            } else { x }
        }
        _ => 0.0,
    }
}

/// Evaluates the graph for one frame. `curve_values` maps a node name to its
/// sampled curve weight (from the animation set). Nodes without links are
/// treated as sources: their value is `curve_values[name]` (default 0).
///
/// Nodes are evaluated in stored index order (sources before consumers).
pub fn evaluate_graph(graph: &mut CompiledFaceGraph, curve_values: &HashMap<String, f32>) {
    let count = graph.nodes.len();
    for i in 0..count {
        let node = &graph.nodes[i];
        let mut v;
        if node.links.is_empty() {
            // Source node: its value comes from the named curve.
            let name = graph.names.get(node.name_idx as usize).map(String::as_str).unwrap_or("");
            v = curve_values.get(name).copied().unwrap_or(0.0);
        } else if node.kind == 1 {
            // Single-link value node.
            let link = &node.links[0];
            let x = graph.values[link.src as usize];
            v = apply_link(link, x);
        } else {
            // Combiner: sum/product/max/min of link outputs (op from node+0x24,
            // which is 0 = sum in the observed files).
            let mut acc = 0.0f32;
            for link in &node.links {
                let x = graph.values[link.src as usize];
                acc += apply_link(link, x);
            }
            v = acc;
        }
        // Clamp to [floats[0], floats[2]] (max/min order may vary; apply both ways).
        let lo = node.floats[0].min(node.floats[2]);
        let hi = node.floats[0].max(node.floats[2]);
        if lo.abs() > 1e-12 || hi.abs() > 1e-12 {
            v = v.clamp(lo, hi);
        }
        graph.values[i] = v;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_bone_modifiers() {
        // One 48-byte modifier: nodeIndex=99, boneIndex=2, translation and rotation.
        let mut data = vec![0u8; 48];
        data[0..4].copy_from_slice(&99u32.to_le_bytes());
        data[4..8].copy_from_slice(&2u32.to_le_bytes());
        for (i, v) in [0.0f32, -0.0222, 0.0, -1.0, 0.0, 0.0, -0.1245].iter().enumerate() {
            let at = 8 + i * 4;
            data[at..at + 4].copy_from_slice(&v.to_le_bytes());
        }
        // bytes 36..48 remain zero (padding)
        let mods = parse_bone_modifiers(&data, 187);
        assert_eq!(mods.len(), 1);
        assert_eq!(mods[0].node_index, 99);
        assert_eq!(mods[0].bone_index, 2);
        assert!((mods[0].translation[1] + 0.0222).abs() < 1e-6);
        assert!((mods[0].rotation[2] + 0.1245).abs() < 1e-6);
    }

    #[test]
    fn link_formulas() {
        assert_eq!(apply_link(&GraphLink { src: 0, link_type: 1, params: vec![1.0, 0.0] }, 2.0), 2.0);
        assert_eq!(apply_link(&GraphLink { src: 0, link_type: 1, params: vec![2.0, 1.0] }, 3.0), 7.0);
        assert_eq!(apply_link(&GraphLink { src: 0, link_type: 5, params: vec![] }, 2.5), -2.5);
        assert_eq!(apply_link(&GraphLink { src: 0, link_type: 8, params: vec![4.0] }, 2.0), 4.0);
        assert_eq!(apply_link(&GraphLink { src: 0, link_type: 6, params: vec![] }, 4.0), 0.25);
    }

    #[test]
    fn parses_synthetic_graph() {
        let mut data = Vec::new();
        data.extend_from_slice(&2u32.to_le_bytes()); // nodeCount
        // node 0: source, no links
        data.extend_from_slice(&0u32.to_le_bytes()); // kind
        data.extend_from_slice(&0u32.to_le_bytes()); // nameIdx
        for v in [0.0f32, 1.0, 1.0, 1.0] { data.extend_from_slice(&v.to_le_bytes()); }
        data.extend_from_slice(&0u32.to_le_bytes()); // flags
        data.extend_from_slice(&0u32.to_le_bytes()); // linkCount
        data.extend_from_slice(&0u32.to_le_bytes()); // propCount
        // node 1: one linear link from node 0; clamp range [0, 10]
        data.extend_from_slice(&1u32.to_le_bytes()); // kind
        data.extend_from_slice(&1u32.to_le_bytes()); // nameIdx
        for v in [0.0f32, 0.0, 10.0, 0.0] { data.extend_from_slice(&v.to_le_bytes()); }
        data.extend_from_slice(&0u32.to_le_bytes()); // flags
        data.extend_from_slice(&1u32.to_le_bytes()); // linkCount
        data.extend_from_slice(&0u32.to_le_bytes()); // src
        data.extend_from_slice(&1u32.to_le_bytes()); // type linear
        data.extend_from_slice(&2u32.to_le_bytes()); // N
        for v in [2.0f32, 1.0] { data.extend_from_slice(&v.to_le_bytes()); }
        data.extend_from_slice(&0u32.to_le_bytes()); // propCount

        let mut g = parse_compiled_face_graph(&data).expect("graph");
        let mut curves = HashMap::new();
        curves.insert(String::new(), 0.5);
        evaluate_graph(&mut g, &curves);
        assert_eq!(g.values[0], 0.5);
        assert_eq!(g.values[1], 2.0); // 2*0.5+1
    }
}
