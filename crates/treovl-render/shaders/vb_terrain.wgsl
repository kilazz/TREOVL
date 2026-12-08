// Visibility-buffer resolve for the terrain.
//
// Runs after the mesh resolve as a second fullscreen pass, only for IDs whose
// draw is a terrain: the shading body is the terrain shader's (atlas cells,
// soil/cliff masks, projected lightmap, point lights, fog), fed by the
// interpolated attributes of the ID's triangle instead of a rasterizer.

struct SceneUniform {
    view_proj: mat4x4<f32>,
    params: vec4<f32>,
    extras: vec4<f32>,
    light_view_proj: mat4x4<f32>,
    far_light_view_proj: mat4x4<f32>,
    flags: vec4<f32>,
    cascade: vec4<f32>,
    camera_pos: vec4<f32>,
    point_meta: vec4<f32>,
    point_positions: array<vec4<f32>, 8>,
    point_colors: array<vec4<f32>, 8>,
    inv_view_proj: mat4x4<f32>,
    lightmap_uv: vec4<f32>,
    lightmap_extra: vec4<f32>,
    mask_debug0: vec4<f32>,
    mask_debug1: vec4<f32>,
    tile_debug0: vec4<f32>,
    tile_debug1: vec4<f32>,
    light0_dir: vec4<f32>,
    light0_color: vec4<f32>,
    light1_dir: vec4<f32>,
    light1_color: vec4<f32>,
    ambient: vec4<f32>,
    fog: vec4<f32>,
    fog_params: vec4<f32>,
    sky: array<vec4<f32>, 40>,
    sun: vec4<f32>,
    time: vec4<f32>,
    terrain_grid: vec4<f32>,
};

@group(0) @binding(0)
var<uniform> scene: SceneUniform;

@group(1) @binding(0)
var id_map: texture_2d<u32>;
@group(1) @binding(1)
var<storage, read> vertices: array<u32>;
@group(1) @binding(2)
var<storage, read> indices: array<u32>;
// Per instance: x material slot, y cutout flag, z is-terrain flag.
@group(1) @binding(3)
var<storage, read> draws: array<vec4<u32>>;
// One-shot numeric debug written at the centre pixel.
@group(1) @binding(5)
var<storage, read_write> debug_out: array<atomic<u32>>;
// Expanded ID positions (three f32 per index-order vertex).
@group(1) @binding(6)
var<storage, read> id_positions: array<f32>;
@group(1) @binding(4)
var<storage, read> instances: array<vec4<f32>>;

@group(2) @binding(0)
var t_diffuse: texture_2d<f32>;
@group(2) @binding(1)
var s_diffuse: sampler;
@group(2) @binding(2)
var t_normal: texture_2d<f32>;
@group(2) @binding(3)
var s_normal: sampler;
// Atlas of the terrain texture set, bound in place of the unused mask slot.
@group(2) @binding(4)
var t_atlas: texture_2d<f32>;

@group(3) @binding(0)
var t_lightmap: texture_2d<f32>;
@group(3) @binding(1)
var s_lightmap: sampler;
@group(3) @binding(2)
var<storage, read> tile_debug: array<u32>;
@group(3) @binding(3)
var t_side: texture_2d<f32>;

const VERTEX_WORDS: u32 = 24u;

fn word(vertex: u32, offset: u32) -> u32 {
    return vertices[vertex * VERTEX_WORDS + offset];
}
fn fword(vertex: u32, offset: u32) -> f32 {
    return bitcast<f32>(word(vertex, offset));
}
fn vertex_pos(vertex: u32) -> vec3<f32> {
    return vec3<f32>(fword(vertex, 0u), fword(vertex, 1u), fword(vertex, 2u));
}
fn vertex_normal(vertex: u32) -> vec3<f32> {
    return vec3<f32>(fword(vertex, 3u), fword(vertex, 4u), fword(vertex, 5u));
}
fn vertex_uv(vertex: u32) -> vec2<f32> {
    return vec2<f32>(fword(vertex, 10u), fword(vertex, 11u));
}
fn vertex_cell(vertex: u32) -> vec4<f32> {
    return vec4<f32>(fword(vertex, 16u), fword(vertex, 17u), fword(vertex, 18u), fword(vertex, 19u));
}

