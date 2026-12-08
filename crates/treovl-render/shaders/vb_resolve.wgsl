// Visibility-buffer material resolve.
//
// One fullscreen fragment per pixel: the ID pass wrote (instance, triangle),
// the resolve fetches that triangle's three vertices, reconstructs the
// perspective-correct barycentrics from their clip positions and shades the
// pixel exactly once - no overdraw, no helper-lane cost.
enable wgpu_binding_array;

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
};

@group(0) @binding(0)
var<uniform> scene: SceneUniform;

struct BonesUniform {
    matrices: array<mat4x4<f32>, 256>,
};

@group(0) @binding(1)
var<uniform> bones: BonesUniform;

@group(1) @binding(0)
var t_diffuse: binding_array<texture_2d<f32>>;
@group(1) @binding(1)
var s_diffuse: sampler;
@group(1) @binding(2)
var t_normal: binding_array<texture_2d<f32>>;
@group(1) @binding(3)
var s_normal: sampler;

@group(2) @binding(0)
var id_map: texture_2d<u32>;
@group(2) @binding(1)
var<storage, read> vertices: array<u32>;
@group(2) @binding(2)
var<storage, read> indices: array<u32>;
// Per instance: x material slot, y cutout flag.
@group(2) @binding(3)
var<storage, read> draws: array<vec4<u32>>;
// Four matrix columns per instance.
@group(2) @binding(4)
var<storage, read> instances: array<vec4<f32>>;

// Same shadow and AO resources as the forward mesh shader.
@group(3) @binding(0)
var shadow_map: texture_depth_2d;
@group(3) @binding(1)
var shadow_sampler: sampler_comparison;
@group(3) @binding(5)
var shadow_map_far: texture_depth_2d;
@group(3) @binding(2)
var ao_map: texture_2d<f32>;
@group(3) @binding(3)
var env_map: texture_2d_array<f32>;
@group(3) @binding(4)
var env_sampler: sampler;

/// Bilinear lookup of the map's 5x8 sky grid by direction, used as the
/// environment light when no HDRI is loaded.
fn sky_lookup(direction: vec3<f32>) -> vec3<f32> {
    let elevation = clamp(direction.y, -1.0, 1.0);
    if (elevation < 0.0) {
        return scene.fog.rgb;
    }
    let t = asin(elevation) / (3.14159265359 * 0.5);
    let row = clamp(t * 4.0, 0.0, 4.0);
    let r0 = u32(floor(row));
    let r1 = min(r0 + 1u, 4u);
    let fr = row - f32(r0);
    let azimuth = atan2(direction.z, direction.x) / 6.28318530718 + 0.5;
    let sector = azimuth * 8.0;
    let s0 = u32(floor(sector)) % 8u;
    let s1 = (s0 + 1u) % 8u;
    let fs = fract(sector);
    let c00 = scene.sky[r0 * 8u + s0].rgb;
    let c10 = scene.sky[r0 * 8u + s1].rgb;
    let c01 = scene.sky[r1 * 8u + s0].rgb;
    let c11 = scene.sky[r1 * 8u + s1].rgb;
    return mix(mix(c00, c10, fs), mix(c01, c11, fs), fr);
}

/// 3x3 percentage-closer filtering for one cascade.
fn pcf_shadow(
    sm: texture_depth_2d,
    samp: sampler_comparison,
    suv: vec2<f32>,
    depth: f32,
    texel: vec2<f32>,
    bias: f32,
) -> f32 {
    var sum = 0.0;
    for (var oy: i32 = -1; oy <= 1; oy = oy + 1) {
        for (var ox: i32 = -1; ox <= 1; ox = ox + 1) {
            let coord = suv + vec2<f32>(f32(ox), f32(oy)) * texel;
            sum += textureSampleCompare(sm, samp, coord, depth - bias);
        }
    }
    return sum / 9.0;
}

// Vertex layout is 24 u32: position, normal, tangent, uv, joints, weights,
// colour (see `pipelines::Vertex`).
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
fn vertex_tangent(vertex: u32) -> vec4<f32> {
    return vec4<f32>(fword(vertex, 6u), fword(vertex, 7u), fword(vertex, 8u), fword(vertex, 9u));
}
fn vertex_uv(vertex: u32) -> vec2<f32> {
    return vec2<f32>(fword(vertex, 10u), fword(vertex, 11u));
}
fn vertex_color(vertex: u32) -> vec4<f32> {
    return vec4<f32>(fword(vertex, 20u), fword(vertex, 21u), fword(vertex, 22u), fword(vertex, 23u));
}

