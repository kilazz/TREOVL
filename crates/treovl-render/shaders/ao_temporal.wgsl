// Temporal accumulation for the CORTAO filtered AO.
// CORTAO's README specifies Prefilter + Temporal Filter: the bilateral filter
// alone does not remove the noise of the 16-ray main pass. This pass reprojects
// the previous frame's AO and blends it with the current filtered result.

struct Params {
    inv_view_proj: mat4x4<f32>,
    view_proj: mat4x4<f32>,
    prev_view_proj: mat4x4<f32>,
    screen: vec4<f32>, // xy = size, zw = 1 / size
    params: vec4<f32>, // x = blend, y = history enabled
};

@group(0) @binding(0) var<uniform> u: Params;
@group(0) @binding(1) var current_ao: texture_2d<f32>;
@group(0) @binding(2) var scene_depth: texture_depth_2d;
@group(0) @binding(3) var history: texture_2d<f32>;
@group(0) @binding(4) var ao_out: texture_storage_2d<rgba8snorm, write>;
@group(0) @binding(5) var history_out: texture_storage_2d<rgba16float, write>;
@group(0) @binding(6) var linear_sampler: sampler;

@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
    if (any(gid.xy >= vec2<u32>(u.screen.xy))) { return; }
    let p = vec2<i32>(gid.xy);
    let depth = textureLoad(scene_depth, p, 0);
    let current_data = textureLoad(current_ao, p, 0);
    let current = current_data.r;

    // Background or a fresh history cannot be reprojected. alpha = 1.0 is the
    // sentinel for "no surface here" in the history texture.
    if (depth >= 0.9999 || u.params.y < 0.5) {
        textureStore(ao_out, p, vec4<f32>(current, current_data.gba));
        textureStore(history_out, p, vec4<f32>(0.0, 0.0, 0.0, 1.0));
        return;
    }

    let uv = (vec2<f32>(gid.xy) + vec2<f32>(0.5, 0.5)) * u.screen.zw;
    let ndc = vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, depth, 1.0);
    let world = u.inv_view_proj * ndc;
    let prev_clip = u.prev_view_proj * vec4<f32>(world.xyz / world.w, 1.0);
    let prev_uv = prev_clip.xy / prev_clip.w * 0.5 + vec2<f32>(0.5, 0.5);

    var result = current;
    if (all(prev_uv >= vec2<f32>(0.0)) && all(prev_uv <= vec2<f32>(1.0))) {
        let h = textureSampleLevel(history, linear_sampler, prev_uv, 0.0);
        // Disocclusion: history belongs to the current surface only when the
        // reprojected pixel carried the same depth in the previous frame.
        if (h.a < 0.9999 && abs(h.a - depth) < max(0.0004, depth * 0.01)) {
            // Neighbourhood clamp: history from a surface that used to be at
            // this pixel would otherwise replay its silhouette on top of the
            // new geometry. Standard variance clipping removes those ghosts.
            let e = vec2<f32>(u.screen.z, u.screen.w) * 1.5;
            let a0 = textureSampleLevel(current_ao, linear_sampler, uv + vec2<f32>( e.x,  e.y), 0.0).r;
            let a1 = textureSampleLevel(current_ao, linear_sampler, uv + vec2<f32>(-e.x,  e.y), 0.0).r;
            let a2 = textureSampleLevel(current_ao, linear_sampler, uv + vec2<f32>( e.x, -e.y), 0.0).r;
            let a3 = textureSampleLevel(current_ao, linear_sampler, uv + vec2<f32>(-e.x, -e.y), 0.0).r;
            let lo = min(min(a0, a1), min(a2, a3)) - 0.12;
            let hi = max(max(a0, a1), max(a2, a3)) + 0.12;
            result = mix(current, clamp(h.r, lo, hi), clamp(u.params.x, 0.0, 0.9));
        }
    }

    // Preserve CORTAO's bent normal in GBA. Only occlusion is accumulated
    // temporally; the bent direction is copied from the current filter pass.
    textureStore(ao_out, p, vec4<f32>(result, current_data.gba));
    // rgb = accumulated AO, a = surface depth for the next frame's check.
    textureStore(history_out, p, vec4<f32>(result, 0.0, 0.0, depth));
}
