// Terrain splat shader for Overlord heightfields.
// Vertex colours carry main tile (R), foliage blend (G) and cliff tile (B).
// Tile indices are flat per triangle so UVs cannot smear one atlas tile into
// another; both tiles are sampled from the same base-diffuse atlas and mixed.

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
    @location(1) @interpolate(flat) main_index: f32,
    @location(2) @interpolate(flat) cliff_index: f32,
    @location(3) blend: f32,
    @location(4) world_pos: vec3<f32>,
};

@vertex
fn vs_terrain(model: VertexInput) -> VertexOutput {
    var out: VertexOutput;
    // Terrain vertices are baked into world space; this converts the baked
    // Z-up basis to the Y-up camera basis, same as the mesh vertex shader.
    let world_pos = vec3<f32>(model.position.x, -model.position.z, model.position.y);
    let world_norm = vec3<f32>(model.normal.x, -model.normal.z, model.normal.y);
    out.clip_position = scene.view_proj * vec4<f32>(world_pos, 1.0);
    out.world_normal = normalize(world_norm + vec3<f32>(0.0001, 0.0, 0.0));
    out.main_index = model.tex_coords.x;
    out.blend = model.tex_coords.y;
    out.cliff_index = model.tangent.x;
    out.world_pos = world_pos;
    return out;
}

fn mirror(v: f32, cell: f32) -> f32 {
    let period = 2.0 * cell;
    let wrapped = (v % period + period) % period / cell;
    return select(wrapped, 2.0 - wrapped, wrapped > 1.0);
}

fn tile_uv(world: vec2<f32>, index: f32) -> vec2<f32> {
    let tile = u32(clamp(index, 0.0, 15.0));
    let tx = f32(tile % 4u);
    let ty = f32(tile / 4u);
    let cell = 64.0;
    // Mirrored repeat keeps non-seamless source tiles continuous at cell edges.
    let u = (tx + 0.004 + mirror(world.x, cell) * 0.992) / 4.0;
    let v = (ty + 0.004 + mirror(world.y, cell) * 0.992) / 4.0;
    return vec2<f32>(u, v);
}

struct FragOut {
    @location(0) color: vec4<f32>,
    @location(1) normal: vec4<f32>,
    @location(2) ssr_color: vec4<f32>,
};

@fragment
fn fs_terrain(in: VertexOutput) -> FragOut {
    let n = normalize(in.world_normal);
    let base_uv = tile_uv(in.world_pos.xz, in.main_index);
    let cliff_uv = tile_uv(in.world_pos.xz, in.cliff_index);
    let base = textureSampleLevel(t_diffuse, s_diffuse, base_uv, 0.0).rgb;
    let cliff = textureSampleLevel(t_diffuse, s_diffuse, cliff_uv, 0.0).rgb;
    let albedo = mix(base, cliff, clamp(in.blend, 0.0, 1.0));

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
