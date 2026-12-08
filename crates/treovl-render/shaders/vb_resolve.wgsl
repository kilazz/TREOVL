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

fn instance_world(instance: u32, local: vec3<f32>, up_axis: u32) -> vec3<f32> {
    let m = mat4x4<f32>(
        instances[instance * 4u],
        instances[instance * 4u + 1u],
        instances[instance * 4u + 2u],
        instances[instance * 4u + 3u],
    );
    let p = vec3<f32>(local.x, -local.z, local.y);
    return (m * vec4<f32>(up_axis_vec(p, up_axis), 1.0)).xyz;
}

fn instance_dir(instance: u32, local: vec3<f32>, up_axis: u32) -> vec3<f32> {
    let m = mat4x4<f32>(
        instances[instance * 4u],
        instances[instance * 4u + 1u],
        instances[instance * 4u + 2u],
        instances[instance * 4u + 3u],
    );
    let p = vec3<f32>(local.x, -local.z, local.y);
    return (m * vec4<f32>(up_axis_vec(p, up_axis), 0.0)).xyz;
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
    let v0 = indices[triangle * 3u];
    let v1 = indices[triangle * 3u + 1u];
    let v2 = indices[triangle * 3u + 2u];
    let up_axis = u32(scene.params.z);

    let w0 = instance_world(instance, vertex_pos(v0), up_axis);
    let w1 = instance_world(instance, vertex_pos(v1), up_axis);
    let w2 = instance_world(instance, vertex_pos(v2), up_axis);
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
    let normal_raw = vertex_normal(v0) * lambda.x + vertex_normal(v1) * lambda.y
        + vertex_normal(v2) * lambda.z;
    let tangent_raw = vertex_tangent(v0) * lambda.x + vertex_tangent(v1) * lambda.y
        + vertex_tangent(v2) * lambda.z;

    let draw = draws[instance];
    let slot = draw.x;
    let cutout = draw.y != 0u;

    let tex_color = textureSample(t_diffuse[slot], s_diffuse, uv) * color;
    if (cutout && tex_color.a < 0.5) {
        discard;
    }

    let world_pos = w0 * lambda.x + w1 * lambda.y + w2 * lambda.z;
    let N = normalize(instance_dir(instance, normal_raw, up_axis));
    let T_raw = normalize(instance_dir(instance, tangent_raw.xyz, up_axis));
    let T = normalize(T_raw - dot(T_raw, N) * N);
    let B = cross(N, T) * tangent_raw.w;
    let TBN = mat3x3<f32>(T, B, N);
    let local_normal = normalize(
        textureSample(t_normal[slot], s_normal, uv).rgb * 2.0 - vec3<f32>(1.0)
    );
    let norm = normalize(TBN * local_normal);

    let key_dir = normalize(scene.light0_dir.xyz);
    let fill_dir = normalize(scene.light1_dir.xyz);
    let key = max(dot(norm, key_dir), 0.0) * 0.85;
    let fill = max(dot(norm, fill_dir), 0.0);
    var light = scene.ambient.rgb
        + scene.light0_color.rgb * key
        + scene.light1_color.rgb * fill * 0.5;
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
