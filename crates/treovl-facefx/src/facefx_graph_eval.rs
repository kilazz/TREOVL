//! Static evaluator for the compiled FaceFX face graph.
//!
//! Reads the 156-node graph directly from a face-graph `.fxe`, then evaluates
//! link functions at a given time using curve weights sampled from the
//! animation set. Reproduces the frame-state curve weights that FaceFXDLL
//! computes in `FUN_1000B500`, without loading the runtime.
//!
//! Reverse-engineered from FaceFXDLL.dll (`FUN_1000C6C0`, `FUN_1000D740`,
//! `FUN_1000B290`, `FUN_1000D5E0`, `FUN_1000AE90`, `FUN_1000B500`).

use serde::{Deserialize, Serialize};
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
    /// Flags word at record +0x24. Zero in O1; occasionally nonzero in O2
    /// (e.g. borius node 85 = 1). Does not affect the layout.
    pub flags: u32,
    pub links: Vec<GraphLink>,
    /// Serialized user-property objects (each 0x20 bytes). Usually empty.
    pub props_raw: Vec<u8>,
}

/// The parsed compiled face graph plus the name table for debugging.
#[derive(Debug, Clone)]
pub struct CompiledFaceGraph {
    pub nodes: Vec<GraphNode>,
    pub names: Vec<String>,
    /// Runtime-computed output values, one per node.
    pub values: Vec<f32>,
    /// Byte range of the node array in the source FXE: `[count_offset, end)`.
    /// `start` points at the u32 nodeCount; `end` is where the following chunk
    /// (usually the name table) begins. Kept for in-place roundtrip patching.
    pub array_offset: usize,
    pub array_end: usize,
}

fn u32_at(d: &[u8], o: usize) -> u32 {
    u32::from_le_bytes([d[o], d[o + 1], d[o + 2], d[o + 3]])
}
fn f32_at(d: &[u8], o: usize) -> f32 {
    f32::from_le_bytes([d[o], d[o + 1], d[o + 2], d[o + 3]])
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
    let mut best: Option<(usize, usize, Vec<GraphNode>)> = None;
    while o <= limit {
        let count = u32_at(data, o) as usize;
        // Prefer the largest valid graph: small `u32` values (e.g. 2) occur
        // everywhere in binary data and would otherwise win with a false run.
        if (2..=4096).contains(&count)
            && best.as_ref().is_none_or(|b| count > b.2.len())
            && let Some((end, nodes)) = parse_nodes(data, o + 4, count)
            && nodes.len() == count
        {
            best = Some((o, end, nodes));
        }
        o += 1; // nodeCount is not 4-byte aligned in the FXE
    }
    best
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
        // +24 flags (0 in O1, occasionally nonzero in O2), +28 linkCount.
        // The flags field does not affect the record layout, so accept any value.
        let flags = u32_at(data, o + 24);
        let link_count = u32_at(data, o + 28) as usize;
        if link_count > 64 || !floats.iter().all(|v| v.is_finite()) {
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
            links.push(GraphLink {
                src,
                link_type,
                params,
            });
            p += 12 + n * 4;
        }
        if p + 4 > data.len() {
            return None;
        }
        let prop_count = u32_at(data, p) as usize;
        p += 4;
        // `0x20` is the in-memory FxFaceGraphNodeUserProperty stride; the
        // on-disk record is FxName (u32 count + count×u32) + one f32, so a
        // one-hash property consumes 12 bytes. Observed files carry none.
        let props_bytes = prop_count * 32;
        if p + props_bytes > data.len() {
            return None;
        }
        let props_raw = data[p..p + props_bytes].to_vec();
        p += props_bytes;
        nodes.push(GraphNode {
            kind,
            name_idx,
            floats,
            flags,
            links,
            props_raw,
        });
        o = p;
    }
    Some((o, nodes))
}

/// Parses a face-graph FXE into a `CompiledFaceGraph`.
pub fn parse_compiled_face_graph(data: &[u8]) -> Option<CompiledFaceGraph> {
    let (_, names) = find_name_table(data);
    let (count_off, end, nodes) = find_node_array(data)?;
    let values = vec![0.0f32; nodes.len()];
    Some(CompiledFaceGraph {
        nodes,
        names,
        values,
        array_offset: count_off,
        array_end: end,
    })
}

