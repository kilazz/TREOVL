// Screen-Space Screen-Space Reflections (SSSR), ported from AMD FFX SSSR v1.0.
// Copyright (c) 2021 Advanced Micro Devices, Inc. All rights reserved.
// Licensed under the MIT License. Adapted to WGSL and simplified where WGSL has
// no direct HLSL equivalent (WaveActiveCountBits occupancy heuristic removed).

const FFX_SSSR_FLOAT_MAX: f32 = 3.402823466e+38;
const MIP_COUNT: i32 = 6;

struct SsrUniform {
    inv_view_proj: mat4x4<f32>,
    view_proj: mat4x4<f32>,
    prev_view_proj: mat4x4<f32>,
    camera_pos: vec4<f32>,
    screen: vec4<f32>,   // xy = size, zw = 1/size
    params: vec4<f32>,   // x = max steps, y = surface thickness, z = split, w = temporal blend
};

// ---- Pass 0: source depth -> pyramid mip 0 -------------------------------
@group(0) @binding(0) var<uniform> u0: SsrUniform;
@group(0) @binding(1) var src_depth: texture_depth_2d;
@group(0) @binding(2) var dst_mip0: texture_storage_2d<r32float, write>;

@compute @workgroup_size(8, 8)
fn cs_pyramid0(@builtin(global_invocation_id) gid: vec3<u32>) {
    let p = vec2<i32>(gid.xy);
    if (any(gid.xy >= vec2<u32>(u0.screen.xy))) { return; }
    let d = textureLoad(src_depth, p, 0);
    textureStore(dst_mip0, p, vec4<f32>(d, 0.0, 0.0, 0.0));
}

// ---- Pass 1: downsample one mip ------------------------------------------
@group(0) @binding(0) var<uniform> u1: SsrUniform;
@group(0) @binding(1) var src_mip: texture_2d<f32>;
@group(0) @binding(2) var dst_mip: texture_storage_2d<r32float, write>;

@compute @workgroup_size(8, 8)
fn cs_pyramid(@builtin(global_invocation_id) gid: vec3<u32>) {
    let size = textureDimensions(src_mip);
    if (any(gid.xy >= size)) { return; }
    let p = vec2<i32>(gid.xy * 2u);
    let a = textureLoad(src_mip, p, 0).r;
    let b = textureLoad(src_mip, p + vec2<i32>(1, 0), 0).r;
    let c = textureLoad(src_mip, p + vec2<i32>(0, 1), 0).r;
    let d = textureLoad(src_mip, p + vec2<i32>(1, 1), 0).r;
    textureStore(dst_mip, vec2<i32>(gid.xy), vec4<f32>(min(min(a, b), min(c, d)), 0.0, 0.0, 0.0));
}

// ---- Pass 2: hierarchical raymarch ---------------------------------------
@group(0) @binding(0) var<uniform> u: SsrUniform;
@group(0) @binding(1) var depth_pyramid: texture_2d<f32>;
@group(0) @binding(2) var normal_tex: texture_2d<f32>;
@group(0) @binding(3) var hit_out: texture_storage_2d<rgba16float, write>;

fn load_depth(coords: vec2<i32>, mip: i32) -> f32 {
    return textureLoad(depth_pyramid, coords, mip).r;
}

fn screen_to_view(uv: vec2<f32>, depth: f32) -> vec3<f32> {
    let ndc = vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, depth, 1.0);
    let p = u.inv_view_proj * ndc;
    return p.xyz / p.w;
}

fn initial_advance_ray(
    origin: vec3<f32>, direction: vec3<f32>, inv_direction: vec3<f32>,
    mip_res: vec2<f32>, mip_res_inv: vec2<f32>, floor_offset: vec2<f32>,
    uv_offset: vec2<f32>, position_inout: ptr<function, vec3<f32>>,
    current_t_inout: ptr<function, f32>,
) {
    let mip_pos = mip_res * origin.xy;
    let xy_plane = floor(mip_pos) + floor_offset;
    let plane_uv = xy_plane * mip_res_inv + uv_offset;
    let t = (plane_uv - origin.xy) * inv_direction.xy;
    *current_t_inout = min(t.x, t.y);
    *position_inout = origin + *current_t_inout * direction;
}

fn advance_ray(
    origin: vec3<f32>, direction: vec3<f32>, inv_direction: vec3<f32>,
    mip_pos: vec2<f32>, mip_res_inv: vec2<f32>, floor_offset: vec2<f32>,
    uv_offset: vec2<f32>, surface_z: f32,
    position_inout: ptr<function, vec3<f32>>, current_t_inout: ptr<function, f32>,
) -> bool {
    let xy_plane = floor(mip_pos) + floor_offset;
    let plane_uv = xy_plane * mip_res_inv + uv_offset;
    var t = vec3<f32>(plane_uv, surface_z) * inv_direction - origin * inv_direction;
    // Shooting out of the depth buffer: ignore the z plane.
    t.z = select(t.z, FFX_SSSR_FLOAT_MAX, direction.z <= 0.0);
    let t_min = min(min(t.x, t.y), t.z);
    let above_surface = surface_z > position_inout.z;
    let skipped_tile = bitcast<u32>(t_min) != bitcast<u32>(t.z) && above_surface;
    if (above_surface) { *current_t_inout = t_min; }
    *position_inout = origin + *current_t_inout * direction;
    return skipped_tile;
}

