// GPU compaction of indirect draws.
//
// Runs after the Hi-Z test, which zeroes the index count of fully occluded
// draws. Each surviving draw is appended (atomically) to the region of its
// pipeline kind, so the CPU records one indirect-count draw per kind instead
// of walking the whole args buffer.

struct Params {
    // x: draw count, y: capacity of one region, zw: reserved
    info: vec4<u32>,
};

@group(0) @binding(0) var<uniform> params: Params;
// Args written by the occlusion test, 5 u32 per draw.
@group(0) @binding(1) var<storage, read> src: array<u32>;
// Three regions (terrain, textured, flat) of `params.info.y` draws each.
@group(0) @binding(2) var<storage, read_write> dst: array<u32>;
// One atomic counter per region, zeroed before every frame.
@group(0) @binding(3) var<storage, read_write> counts: array<atomic<u32>>;
// Two vec4 per draw; the second one's w holds the pipeline kind bits.
@group(0) @binding(4) var<storage, read> boxes: array<vec4<f32>>;

@compute @workgroup_size(64)
fn compact(@builtin(global_invocation_id) id: vec3<u32>) {
    let draw = id.x;
    if (draw >= params.info.x) {
        return;
    }
    let index_count = src[draw * 5u];
    if (index_count == 0u) {
        return;
    }
    let kind = bitcast<u32>(boxes[draw * 2u + 1u].w);
    let slot = atomicAdd(&counts[kind], 1u);
    if (slot >= params.info.y) {
        return;
    }
    let base = kind * params.info.y * 5u + slot * 5u;
    for (var i = 0u; i < 5u; i = i + 1u) {
        dst[base + i] = src[draw * 5u + i];
    }
}