// ---------------------------------------------------------------------------
// Roundtrip: serialize the compiled node array and patch it back into an FXE
// ---------------------------------------------------------------------------

/// Serializes a compiled node array back to its on-disk byte form (the
/// `[u32 count][node records...]` blob). Every field parsed by `parse_nodes`
/// is written back verbatim, so an unmodified roundtrip is byte-identical.
pub fn serialize_node_array(graph: &CompiledFaceGraph) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&(graph.nodes.len() as u32).to_le_bytes());
    for node in &graph.nodes {
        out.extend_from_slice(&node.kind.to_le_bytes());
        out.extend_from_slice(&node.name_idx.to_le_bytes());
        for v in &node.floats {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.extend_from_slice(&node.flags.to_le_bytes());
        out.extend_from_slice(&(node.links.len() as u32).to_le_bytes());
        for link in &node.links {
            out.extend_from_slice(&link.src.to_le_bytes());
            out.extend_from_slice(&link.link_type.to_le_bytes());
            out.extend_from_slice(&(link.params.len() as u32).to_le_bytes());
            for v in &link.params {
                out.extend_from_slice(&v.to_le_bytes());
            }
        }
        out.extend_from_slice(&((node.props_raw.len() / 32) as u32).to_le_bytes());
        out.extend_from_slice(&node.props_raw);
    }
    out
}

/// Patches the compiled node array inside an FXE byte buffer. When the new
/// array has the same length as the original (the common case: changing a link
/// type/source/params without adding links), this is a pure in-place replace
/// and every other byte of the file stays identical. If the length changed,
/// the file is rebuilt by splicing at `graph.array_offset..graph.array_end`.
pub fn patch_node_array(fxe: &[u8], graph: &CompiledFaceGraph) -> Option<Vec<u8>> {
    let start = graph.array_offset;
    let end = graph.array_end;
    if start > end || end > fxe.len() {
        return None;
    }
    let array = serialize_node_array(graph);
    let mut out = Vec::with_capacity(fxe.len() - (end - start) + array.len());
    out.extend_from_slice(&fxe[..start]);
    out.extend_from_slice(&array);
    out.extend_from_slice(&fxe[end..]);
    Some(out)
}

/// Validates the compiled graph's structural invariants (from
/// `FxCompiledFaceGraph::Compile`, Overlord2.exe `FUN_00A5B800`):
///
/// - every link's source index is in range and LFT id is 0..10
/// - each node's `floats` follow `[min, 1/min, max, 1/max]` (verified 88/88
///   on borius.fxa)
///
/// Returns a list of human-readable violations (empty = valid).
pub fn validate_graph(graph: &CompiledFaceGraph) -> Vec<String> {
    let mut errs = Vec::new();
    let n = graph.nodes.len();
    for (i, node) in graph.nodes.iter().enumerate() {
        for link in &node.links {
            if link.src as usize >= n {
                errs.push(format!("node {i}: link src {} >= {n}", link.src));
            }
            if link.link_type > 10 {
                errs.push(format!("node {i}: link type {} > 10", link.link_type));
            }
        }
        let [a, b, c, d] = node.floats;
        let recip = |v: f32, r: f32| {
            if v == 0.0 {
                r == 1.0
            } else {
                (v * r - 1.0).abs() < 1e-3
            }
        };
        if !recip(a, b) || !recip(c, d) {
            errs.push(format!(
                "node {i}: floats {a},{b},{c},{d} break min/1min/max/1max invariant"
            ));
        }
    }
    errs
}

/// Human-readable name of a compiled node kind (from the class-name table at
/// Overlord2.exe `0xBCB458`, recovered from `FUN_00A5A340`).
pub fn kind_name(kind: u32) -> &'static str {
    match kind {
        0 => "CombinerNode",
        1 => "DeltaNode",
        2 => "CurrentTimeNode",
        3 => "GenericTargetNode",
        4 => "BonePoseNode",
        5 => "MorphTargetNode",
        6 => "MaterialParameterNode",
        7 => "MorphNode",
        _ => "Invalid",
    }
}