fn up_axis_vec(v: vec3<f32>, up_axis: u32) -> vec3<f32> {
    if (up_axis == 1u) {
        return vec3<f32>(v.x, -v.z, v.y);
    } else if (up_axis == 2u) {
        return vec3<f32>(v.x, v.z, -v.y);
    } else if (up_axis == 3u) {
        return vec3<f32>(v.x, -v.y, -v.z);
    } else if (up_axis == 4u) {
        return vec3<f32>(-v.y, v.x, v.z);
    } else if (up_axis == 5u) {
        return vec3<f32>(v.y, -v.x, v.z);
    }
    return v;
}

fn instance_matrix(instance: u32) -> mat4x4<f32> {
    return mat4x4<f32>(
        instances[instance * 4u],
        instances[instance * 4u + 1u],
        instances[instance * 4u + 2u],
        instances[instance * 4u + 3u],
    );
}

fn finalize_world(instance: u32, base: vec3<f32>, up_axis: u32) -> vec3<f32> {
    return (instance_matrix(instance) * vec4<f32>(up_axis_vec(base, up_axis), 1.0)).xyz;
}

fn finalize_dir(instance: u32, base: vec3<f32>, up_axis: u32) -> vec3<f32> {
    return (instance_matrix(instance) * vec4<f32>(up_axis_vec(base, up_axis), 0.0)).xyz;
}

/// Blended skin matrix of one vertex; identity for rigid geometry.
fn bone_matrix(vertex: u32) -> mat4x4<f32> {
    let weights = vec4<f32>(
        fword(vertex, 16u),
        fword(vertex, 17u),
        fword(vertex, 18u),
        fword(vertex, 19u),
    );
    let sum = weights.x + weights.y + weights.z + weights.w;
    if (sum <= 0.001) {
        return mat4x4<f32>(
            vec4<f32>(1.0, 0.0, 0.0, 0.0),
            vec4<f32>(0.0, 1.0, 0.0, 0.0),
            vec4<f32>(0.0, 0.0, 1.0, 0.0),
            vec4<f32>(0.0, 0.0, 0.0, 1.0),
        );
    }
    let joints = vec4<u32>(
        word(vertex, 12u),
        word(vertex, 13u),
        word(vertex, 14u),
        word(vertex, 15u),
    );
    return weights.x * bones.matrices[min(joints.x, 255u)]
        + weights.y * bones.matrices[min(joints.y, 255u)]
        + weights.z * bones.matrices[min(joints.z, 255u)]
        + weights.w * bones.matrices[min(joints.w, 255u)];
}

/// Skinned, Z-up -> Y-up position before the up-axis setting and instance.
fn vertex_base(vertex: u32) -> vec3<f32> {
    let p = vertex_pos(vertex);
    let world = vec3<f32>(p.x, -p.z, p.y);
    return (bone_matrix(vertex) * vec4<f32>(world, 1.0)).xyz;
}

fn vertex_normal_base(vertex: u32) -> vec3<f32> {
    let n = vertex_normal(vertex);
    let world = vec3<f32>(n.x, -n.z, n.y);
    return (bone_matrix(vertex) * vec4<f32>(world, 0.0)).xyz;
}