fn validate_hit(
    hit: vec3<f32>, uv: vec2<f32>, world_ray_dir: vec3<f32>, source_normal: vec3<f32>,
) -> f32 {
    if (any(hit.xy < vec2<f32>(0.0)) || any(hit.xy > vec2<f32>(1.0))) { return 0.0; }
    let manhattan = abs(hit.xy - uv);
    if (all(manhattan < 2.0 * u.screen.zw)) { return 0.0; }

    // Validate against FULL-RESOLUTION depth. Mip 1 is a min-filter of a 2x2
    // tile, so a coarse hit can pass validation over an entire tile and shows
    // up as a rectangular patch of false reflection.
    let texel = vec2<i32>(hit.xy * u.screen.xy);
    let surface_z = load_depth(texel, 0);
    if (surface_z >= 0.9999) { return 0.0; }

    let n = normalize(textureLoad(normal_tex, texel, 0).xyz * 2.0 - 1.0);
    if (dot(n, world_ray_dir) > 0.0) { return 0.0; }

    let surface_view = screen_to_view(uv, load_depth(vec2<i32>(uv * u.screen.xy), 0));
    let hit_view = screen_to_view(hit.xy, surface_z);
    let distance = length(surface_view - hit_view);
    if (distance < u.params.y * 0.01) { return 0.0; }

    // Self-hit rejection. Confidence grows as the hit gets closer, so a ray
    // that lands back on its own surface produces the brightest speck. A
    // curved surface cannot reflect itself at close range, so reject hits
    // whose normal is nearly parallel to the source normal.
    if (dot(n, source_normal) > 0.94 && distance < u.params.y * 0.5) {
        return 0.0;
    }

    let fov = 0.05 * vec2<f32>(u.screen.y / u.screen.x, 1.0);
    let border = smoothstep(vec2<f32>(0.0), fov, hit.xy) *
                 (vec2<f32>(1.0) - smoothstep(vec2<f32>(1.0) - fov, vec2<f32>(1.0), hit.xy));
    var confidence = 1.0 - smoothstep(0.0, u.params.y, distance);
    confidence *= confidence;
    return border.x * border.y * confidence;
}

@compute @workgroup_size(8, 8)
fn cs_raymarch(@builtin(global_invocation_id) gid: vec3<u32>) {
    if (any(gid.xy >= vec2<u32>(u.screen.xy))) { return; }
    let uv = (vec2<f32>(gid.xy) + 0.5) * u.screen.zw;
    let depth = load_depth(vec2<i32>(gid.xy), 0);
    if (depth >= 0.9999) {
        textureStore(hit_out, vec2<i32>(gid.xy), vec4<f32>(0.0));
        return;
    }

    let world_pos = screen_to_view(uv, depth);
    let V = normalize(world_pos - u.camera_pos.xyz);
    let N = normalize(textureLoad(normal_tex, vec2<i32>(gid.xy), 0).xyz * 2.0 - 1.0);
    let R = reflect(V, N);
    let reflected_point = world_pos + R * 2.0;
    let clip = u.view_proj * vec4<f32>(reflected_point, 1.0);
    let target_uv = clip.xy / clip.w * 0.5 + 0.5;
    var direction = vec3<f32>(target_uv - uv, 0.0);
    direction.z = 0.0;

    let inv_direction = vec3<f32>(
        select(FFX_SSSR_FLOAT_MAX, 1.0 / direction.x, abs(direction.x) > 1e-6),
        select(FFX_SSSR_FLOAT_MAX, 1.0 / direction.y, abs(direction.y) > 1e-6),
        FFX_SSSR_FLOAT_MAX,
    );

    // Traverse at mip 0 only. Every pyramid level snaps the hit to its tile
    // boundary (32x32 at mip 5, 4x4 at mip 2, 1x1 at mip 0); anything coarser
    // leaves a visible square grid in the hit confidence. The depth pyramid is
    // still built for CORTAO, but SSR uses a plain per-pixel march here.
    let mip_res = u.screen.xy;
    let mip_res_inv = u.screen.zw;
    let uv_offset = 0.005 * u.screen.zw *
                    select(vec2<f32>(1.0), vec2<f32>(-1.0), direction.xy < vec2<f32>(0.0));
    let floor_offset = select(vec2<f32>(1.0), vec2<f32>(0.0), direction.xy < vec2<f32>(0.0));

    let origin = vec3<f32>(uv, depth);
    var position = origin;
    var current_t = 0.0;
    initial_advance_ray(origin, direction, inv_direction, mip_res, mip_res_inv,
                        floor_offset, uv_offset, &position, &current_t);

    var i = 0;
    while (i < i32(u.params.x)) {
        let mip_pos = mip_res * position.xy;
        if (any(position.xy < vec2<f32>(0.0)) || any(position.xy > vec2<f32>(1.0))) {
            break;
        }
        let surface_z = load_depth(vec2<i32>(mip_pos), 0);
        _ = advance_ray(origin, direction, inv_direction, mip_pos, mip_res_inv,
                            floor_offset, uv_offset, surface_z, &position, &current_t);
        i += 1;
    }
    // Snap the hit to a full-resolution pixel centre so tile quantisation
    // cannot leak into the resolve sample position.
    let hit_xy = (floor(position.xy * u.screen.xy) + vec2<f32>(0.5)) * u.screen.zw;
    let hit = vec3<f32>(hit_xy, position.z);
    let confidence = validate_hit(hit, uv, R, N);
    textureStore(hit_out, vec2<i32>(gid.xy), vec4<f32>(hit.xy, hit.z, confidence));
}