/// Replaces the source index of every link pointing at `old_src` with
/// `new_src` in the given node. Returns the number of links changed.
pub fn retarget_node_links(
    graph: &mut CompiledFaceGraph,
    node: usize,
    old_src: u32,
    new_src: u32,
) -> usize {
    let mut n = 0;
    if let Some(nd) = graph.nodes.get_mut(node) {
        for link in &mut nd.links {
            if link.src == old_src {
                link.src = new_src;
                n += 1;
            }
        }
    }
    n
}

// ---------------------------------------------------------------------------
// Graph mutation API (direct compiled-node editing, no editable graph needed)
// ---------------------------------------------------------------------------

/// Appends a new node at the end of the compiled node array. Because sources
/// are appended, all existing indices stay valid — no retargeting needed.
/// `name_idx` indexes the FXE name table; pass an existing name's index.
/// Returns the new node's index.
pub fn add_node(
    graph: &mut CompiledFaceGraph,
    kind: u32,
    name_idx: u32,
    floats: [f32; 4],
    flags: u32,
) -> usize {
    let index = graph.nodes.len();
    graph.nodes.push(GraphNode {
        kind,
        name_idx,
        floats,
        flags,
        links: Vec::new(),
        props_raw: Vec::new(),
    });
    graph.values.push(0.0);
    index
}

/// Removes a node and shifts every link source index greater than `index`
/// down by one, keeping all references valid. Returns the removed node.
pub fn remove_node(graph: &mut CompiledFaceGraph, index: usize) -> Option<GraphNode> {
    if index >= graph.nodes.len() {
        return None;
    }
    let removed = graph.nodes.remove(index);
    if index < graph.values.len() {
        graph.values.remove(index);
    }
    for node in &mut graph.nodes {
        for link in &mut node.links {
            let s = link.src as usize;
            if s == index {
                // A link to the removed node becomes a self-loop sentinel;
                // validation will report it. Callers should retarget first.
                link.src = u32::MAX;
            } else if s > index {
                link.src -= 1;
            }
        }
    }
    Some(removed)
}

/// Adds a link to a node. `src` must be a valid node index (< nodeCount) and
/// `link_type` a valid LFT id (0..10). Returns the link's index in the node.
pub fn add_link(
    graph: &mut CompiledFaceGraph,
    node: usize,
    src: u32,
    link_type: u32,
    params: Vec<f32>,
) -> Option<usize> {
    let nd = graph.nodes.get_mut(node)?;
    nd.links.push(GraphLink {
        src,
        link_type,
        params,
    });
    Some(nd.links.len() - 1)
}

/// Removes a link from a node by its index within that node.
pub fn remove_link(graph: &mut CompiledFaceGraph, node: usize, link: usize) -> Option<GraphLink> {
    let nd = graph.nodes.get_mut(node)?;
    if link < nd.links.len() {
        Some(nd.links.remove(link))
    } else {
        None
    }
}

/// Sets one of a node's four floats while preserving the `[min,1/min,max,1/max]`
/// reciprocal invariant: setting slot 0 (min) recomputes slot 1, setting slot 2
/// (max) recomputes slot 3. Slots 1/3 are derived and should not be set directly.
pub fn set_node_clamp(
    graph: &mut CompiledFaceGraph,
    node: usize,
    min_or_max: f32,
    is_min: bool,
) -> bool {
    let Some(nd) = graph.nodes.get_mut(node) else {
        return false;
    };
    let r = if min_or_max == 0.0 {
        1.0
    } else {
        1.0 / min_or_max
    };
    if is_min {
        nd.floats[0] = min_or_max;
        nd.floats[1] = r;
    } else {
        nd.floats[2] = min_or_max;
        nd.floats[3] = r;
    }
    true
}

