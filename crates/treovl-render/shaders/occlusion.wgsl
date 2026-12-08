// Hi-Z occlusion test: zeroes the index count of indirect draws whose whole
// world AABB is behind the depth prepass.
//
// Conservative by construction: anything uncertain (behind the near plane,
// off screen, untestable bounds) stays visible.

struct Params {
    view_proj: mat4x4<f32>,
    // x: draw count, y: Hi-Z width, z: Hi-Z height, w: level count
    dims: vec4<u32>,
};

@group(0) @binding(0) var<uniform> params: Params;
// Two vec4 per draw: (min.xyz, testable), (max.xyz, unused).
@group(0) @binding(1) var<storage, read> boxes: array<vec4<f32>>;
// Indirect arguments, 5 u32 per draw (index count, instance count, first
// index, base vertex, first instance).
@group(0) @binding(2) var<storage, read_write> args: array<u32>;
// Every Hi-Z level in one view; textureLoad picks the level.
@group(0) @binding(3) var hiz: texture_2d<f32>;

@compute @workgroup_size(64)
fn cull(@builtin(global_invocation_id) id: vec3<u32>) {
    let draw = id.x;
    if (draw >= params.dims.x) {
        return;
    }
    let lo4 = boxes[draw * 2u];
    let hi4 = boxes[draw * 2u + 1u];
    if (lo4.w < 0.5) {
        return;
    }
    let lo = lo4.xyz;
    let hi = hi4.xyz;

    var rect_min = vec2<f32>(1e9);
    var rect_max = vec2<f32>(-1e9);
    var nearest = 1e9;
    var skip = false;
    for (var i = 0u; i < 8u; i = i + 1u) {
        let corner = vec3<f32>(
            select(lo.x, hi.x, (i & 1u) != 0u),
            select(lo.y, hi.y, (i & 2u) != 0u),
            select(lo.z, hi.z, (i & 4u) != 0u),
        );
        let clip = params.view_proj * vec4<f32>(corner, 1.0);
        if (clip.w <= 1e-5) {
            skip = true;
        }
        let ndc = clip.xyz / clip.w;
        // NDC y points up, the depth texture's row 0 is the top of the
        // screen: flip y or the tested rectangle is mirrored vertically.
        let uv = vec2<f32>(
            (ndc.x * 0.5 + 0.5) * f32(params.dims.y),
            (0.5 - ndc.y * 0.5) * f32(params.dims.z),
        );
        rect_min = min(rect_min, uv);
        rect_max = max(rect_max, uv);
        nearest = min(nearest, ndc.z);
    }
    if (skip) {
        return;
    }
    if (rect_min.x < 0.0 || rect_min.y < 0.0
        || rect_max.x > f32(params.dims.y) || rect_max.y > f32(params.dims.z)) {
        return;
    }

    // Pick the level whose texel spans the whole rectangle: level 0 covers
    // 2x2 pixels, every next level doubles that.
    let extent = max(rect_max - rect_min, vec2<f32>(1.0));
    let raw_level = ceil(log2(max(extent.x, extent.y))) - 1.0;
    let level = clamp(raw_level, 0.0, f32(params.dims.w) - 1.0);
    let scale = exp2(-level);
    let tile_min = vec2<i32>(floor(rect_min * scale));
    let tile_max = vec2<i32>(floor(rect_max * scale));

    var farthest = 0.0;
    for (var y = tile_min.y; y <= tile_max.y; y = y + 1) {
        for (var x = tile_min.x; x <= tile_max.x; x = x + 1) {
            farthest = max(farthest, textureLoad(hiz, vec2<i32>(x, y), i32(level)).r);
        }
    }
    if (nearest > farthest) {
        // Fully behind the prepass depth: the GPU skips a zero index count.
        args[draw * 5u] = 0u;
    }
}