/// Z-up chunk position in the Y-up camera basis, before the instance matrix.
fn base_pos(vertex: u32) -> vec3<f32> {
    let p = vertex_pos(vertex);
    return vec3<f32>(p.x, -p.z, p.y);
}


fn window_pos(clip: vec4<f32>, size: vec2<f32>) -> vec2<f32> {
    let ndc = clip.xy / clip.w;
    return vec2<f32>((ndc.x * 0.5 + 0.5) * size.x, (0.5 - ndc.y * 0.5) * size.y);
}

fn barycentric(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>, c: vec2<f32>) -> vec3<f32> {
    let v0 = b - a;
    let v1 = c - a;
    let v2 = p - a;
    let den = v0.x * v1.y - v1.x * v0.y;
    if (abs(den) < 1e-9) {
        return vec3<f32>(1.0, 0.0, 0.0);
    }
    let v = (v2.x * v1.y - v1.x * v2.y) / den;
    let w = (v0.x * v2.y - v2.x * v0.y) / den;
    return vec3<f32>(1.0 - v - w, v, w);
}

// --- per-cell texture lookups (same as terrain.wgsl) ----------------------

fn cell_at(x: i32, z: i32) -> u32 {
    let w = i32(scene.terrain_grid.x);
    let h = i32(scene.terrain_grid.y);
    if (w <= 0 || h <= 0) {
        return 0u;
    }
    let cx = clamp(x, 0, w - 1);
    let cz = clamp(z, 0, h - 1);
    return tile_debug[u32(cz * w + cx)];
}

fn atlas_sample(tile: u32, local: vec2<f32>) -> vec3<f32> {
    let origin = vec2<f32>(f32(tile & 3u), f32(tile >> 2u));
    let inset = 0.004;
    let uv = clamp(local, vec2<f32>(inset), vec2<f32>(1.0 - inset));
    return textureSample(t_atlas, s_diffuse, (origin + uv) * 0.25).rgb;
}

fn ground_colour(world: vec2<f32>) -> vec3<f32> {
    let base = floor(world);
    let f = fract(world);
    let local = fract(world * 0.25);
    let c00 = atlas_sample(cell_at(i32(base.x), i32(base.y)) & 15u, local);
    let c10 = atlas_sample(cell_at(i32(base.x) + 1, i32(base.y)) & 15u, local);
    let c01 = atlas_sample(cell_at(i32(base.x), i32(base.y) + 1) & 15u, local);
    let c11 = atlas_sample(cell_at(i32(base.x) + 1, i32(base.y) + 1) & 15u, local);
    return mix(mix(c00, c10, f.x), mix(c01, c11, f.x), f.y);
}

fn cliff_colour(world: vec3<f32>, normal: vec3<f32>) -> vec3<f32> {
    let cell = cell_at(i32(floor(world.x)), i32(floor(world.z)));
    let side = (cell >> 24u) & 3u;
    let horizontal = normalize(vec2<f32>(normal.x, normal.z) + vec2<f32>(1e-4, 0.0));
    let tangent = vec2<f32>(-horizontal.y, horizontal.x);
    let span = vec2<f32>(dot(world.xz, tangent), -world.y) / 8.0;
    let uv = (vec2<f32>(f32(side % 2u), f32(side / 2u)) + fract(span)) * 0.5;
    return textureSample(t_side, s_diffuse, uv).rgb;
}

fn soil_normal(n: vec3<f32>, uv: vec2<f32>) -> vec3<f32> {
    let g = textureSample(t_normal, s_normal, uv).y;
    let t1 = vec2<f32>(g, 0.5);
    let t2 = 2.0 * (t1 - vec2<f32>(0.5));
    let t3 = sqrt(max(dot(t2, -t2) + 1.0, 0.0));
    let t4 = -2.0 * (t1.yx - vec2<f32>(0.5)) + t3 * n.xz;
    let t5 = t3 * n.y;
    return normalize(vec3<f32>(t4.x, t5, t4.y) + vec3<f32>(0.000001));
}

struct FragOut {
    @location(0) color: vec4<f32>,
    @location(1) normal: vec4<f32>,
    @location(2) ssr_color: vec4<f32>,
};