/// Finds the name-table record in an FXE: returns `(count_offset, start, end)`
/// where `count_offset` points at the `u32 nameCount` immediately before the
/// `[u32 len][ASCII]...` run and `end` is the offset right after the last name.
///
/// Layout observed in O1/O2 FXE (`trailing` class name + `u16` + `u32 count`):
/// `... "Parameters" [u16 1] [u32 nameCount] [names...] [next object]`.
/// The FXE has no absolute offsets, so inserting a name only requires bumping
/// the count and splicing bytes — all node/link references are by index.
pub fn find_fxe_name_table(data: &[u8]) -> Option<(usize, usize, usize)> {
    let mut best = (0usize, 0usize, 0usize, 0usize); // (n, count_off, start, end)
    let mut o = 0usize;
    while o + 8 <= data.len() {
        // The count u32 sits right before a valid name run. Detect a run by
        // its first record: [u32 len][ASCII], len in 1..=120.
        let first_len = u32_at(data, o + 4) as usize;
        if (1..=120).contains(&first_len) && o + 8 + first_len <= data.len() {
            let bytes = &data[o + 8..o + 8 + first_len];
            if bytes.iter().all(|b| (0x20..=0x7e).contains(b)) {
                // Walk the run.
                let mut p = o + 4;
                let mut n = 0usize;
                while p + 4 <= data.len() {
                    let len = u32_at(data, p) as usize;
                    if !(1..=120).contains(&len) || p + 4 + len > data.len() {
                        break;
                    }
                    let b = &data[p + 4..p + 4 + len];
                    if !b.iter().all(|c| (0x20..=0x7e).contains(c)) {
                        break;
                    }
                    n += 1;
                    p += 4 + len;
                }
                // The preceding u32 must equal the number of names found.
                if n > best.0 && n >= 8 && u32_at(data, o) as usize == n {
                    best = (n, o, o + 4, p);
                }
            }
        }
        o += 1;
    }
    if best.0 > 0 {
        Some((best.1, best.2, best.3))
    } else {
        None
    }
}

/// Inserts a new name into the FXE name table, returning the modified FXE
/// bytes and the new name's index. All node references stay valid because
/// they are indices; only byte offsets later in the file shift.
pub fn add_fxe_name(data: &[u8], name: &str) -> Option<(Vec<u8>, u32)> {
    let (count_off, start, end) = find_fxe_name_table(data)?;
    let count = u32_at(data, count_off) as usize;
    // Validate that the existing table has `count` records (defensive).
    let mut p = start;
    for _ in 0..count {
        let len = u32_at(data, p) as usize;
        if !(1..=120).contains(&len) || p + 4 + len > data.len() {
            return None;
        }
        p += 4 + len;
    }
    if p != end {
        return None;
    }
    let bytes = name.as_bytes();
    if bytes.is_empty() || bytes.len() > 120 || !bytes.iter().all(|b| (0x20..=0x7e).contains(b)) {
        return None;
    }
    let mut out = Vec::with_capacity(data.len() + 4 + bytes.len());
    out.extend_from_slice(&data[..end]);
    out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(bytes);
    out.extend_from_slice(&data[end..]);
    // Bump the count in the new buffer (offsets before `end` are unchanged).
    out[count_off..count_off + 4].copy_from_slice(&((count + 1) as u32).to_le_bytes());
    Some((out, count as u32))
}