// ---- Pass 3: resolve reflection color ------------------------------------
@group(0) @binding(0) var<uniform> u3: SsrUniform;
@group(0) @binding(1) var scene_color: texture_2d<f32>;
@group(0) @binding(2) var hit_tex: texture_2d<f32>;
@group(0) @binding(3) var reflection_out: texture_storage_2d<rgba16float, write>;
@group(0) @binding(4) var linear_sampler: sampler;
@group(0) @binding(5) var history_tex: texture_2d<f32>;
@group(0) @binding(6) var resolve_depth: texture_2d<f32>;
// Next frame's history. Alpha stores the *surface depth* (1.0 = no hit), not
// the reflection confidence, so disocclusions can be detected reliably.
@group(0) @binding(7) var history_out: texture_storage_2d<rgba16float, write>;

@compute @workgroup_size(8, 8)
fn cs_resolve(@builtin(global_invocation_id) gid: vec3<u32>) {
    if (any(gid.xy >= vec2<u32>(u3.screen.xy))) { return; }
    let p = vec2<i32>(gid.xy);
    let hit = textureLoad(hit_tex, p, 0);
    if (hit.w < 0.001) {
        textureStore(reflection_out, p, vec4<f32>(0.0));
        textureStore(history_out, p, vec4<f32>(0.0, 0.0, 0.0, 1.0));
        return;
    }

    var color = textureSampleLevel(scene_color, linear_sampler, hit.xy, 0.0).rgb;

    // Reproject into the previous frame. History is screen-space, so when the
    // camera moves the sample may belong to a completely different surface.
    // Without a depth + neighbourhood test that stale colour gets smeared onto
    // the model and shows up as bands once the camera starts rotating.
    let uv = (vec2<f32>(gid.xy) + 0.5) * u3.screen.zw;
    let surface_z = textureLoad(resolve_depth, p, 0).r;
    if (surface_z < 0.9999 && u3.params.w > 0.0) {
        let ndc = vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, surface_z, 1.0);
        let world = u3.inv_view_proj * ndc;
        let prev_clip = u3.prev_view_proj * vec4<f32>(world.xyz / world.w, 1.0);
        let prev_uv = prev_clip.xy / prev_clip.w * 0.5 + 0.5;
        if (all(prev_uv >= vec2<f32>(0.0)) && all(prev_uv <= vec2<f32>(1.0))) {
            let history = textureSampleLevel(history_tex, linear_sampler, prev_uv, 0.0);
            let same_surface = history.a < 0.9999 &&
                abs(history.a - surface_z) < max(0.0004, surface_z * 0.01);
            if (same_surface) {
                // Variance clip: a valid-looking depth is not sufficient near
                // silhouettes, so also reject colours outside the current
                // pixel's small neighbourhood (standard temporal AA practice).
                let e = vec2<f32>(u3.screen.z, u3.screen.w) * 1.5;
                let c0 = textureSampleLevel(scene_color, linear_sampler, uv + vec2<f32>( e.x,  e.y), 0.0).rgb;
                let c1 = textureSampleLevel(scene_color, linear_sampler, uv + vec2<f32>(-e.x,  e.y), 0.0).rgb;
                let c2 = textureSampleLevel(scene_color, linear_sampler, uv + vec2<f32>( e.x, -e.y), 0.0).rgb;
                let c3 = textureSampleLevel(scene_color, linear_sampler, uv + vec2<f32>(-e.x, -e.y), 0.0).rgb;
                let lo = min(min(c0, c1), min(c2, c3)) - vec3<f32>(0.04);
                let hi = max(max(c0, c1), max(c2, c3)) + vec3<f32>(0.04);
                color = mix(color, clamp(history.rgb, lo, hi), clamp(u3.params.w, 0.0, 0.95));
            }
        }
    }

    // Alpha for the mesh shader stays the hit confidence.
    textureStore(reflection_out, p, vec4<f32>(color * hit.w, hit.w));
    // Separate history target: alpha = surface depth for the next frame.
    textureStore(history_out, p, vec4<f32>(color, select(1.0, surface_z, hit.w > 0.001)));
}