@vertex
fn vs_fullscreen(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let corners = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0),
    );
    return vec4<f32>(corners[index], 0.0, 1.0);
}

@fragment
fn fs_terrain(@builtin(position) frag: vec4<f32>) -> FragOut {
    let pixel = vec2<i32>(frag.xy);
    let id = textureLoad(id_map, pixel, 0);
    if (id.x == 0u || id.y == 0u) {
        discard;
    }
    let instance = id.x - 1u;
    let triangle = id.y - 1u;
    if (draws[instance].z == 0u) {
        discard;
    }
    let v0 = indices[triangle * 3u];
    let v1 = indices[triangle * 3u + 1u];
    let v2 = indices[triangle * 3u + 2u];

    let m = mat4x4<f32>(
        instances[instance * 4u],
        instances[instance * 4u + 1u],
        instances[instance * 4u + 2u],
        instances[instance * 4u + 3u],
    );
    // Reconstruct the triangle from the expanded ID stream - the exact
    // positions the rasterizer drew - instead of re-deriving them from the
    // vertex buffer. Any disagreement between the two buffers then cannot
    // corrupt the barycentrics.
    let e0 = vec3<f32>(id_positions[triangle * 9u], id_positions[triangle * 9u + 1u], id_positions[triangle * 9u + 2u]);
    let e1 = vec3<f32>(id_positions[triangle * 9u + 3u], id_positions[triangle * 9u + 4u], id_positions[triangle * 9u + 5u]);
    let e2 = vec3<f32>(id_positions[triangle * 9u + 6u], id_positions[triangle * 9u + 7u], id_positions[triangle * 9u + 8u]);
    // Place first, then extend with w = 1 for the projection: the instance
    // matrix carries the material slot in its fourth column's w, so feeding
    // its product (w = slot) straight into view_proj would drop the camera
    // translation from the clip w and destroy the perspective correction.
    let p0 = (m * vec4<f32>(e0, 1.0)).xyz;
    let p1 = (m * vec4<f32>(e1, 1.0)).xyz;
    let p2 = (m * vec4<f32>(e2, 1.0)).xyz;
    let c0 = scene.view_proj * vec4<f32>(p0, 1.0);
    let c1 = scene.view_proj * vec4<f32>(p1, 1.0);
    let c2 = scene.view_proj * vec4<f32>(p2, 1.0);
    let size = vec2<f32>(textureDimensions(id_map));
    let sp0 = window_pos(c0, size);
    let sp1 = window_pos(c1, size);
    let sp2 = window_pos(c2, size);
    let screen = barycentric(frag.xy, sp0, sp1, sp2);
    let inv_w = vec3<f32>(1.0 / c0.w, 1.0 / c1.w, 1.0 / c2.w);
    let weighted = screen * inv_w;
    let lambda = weighted / max(weighted.x + weighted.y + weighted.z, 1e-9);

    let uv = vertex_uv(v0) * lambda.x + vertex_uv(v1) * lambda.y + vertex_uv(v2) * lambda.z;
    let cell = vertex_cell(v0) * lambda.x + vertex_cell(v1) * lambda.y
        + vertex_cell(v2) * lambda.z;
    let normal_raw = vertex_normal(v0) * lambda.x + vertex_normal(v1) * lambda.y
        + vertex_normal(v2) * lambda.z;
    // Terrain vertices are baked in world space: the forward terrain shader
    // never applies the instance matrix (it can carry a placement scale that
    // would blow the shading coordinates up). The barycentrics still come from
    // the instance-projected clip positions above.
    let world_pos = e0 * lambda.x + e1 * lambda.y + e2 * lambda.z;

    let n = soil_normal(
        normalize(vec3<f32>(normal_raw.x, -normal_raw.z, normal_raw.y) + vec3<f32>(0.0001, 0.0, 0.0)),
        uv,
    );
    let ground = clamp(cell.w, 0.0, 1.0);
    let authored_mask = textureSampleLevel(t_lightmap, s_lightmap, uv, 0.0).r;
    let has_mask = scene.mask_debug1.z > 0.5;
    let raw_blend = select(1.0 - ground, clamp(authored_mask, 0.0, 1.0), has_mask);
    let slope = saturate(1.0 - n.y);
    let blend = raw_blend * smoothstep(0.02, 0.35, slope);
    let t0 = vec4<f32>(
        mix(ground_colour(world_pos.xz), cliff_colour(world_pos, n), blend),
        1.0,
    );

    let key_dir = normalize(scene.light0_dir.xyz);
    let fill_dir = normalize(scene.light1_dir.xyz);
    let dl0 = saturate(dot(n, key_dir)) * scene.light0_color.rgb;
    let dl1 = saturate(dot(n, fill_dir)) * scene.light1_color.rgb;

    // The lightmap is stored on the same grid as the terrain, so the world
    // position (not the raw vertex UV, which is in arbitrary units) is the
    // usable base. The editor sliders still apply on top.
    let lm_base = world_pos.xz / max(scene.terrain_grid.xy, vec2<f32>(1.0));
    let centred = lm_base - vec2<f32>(0.5);
    let angle = scene.lightmap_extra.x;
    let rotated = vec2<f32>(
        centred.x * cos(angle) - centred.y * sin(angle),
        centred.x * sin(angle) + centred.y * cos(angle),
    );
    var lm_uv = rotated * scene.lightmap_uv.xy + vec2<f32>(0.5) + scene.lightmap_uv.zw;
    let flags = u32(scene.lightmap_extra.w);
    if (flags & 1u) != 0u {
        lm_uv.y = 1.0 - lm_uv.y;
    }
    var lm = textureSampleLevel(t_lightmap, s_lightmap, lm_uv, 0.0).r;
    if (flags & 2u) != 0u {
        lm = 1.0 - lm;
    }
    let t13 = vec3<f32>(scene.lightmap_extra.z + scene.lightmap_extra.y * lm);

    // Raw probe, written by a single fragment: several can pass the depth
    // test at one pixel, and mixing their values would be meaningless.
    // Sample a 5x5 grid around the screen centre: a single centre pixel is
    // often covered by an object instead of terrain, which left the HUD at
    // zero forever. The atomic lock picks the first valid terrain sample.
    let dims = vec2<i32>(textureDimensions(id_map));
    let step = vec2<i32>(max(dims.x / 10, 1), max(dims.y / 10, 1));
    let rel = pixel - dims / 2;
    let on_grid = rel.x % step.x == 0 && rel.y % step.y == 0;
    if (on_grid && abs(rel.x) <= step.x * 2 && abs(rel.y) <= step.y * 2) {
        if (atomicCompareExchangeWeak(&debug_out[22], 0u, 1u).exchanged) {
            atomicStore(&debug_out[0], instance);
            atomicStore(&debug_out[1], triangle);
            atomicStore(&debug_out[2], v0);
            atomicStore(&debug_out[3], v1);
            atomicStore(&debug_out[4], v2);
            atomicStore(&debug_out[5], bitcast<u32>(id_positions[triangle * 9u]));
            atomicStore(&debug_out[6], bitcast<u32>(id_positions[triangle * 9u + 1u]));
            atomicStore(&debug_out[7], bitcast<u32>(id_positions[triangle * 9u + 2u]));
            atomicStore(&debug_out[8], word(v0, 0u));
            atomicStore(&debug_out[9], word(v0, 1u));
            atomicStore(&debug_out[10], word(v0, 2u));
            atomicStore(&debug_out[11], bitcast<u32>(c0.w));
            atomicStore(&debug_out[12], bitcast<u32>(c1.w));
            atomicStore(&debug_out[13], bitcast<u32>(c2.w));
            atomicStore(&debug_out[24], bitcast<u32>(sp0.x));
            atomicStore(&debug_out[25], bitcast<u32>(sp0.y));
            atomicStore(&debug_out[26], bitcast<u32>(sp1.x));
            atomicStore(&debug_out[27], bitcast<u32>(sp1.y));
            atomicStore(&debug_out[28], bitcast<u32>(sp2.x));
            atomicStore(&debug_out[29], bitcast<u32>(sp2.y));
            atomicStore(&debug_out[30], u32(pixel.x) | (u32(pixel.y) << 16u));
            atomicStore(&debug_out[31], (u32(size.x) & 0xffffu) | ((u32(size.y) & 0xffffu) << 16u));
            atomicStore(&debug_out[14], draws[instance].x);
            atomicStore(&debug_out[15], bitcast<u32>(weighted.x + weighted.y + weighted.z));
            atomicStore(&debug_out[16], bitcast<u32>(screen.x));
            atomicStore(&debug_out[17], bitcast<u32>(screen.y));
            atomicStore(&debug_out[18], bitcast<u32>(screen.z));
            atomicStore(&debug_out[19], bitcast<u32>(lambda.x));
            atomicStore(&debug_out[20], bitcast<u32>(lambda.y));
            atomicStore(&debug_out[21], bitcast<u32>(lambda.z));
        }
    }
    // Debug views share the forward terrain's Buf slots: 17 albedo, 18
    // lighting only, 19 (tile, world x, world z). 20..25 are the visibility
    // buffer's own inputs: ID, barycentrics, UV, lightmap UV, world and slot.
    let debug_id = u32(scene.cascade.w);
    if (debug_id >= 17u && debug_id <= 25u) {
        var colour = vec3<f32>(0.0);
        if (debug_id == 17u) {
            colour = t0.rgb;
        } else if (debug_id == 18u) {
            colour = vec3<f32>(t13);
        } else if (debug_id == 19u) {
            let tile = cell_at(i32(floor(world_pos.x)), i32(floor(world_pos.z))) & 15u;
            colour = vec3<f32>(
                f32(tile) / 15.0,
                fract(world_pos.x * 0.05),
                fract(world_pos.z * 0.05),
            );
        } else if (debug_id == 20u) {
            colour = vec3<f32>(
                f32(instance & 255u),
                f32(triangle & 255u),
                f32((triangle >> 8u) & 255u),
            ) / 255.0;
        } else if (debug_id == 21u) {
            colour = lambda;
        } else if (debug_id == 22u) {
            colour = vec3<f32>(fract(uv), 0.0);
        } else if (debug_id == 23u) {
            colour = vec3<f32>(lm_uv, 0.0);
        } else if (debug_id == 24u) {
            colour = fract(world_pos * 0.05);
        } else {
            colour = vec3<f32>(
                f32(draws[instance].x & 255u),
                f32((draws[instance].x >> 8u) & 255u),
                f32((draws[instance].x >> 16u) & 255u),
            ) / 255.0;
        }
        var dbg: FragOut;
        dbg.color = vec4<f32>(colour, 1.0);
        dbg.normal = vec4<f32>(0.5, 0.5, 1.0, 1.0);
        dbg.ssr_color = dbg.color;
        return dbg;
    }

    let view_dir = normalize(scene.camera_pos.xyz - world_pos);
    let half_vec = normalize(2.0 * dot(n, key_dir) * -n + key_dir);
    let spec = pow(saturate(dot(half_vec, view_dir)), 16.0) * t0.a * 0.954929650;

    var point_light = vec3<f32>(0.0);
    for (var li = 0u; li < u32(scene.point_meta.x); li = li + 1u) {
        let light = scene.point_positions[li];
        let color = scene.point_colors[li];
        let delta = light.xyz - world_pos;
        let dist = length(delta);
        let radius = max(light.w, 0.5);
        let attenuation = 1.0 / (1.0 + (dist / radius) * (dist / radius));
        let ndl = max(dot(n, delta / max(dist, 1e-4)), 0.0);
        point_light += ndl * color.rgb * color.a * attenuation;
    }

    let color_w = 0.14;
    var shaded = 4.0 * color_w * (dl0 + dl1 + t13 + vec3<f32>(spec) + point_light)
        * t0.rgb * scene.extras.x;
    if (scene.fog_params.y > 0.5) {
        let fog_dist = length(scene.camera_pos.xyz - world_pos);
        let fog_t = clamp(
            (fog_dist - scene.fog.w) / max(scene.fog_params.x - scene.fog.w, 1e-3),
            0.0,
            1.0
        );
        shaded = mix(shaded, scene.fog.rgb, fog_t);
    }

    var out: FragOut;
    out.color = vec4<f32>(shaded, 1.0);
    out.normal = vec4<f32>(n * 0.5 + vec3<f32>(0.5), 1.0);
    out.ssr_color = vec4<f32>(shaded, 1.0);
    return out;
}