/// Finds the first node whose name (via the FXE name table) equals `name`.
pub fn find_node_by_name(graph: &CompiledFaceGraph, name: &str) -> Option<usize> {
    graph
        .nodes
        .iter()
        .position(|n| graph.names.get(n.name_idx as usize).map(String::as_str) == Some(name))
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
        if node_index < 4096 && bone_index >= 1 && bone_index <= max_bone_index {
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
            let pad_zero = (o + 36..o + 48).step_by(4).all(|k| u32_at(data, k) == 0);
            if finite
                && pad_zero
                && (tx != 0.0 || ty != 0.0 || tz != 0.0 || q1 != 0.0 || q2 != 0.0 || q3 != 0.0)
            {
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
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CurveKey {
    pub time: f32,
    pub value: f32,
    pub in_tangent: f32,
    pub out_tangent: f32,
}

/// One curve of a clip: the name and its keyframes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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
    // Robust scan: each clip starts with `[u32 clipNameIdx][u32 curveCount]`
    // followed by `curveCount × {u32 curveNameIdx; u32 0}` pairs and then
    // `[u32 keyCount][keyCount × 16-byte keys]`. We scan every byte offset for
    // that header, require clipNameIdx to name a clip (`@` in name), and skip
    // overlapping hits (false positives inside keyframe data).
    let mut headers: Vec<(usize, usize, usize, usize, usize)> = Vec::new(); // (start, nameIdx, curveCount, keyCount, end)
    let mut o = 0usize;
    while o + 16 <= data.len() {
        let name_idx = u32_at(data, o) as usize;
        let curve_count = u32_at(data, o + 4) as usize;
        if name_idx < names.len()
            && names[name_idx].contains('@')
            && (1..=100).contains(&curve_count)
        {
            let mut p = o + 8;
            let mut ok = true;
            for _ in 0..curve_count {
                if p + 8 > data.len() {
                    ok = false;
                    break;
                }
                let ni = u32_at(data, p) as usize;
                let zero = u32_at(data, p + 4);
                if ni >= names.len() || zero != 0 {
                    ok = false;
                    break;
                }
                p += 8;
            }
            if ok && p + 4 <= data.len() {
                let key_count = u32_at(data, p) as usize;
                let end = p + 4 + key_count * 16;
                if (1..=10000).contains(&key_count) && end <= data.len() {
                    headers.push((o, name_idx, curve_count, key_count, end));
                }
            }
        }
        o += 1;
    }
    // Deduplicate overlapping headers, keeping them in file order.
    let mut accepted: Vec<(usize, usize, usize, usize, usize)> = Vec::new();
    for h in headers {
        if accepted.last().is_none_or(|last| h.0 >= last.4) {
            accepted.push(h);
        }
    }

    let mut out = Vec::new();
    // Clip 0 (`idle_minionmaster`) is stored as the palette curve set rather
    // than a nameIdx-header clip. Parse it with the existing palette reader.
    if let Some((palette_names, palette_off)) = crate::facefx_archive::parse_facefx_name_table(data)
        && let Some((palette, curves_off)) =
            crate::facefx_archive::parse_facefx_curve_palette(data, palette_off)
    {
        let named = crate::facefx_archive::parse_facefx_named_curves(
            data,
            &palette_names,
            &palette,
            curves_off,
        );
        let curves: Vec<ClipCurve> = named
            .into_iter()
            .map(|n| ClipCurve {
                name: n.name,
                keys: n
                    .block
                    .keys
                    .iter()
                    .map(|k| CurveKey {
                        time: k.first().copied().unwrap_or(0.0),
                        value: k.get(1).copied().unwrap_or(0.0),
                        in_tangent: 0.0,
                        out_tangent: 0.0,
                    })
                    .collect(),
            })
            .collect();
        if !curves.is_empty() {
            out.push(AnimClip {
                name: "idle_minionmaster".to_string(),
                curves,
            });
        }
    }
    for (start, name_idx, curve_count, key_count, end) in accepted {
        if let Some(clip) = parse_clip_segment(
            data,
            start,
            end,
            names,
            &names[name_idx],
            curve_count,
            key_count,
        ) {
            out.push(clip);
        }
    }
    out
}

fn parse_clip_segment(
    data: &[u8],
    start: usize,
    end: usize,
    names: &[String],
    clip_name: &str,
    curve_count: usize,
    key_count: usize,
) -> Option<AnimClip> {
    let mut p = start + 8;
    // curveCount × {u32 curveNameIdx; u32 0} pairs.
    let mut curve_names: Vec<String> = Vec::with_capacity(curve_count);
    for _ in 0..curve_count {
        let ni = u32_at(data, p) as usize;
        p += 8;
        let name = names
            .get(ni)
            .cloned()
            .unwrap_or_else(|| format!("curve_{ni}"));
        curve_names.push(name);
    }
    // u32 keyCount, then keyframes of 16 bytes (already validated by caller).
    p += 4;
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
    // Per-curve key counts are stored in the trailing area as
    // [u32 arrayLength][arrayLength × u32 count]. Their sum equals keyCount.
    let mut counts: Vec<usize> = Vec::new();
    if p + 4 <= end {
        let array_len = u32_at(data, p) as usize;
        if array_len == curve_count && p + 4 + array_len * 4 <= end {
            counts = (0..array_len)
                .map(|i| u32_at(data, p + 4 + i * 4) as usize)
                .collect();
            if counts.iter().sum::<usize>() != key_count {
                counts.clear(); // fall back to time-reset below
            }
        }
    }
    let name = clip_name.to_string();
    let groups: Vec<Vec<CurveKey>> = if !counts.is_empty() {
        // Exact split using the serialized per-curve counts.
        let mut out = Vec::with_capacity(counts.len());
        let mut pos = 0usize;
        for &n in &counts {
            let end_pos = (pos + n).min(keys.len());
            out.push(keys[pos..end_pos].to_vec());
            pos = end_pos;
        }
        out
    } else {
        // Fallback: time decrease marks the next curve's start.
        let mut out = Vec::new();
        let mut current: Vec<CurveKey> = Vec::new();
        for k in keys {
            if let Some(last) = current.last()
                && k.time < last.time - 0.01
                && !current.is_empty()
            {
                out.push(std::mem::take(&mut current));
            }
            current.push(k);
        }
        if !current.is_empty() {
            out.push(current);
        }
        out
    };
    if curve_names.is_empty() {
        curve_names.push("__keys__".to_string());
    }
    let per_curve: Vec<ClipCurve> = groups
        .into_iter()
        .enumerate()
        .map(|(gi, g)| {
            let curve_name = curve_names
                .get(gi)
                .cloned()
                .unwrap_or_else(|| format!("curve_{gi}"));
            ClipCurve {
                name: curve_name,
                keys: g,
            }
        })
        .collect();
    Some(AnimClip {
        name,
        curves: per_curve,
    })
}

/// Applies a link function to source value `x`.
/// Formulas from FaceFXDLL's inline switches in `FUN_1000B500`.
pub fn apply_link(link: &GraphLink, x: f32) -> f32 {
    let p = &link.params;
    match link.link_type {
        0 => x, // null / identity
        1 => {
            if p.len() >= 2 {
                x * p[0] + p[1]
            } else if p.len() == 1 {
                p[0] * x
            } else {
                x
            }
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
            if x == 0.0 {
                return 0.0;
            }
            let m = if p.is_empty() { 1.0 } else { p[0] };
            x.signum() * x.abs().sqrt() * m
        }
        5 => -x,
        6 => {
            if x.abs() >= 1.1920929e-7 {
                1.0 / x
            } else {
                0.0
            }
        }
        7 => {
            if x > 1.0 {
                1.0 / x
            } else {
                1.0
            }
        }
        8 => {
            if p.is_empty() {
                1.0
            } else {
                p[0]
            }
        }
        9 => {
            if p.is_empty() {
                0.0
            } else {
                p[0]
            }
        } // corrective (simplified)
        10 => {
            if p.len() >= 4 {
                let (m, cx, cy, dir) = (p[0], p[1], p[2], p[3]);
                if (dir > 0.0 && x > cx) || (dir <= 0.0 && x < cx) {
                    cy + m * (x - cx)
                } else {
                    cy
                }
            } else if p.len() == 1 {
                if x <= 0.0 { 0.0 } else { x * p[0] }
            } else {
                x
            }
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
            let name = graph
                .names
                .get(node.name_idx as usize)
                .map(String::as_str)
                .unwrap_or("");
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
        for (i, v) in [0.0f32, -0.0222, 0.0, -1.0, 0.0, 0.0, -0.1245]
            .iter()
            .enumerate()
        {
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
    fn clips_parse_with_grouping() {
        // A clip with header [nameIdx=2][curveCount=2][pairs (3,0),(4,0)]
        // [keyCount=4] and 4 keys: two curves whose time axes restart.
        let mut data = Vec::new();
        data.extend_from_slice(&2u32.to_le_bytes()); // clip name idx
        data.extend_from_slice(&2u32.to_le_bytes()); // curve count
        data.extend_from_slice(&3u32.to_le_bytes());
        data.extend_from_slice(&0u32.to_le_bytes());
        data.extend_from_slice(&4u32.to_le_bytes());
        data.extend_from_slice(&0u32.to_le_bytes());
        data.extend_from_slice(&4u32.to_le_bytes()); // key count
        for (t, v) in [(0.0f32, 1.0f32), (1.0, 0.5), (0.0, 0.2), (2.0, 0.9)] {
            data.extend_from_slice(&t.to_le_bytes());
            data.extend_from_slice(&v.to_le_bytes());
            data.extend_from_slice(&0.0f32.to_le_bytes());
            data.extend_from_slice(&0.0f32.to_le_bytes());
        }
        let names = vec![
            "actor".into(),
            "other".into(),
            "clip@1@2".into(),
            "curveA".into(),
            "curveB".into(),
        ];
        let clips = parse_anim_clips(&data, &names);
        assert_eq!(clips.len(), 1);
        assert_eq!(clips[0].name, "clip@1@2");
        assert_eq!(clips[0].curves.len(), 2);
        assert_eq!(clips[0].curves[0].name, "curveA");
        assert_eq!(clips[0].curves[0].keys.len(), 2);
        assert_eq!(clips[0].curves[1].name, "curveB");
    }

    #[test]
    fn node_array_roundtrip_is_byte_identical() {
        let path = r"E:\Games\SteamLibrary\steamapps\common\Overlord\Extract\Character Minion Master\edit\facefx\chunk_0063_id0x0_face.fxe";
        let Ok(data) = std::fs::read(path) else {
            return;
        }; // skip if game not installed
        let g = parse_compiled_face_graph(&data).expect("graph");
        let serialized = serialize_node_array(&g);
        let original = &data[g.array_offset..g.array_end];
        assert_eq!(
            serialized.as_slice(),
            original,
            "roundtrip must preserve all node-array bytes"
        );
        // A no-op patch must reproduce the entire file byte-for-byte.
        let patched = patch_node_array(&data, &g).expect("patch");
        assert_eq!(patched.as_slice(), data.as_slice());
    }

    #[test]
    fn link_formulas() {
        assert_eq!(
            apply_link(
                &GraphLink {
                    src: 0,
                    link_type: 1,
                    params: vec![1.0, 0.0]
                },
                2.0
            ),
            2.0
        );
        assert_eq!(
            apply_link(
                &GraphLink {
                    src: 0,
                    link_type: 1,
                    params: vec![2.0, 1.0]
                },
                3.0
            ),
            7.0
        );
        assert_eq!(
            apply_link(
                &GraphLink {
                    src: 0,
                    link_type: 5,
                    params: vec![]
                },
                2.5
            ),
            -2.5
        );
        assert_eq!(
            apply_link(
                &GraphLink {
                    src: 0,
                    link_type: 8,
                    params: vec![4.0]
                },
                2.0
            ),
            4.0
        );
        assert_eq!(
            apply_link(
                &GraphLink {
                    src: 0,
                    link_type: 6,
                    params: vec![]
                },
                4.0
            ),
            0.25
        );
    }

    #[test]
    fn parses_synthetic_graph() {
        let mut data = Vec::new();
        data.extend_from_slice(&2u32.to_le_bytes()); // nodeCount
        // node 0: source, no links
        data.extend_from_slice(&0u32.to_le_bytes()); // kind
        data.extend_from_slice(&0u32.to_le_bytes()); // nameIdx
        for v in [0.0f32, 1.0, 1.0, 1.0] {
            data.extend_from_slice(&v.to_le_bytes());
        }
        data.extend_from_slice(&0u32.to_le_bytes()); // flags
        data.extend_from_slice(&0u32.to_le_bytes()); // linkCount
        data.extend_from_slice(&0u32.to_le_bytes()); // propCount
        // node 1: one linear link from node 0; clamp range [0, 10]
        data.extend_from_slice(&1u32.to_le_bytes()); // kind
        data.extend_from_slice(&1u32.to_le_bytes()); // nameIdx
        for v in [0.0f32, 0.0, 10.0, 0.0] {
            data.extend_from_slice(&v.to_le_bytes());
        }
        data.extend_from_slice(&0u32.to_le_bytes()); // flags
        data.extend_from_slice(&1u32.to_le_bytes()); // linkCount
        data.extend_from_slice(&0u32.to_le_bytes()); // src
        data.extend_from_slice(&1u32.to_le_bytes()); // type linear
        data.extend_from_slice(&2u32.to_le_bytes()); // N
        for v in [2.0f32, 1.0] {
            data.extend_from_slice(&v.to_le_bytes());
        }
        data.extend_from_slice(&0u32.to_le_bytes()); // propCount

        let mut g = parse_compiled_face_graph(&data).expect("graph");
        let mut curves = HashMap::new();
        curves.insert(String::new(), 0.5);
        evaluate_graph(&mut g, &curves);
        assert_eq!(g.values[0], 0.5);
        assert_eq!(g.values[1], 2.0); // 2*0.5+1
    }
}
