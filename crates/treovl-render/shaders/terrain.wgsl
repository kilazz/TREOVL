// Terrain shader for Overlord heightfields. The tile lookup is baked into the
// diffuse texture per grid cell, so this shader only needs an ordinary UV and
// studio lighting; there are no per-triangle flat indices that could leave
// triangular seams at material borders.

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
};

struct BonesUniform {
    matrices: array<mat4x4<f32>, 256>,
};

@group(0) @binding(0)
var<uniform> scene: SceneUniform;
@group(0) @binding(1)
var<uniform> bones: BonesUniform;

@group(1) @binding(0)
var t_diffuse: texture_2d<f32>;
@group(1) @binding(1)
var s_diffuse: sampler;

struct VertexInput {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) tangent: vec4<f32>,
    @location(3) tex_coords: vec2<f32>,
    @location(4) @interpolate(flat) joints: vec4<u32>,
    @location(5) weights: vec4<f32>,
};

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) world_normal: vec3<f32>,
    @location(1) tex_coords: vec2<f32>,
};

@vertex
fn vs_terrain(model: VertexInput) -> VertexOutput {
    var out: VertexOutput;
    // Terrain vertices are baked into world space; convert the baked Z-up
    // basis to the Y-up camera basis, same as the mesh vertex shader.
    let world_pos = vec3<f32>(model.position.x, -model.position.z, model.position.y);
    let world_norm = vec3<f32>(model.normal.x, -model.normal.z, model.normal.y);
    out.clip_position = scene.view_proj * vec4<f32>(world_pos, 1.0);
    out.world_normal = normalize(world_norm + vec3<f32>(0.0001, 0.0, 0.0));
    out.tex_coords = model.tex_coords;
    return out;
}

struct FragOut {
    @location(0) color: vec4<f32>,
    @location(1) normal: vec4<f32>,
    @location(2) ssr_color: vec4<f32>,
};

@fragment
fn fs_terrain(in: VertexOutput) -> FragOut {
    let n = normalize(in.world_normal);
    let albedo = textureSampleLevel(t_diffuse, s_diffuse, in.tex_coords, 0.0).rgb;
    let key = max(dot(n, normalize(vec3<f32>(0.5, 0.85, 0.65))), 0.0);
    let fill = max(dot(n, normalize(vec3<f32>(-0.6, 0.35, -0.5))), 0.0);
    let light = 0.55 + 0.55 * key + 0.2 * fill;
    let shaded = albedo * light * scene.extras.x;

    var out: FragOut;
    out.color = vec4<f32>(shaded, 1.0);
    out.normal = vec4<f32>(n * 0.5 + vec3<f32>(0.5), 1.0);
    out.ssr_color = vec4<f32>(shaded, 1.0);
    return out;
}