fn vertex_tangent_base(vertex: u32) -> vec4<f32> {
    let t = vertex_tangent(vertex);
    let world = vec3<f32>(t.x, -t.z, t.y);
    return vec4<f32>((bone_matrix(vertex) * vec4<f32>(world, 0.0)).xyz, t.w);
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

struct MeshFragOut {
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
fn fs_resolve(@builtin(position) frag: vec4<f32>) -> MeshFragOut {
    let pixel = vec2<i32>(frag.xy);
    let id = textureLoad(id_map, pixel, 0);
    if (id.x == 0u || id.y == 0u) {
        discard;
    }
    let instance = id.x - 1u;
    let triangle = id.y - 1u;
    if (draws[instance].z != 0u) {
        // Terrain pixels are resolved by the terrain pass.
        discard;
    }
    let v0 = indices[triangle * 3u];
    let v1 = indices[triangle * 3u + 1u];
    let v2 = indices[triangle * 3u + 2u];
    let up_axis = u32(scene.params.z);

    let w0 = finalize_world(instance, vertex_base(v0), up_axis);
    let w1 = finalize_world(instance, vertex_base(v1), up_axis);
    let w2 = finalize_world(instance, vertex_base(v2), up_axis);
    let c0 = scene.view_proj * vec4<f32>(w0, 1.0);
    let c1 = scene.view_proj * vec4<f32>(w1, 1.0);
    let c2 = scene.view_proj * vec4<f32>(w2, 1.0);
    let size = vec2<f32>(textureDimensions(id_map));
    let s0 = window_pos(c0, size);
    let s1 = window_pos(c1, size);
    let s2 = window_pos(c2, size);
    let screen_bary = barycentric(frag.xy, s0, s1, s2);
    // Perspective correct: screen barycentrics divided by clip w.
    let inv_w = vec3<f32>(1.0 / c0.w, 1.0 / c1.w, 1.0 / c2.w);
    let weighted = screen_bary * inv_w;
    let total = weighted.x + weighted.y + weighted.z;
    let lambda = weighted / max(total, 1e-9);

    let uv = vertex_uv(v0) * lambda.x + vertex_uv(v1) * lambda.y + vertex_uv(v2) * lambda.z;
    let color = vertex_color(v0) * lambda.x + vertex_color(v1) * lambda.y
        + vertex_color(v2) * lambda.z;
    let normal_raw = vertex_normal_base(v0) * lambda.x + vertex_normal_base(v1) * lambda.y
        + vertex_normal_base(v2) * lambda.z;
    let tangent_raw = vertex_tangent_base(v0) * lambda.x + vertex_tangent_base(v1) * lambda.y
        + vertex_tangent_base(v2) * lambda.z;

    let draw = draws[instance];
    let slot = draw.x;
    let cutout = (draw.y & 1u) != 0u;

    let tex_color = textureSample(t_diffuse[slot], s_diffuse, uv) * color;
    if (cutout && tex_color.a < 0.5) {
        discard;
    }
    // Unlit mode: the texel is shown as authored.
    if (u32(scene.params.x) == 2u) {
        var unlit: MeshFragOut;
        unlit.color = vec4<f32>(tex_color.rgb * scene.extras.x, tex_color.a);
        unlit.normal = vec4<f32>(vec3<f32>(0.5, 0.5, 1.0), 1.0);
        unlit.ssr_color = unlit.color;
        return unlit;
    }

    let world_pos = w0 * lambda.x + w1 * lambda.y + w2 * lambda.z;

    // Visibility-buffer inspection modes, shared with the terrain resolve:
    // 20 triangle/instance ID, 21 barycentrics, 22 UV, 23 lightmap UV,
    // 24 world position, 25 material slot. Return before shading so a bad
    // interpolated input cannot be hidden by the lighting.
    let debug_id = u32(scene.cascade.w);
    if (debug_id >= 20u && debug_id <= 25u) {
        var colour = vec3<f32>(0.0);
        if (debug_id == 20u) {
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
            colour = vec3<f32>(
                fract(world_pos.xz / vec2<f32>(512.0)),
                0.0,
            );
        } else if (debug_id == 24u) {
            colour = fract(world_pos * 0.05);
        } else {
            colour = vec3<f32>(
                f32(slot & 255u),
                f32((slot >> 8u) & 255u),
                f32((slot >> 16u) & 255u),
            ) / 255.0;
        }
        var dbg: MeshFragOut;
        dbg.color = vec4<f32>(colour, 1.0);
        dbg.normal = vec4<f32>(0.5, 0.5, 1.0, 1.0);
        dbg.ssr_color = dbg.color;
        return dbg;
    }

    let N = normalize(finalize_dir(instance, normal_raw, up_axis));
    let T_raw = normalize(finalize_dir(instance, tangent_raw.xyz, up_axis));
    let T = normalize(T_raw - dot(T_raw, N) * N);
    let B = cross(N, T) * tangent_raw.w;
    let TBN = mat3x3<f32>(T, B, N);
    let local_normal = normalize(
        textureSample(t_normal[slot], s_normal, uv).rgb * 2.0 - vec3<f32>(1.0)
    );
    let norm = normalize(TBN * local_normal);

    // Ambient occlusion from the same CORTAO buffer the forward path reads.
    let ao_dims = vec2<f32>(textureDimensions(ao_map));
    let ao_px = vec2<i32>(clamp(frag.xy, vec2<f32>(0.0), ao_dims - vec2<f32>(1.0)));
    let ao_data = textureLoad(ao_map, ao_px, 0);
    let ao_raw = select(1.0, clamp(ao_data.r, 0.0, 1.0), scene.flags.y > 0.5);
    let ao = mix(1.0, ao_raw, 0.65) * 0.5 + 0.5;

    let key_dir = normalize(scene.light0_dir.xyz);
    let fill_dir = normalize(scene.light1_dir.xyz);
    let key_diff = max(dot(norm, key_dir), 0.0) * 0.85;
    let fill = max(dot(norm, fill_dir), 0.0);

    // Key-light shadow, two cascades, same maths as the forward shader.
    var key_shadow = 1.0;
    if (scene.flags.x > 0.5) {
        let light_dir = normalize(vec3<f32>(scene.flags.z, scene.flags.w, scene.extras.z));
        let ndl = max(dot(norm, light_dir), 0.0);
        let offset_pos = world_pos + norm * scene.extras.w * 2.0 * (1.0 - ndl);
        // The fragment position's w is 1/clip-w.
        let view_depth = 1.0 / max(frag.w, 1e-6);
        let use_far = view_depth > scene.cascade.x;
        var light_mat = scene.light_view_proj;
        if (use_far) {
            light_mat = scene.far_light_view_proj;
        }
        let lp = (light_mat * vec4<f32>(offset_pos, 1.0)).xyz;
        let suv = vec2<f32>(lp.x * 0.5 + 0.5, 0.5 - lp.y * 0.5);
        let shadow_depth = lp.z;
        let texel = 1.0 / vec2<f32>(textureDimensions(shadow_map));
        let bias = max(0.0008 * (1.0 - ndl), 0.00015);
        if (suv.x >= 0.0 && suv.x <= 1.0 && suv.y >= 0.0 && suv.y <= 1.0
            && shadow_depth > 0.0 && shadow_depth < 1.0) {
            if (use_far) {
                key_shadow = pcf_shadow(
                    shadow_map_far, shadow_sampler, suv, shadow_depth, texel, bias
                );
            } else {
                key_shadow = pcf_shadow(
                    shadow_map, shadow_sampler, suv, shadow_depth, texel, bias
                );
            }
        }
    }
    let shadowed_key = key_diff * mix(0.18, 1.0, key_shadow);

    // Environment lighting: for dark level geometry this is the dominant
    // term, so the resolve must match the forward shader here.
    let refl = reflect(normalize(world_pos - scene.camera_pos.xyz), norm);
    var env_sample = vec3<f32>(0.0);
    if (scene.camera_pos.w > 0.5) {
        let a = abs(refl);
        let is_x = a.x >= a.y && a.x >= a.z;
        let is_y = a.y >= a.z && !is_x;
        var face = 0.0;
        var sc = vec2<f32>(0.0);
        if (is_x) {
            face = select(1.0, 0.0, refl.x >= 0.0);
            sc = vec2<f32>(-refl.z, refl.y) / a.x;
        } else if (is_y) {
            face = select(3.0, 2.0, refl.y >= 0.0);
            sc = vec2<f32>(refl.x, refl.z) / a.y;
        } else {
            face = select(5.0, 4.0, refl.z >= 0.0);
            sc = vec2<f32>(refl.x, -refl.y) / a.z;
        }
        env_sample = textureSampleLevel(
            env_map, env_sampler, sc * 0.5 + vec2<f32>(0.5), u32(face), 0.0
        ).rgb;
    } else {
        let env_uv = vec2<f32>(
            atan2(refl.z, refl.x) / 6.28318530718 + 0.5,
            acos(clamp(refl.y, -1.0, 1.0)) / 3.14159265359
        );
        env_sample = textureSampleLevel(env_map, env_sampler, env_uv, 0u, 0.0).rgb;
    }
    let env_base = env_sample * select(0.75, 1.25, u32(scene.params.x) == 3u);
    var sky_light = vec3<f32>(0.0);
    if (scene.fog_params.z > 0.5) {
        sky_light = sky_lookup(refl) * 0.45;
    }

    var light = scene.ambient.rgb * ao
        + scene.light0_color.rgb * shadowed_key
        + scene.light1_color.rgb * fill * 0.5
        + env_base
        + sky_light;
    for (var i = 0u; i < u32(scene.point_meta.x); i = i + 1u) {
        let delta = scene.point_positions[i].xyz - world_pos;
        let dist = length(delta);
        let radius = max(scene.point_positions[i].w, 0.5);
        let attenuation = 1.0 / (1.0 + (dist / radius) * (dist / radius));
        let ndl = max(dot(norm, delta / max(dist, 1e-4)), 0.0);
        light += scene.point_colors[i].rgb * scene.point_colors[i].a * ndl * attenuation;
    }

    var shaded = tex_color.rgb * light * scene.extras.x;
    if (scene.fog_params.y > 0.5) {
        let fog_dist = length(scene.camera_pos.xyz - world_pos);
        let fog_t = clamp(
            (fog_dist - scene.fog.w) / max(scene.fog_params.x - scene.fog.w, 1e-3),
            0.0,
            1.0
        );
        shaded = mix(shaded, scene.fog.rgb, fog_t);
    }

    var out: MeshFragOut;
    out.color = vec4<f32>(shaded, tex_color.a);
    out.normal = vec4<f32>(norm * 0.5 + vec3<f32>(0.5), 1.0);
    out.ssr_color = vec4<f32>(shaded, 1.0);
    return out;
}
