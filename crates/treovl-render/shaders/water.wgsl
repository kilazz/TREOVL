// Water surface: animated ripples, fresnel and a sun highlight.
//
// Level water is drawn by the blended pass after the opaque geometry with
// this shader instead of the generic mesh one. The ripple normal is two
// crossing wave trains over the world position, advanced by the scene clock
// (the viewport advances it on every redrawn frame).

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
    // x: seconds since the viewport started redrawing.
    time: vec4<f32>,
};

@group(0) @binding(0)
var<uniform> scene: SceneUniform;

@group(1) @binding(0)
var t_diffuse: texture_2d<f32>;
@group(1) @binding(1)
var s_diffuse: sampler;

struct VertexInput {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) tangent: vec4<f32>,
    @location(3) tex_coords: vec2<f32>,
    @location(4) joints: vec4<u32>,
    @location(5) weights: vec4<f32>,
};

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) tex_coords: vec2<f32>,
};

@vertex
fn vs_water(model: VertexInput) -> VertexOutput {
    var out: VertexOutput;
    // Same Z-up to Y-up basis as the mesh shader.
    let world_pos = vec3<f32>(model.position.x, -model.position.z, model.position.y);
    let world_normal = vec3<f32>(model.normal.x, -model.normal.z, model.normal.y);
    out.clip_position = scene.view_proj * vec4<f32>(world_pos, 1.0);
    out.world_pos = world_pos;
    out.normal = normalize(world_normal + vec3<f32>(0.0, 1e-4, 0.0));
    out.tex_coords = model.tex_coords;
    return out;
}

struct WaterFrag {
    @location(0) color: vec4<f32>,
    @location(1) normal: vec4<f32>,
    @location(2) ssr_color: vec4<f32>,
};

@fragment
fn fs_water(in: VertexOutput) -> WaterFrag {
    let clock = scene.time.x;
    let p = in.world_pos.xz;
    // Two crossing wave trains; their gradient tilts the surface normal.
    let dx = cos(p.x * 0.9 + clock * 1.3) * 0.6
        + cos((p.x + p.y) * 0.55 + clock * 0.8) * 0.5;
    let dz = cos(p.y * 1.1 - clock * 1.1) * 0.6
        + cos((p.x + p.y) * 0.55 + clock * 0.8) * 0.5;
    let normal = normalize(vec3<f32>(-dx * 0.10, 1.0, -dz * 0.10));

    let view_dir = normalize(scene.camera_pos.xyz - in.world_pos);
    let sun = normalize(scene.light0_dir.xyz);
    let ndl = max(dot(normal, sun), 0.0);
    let half_vec = normalize(sun + view_dir);
    let specular = pow(max(dot(normal, half_vec), 0.0), 64.0) * 0.9;
    let fresnel = pow(1.0 - max(dot(normal, view_dir), 0.0), 3.0);

    let base = textureSample(t_diffuse, s_diffuse, in.tex_coords);
    var colour = base.rgb * (scene.ambient.rgb + ndl * scene.light0_color.rgb);
    colour += scene.light0_color.rgb * specular;
    colour += scene.light1_color.rgb * max(dot(normal, normalize(scene.light1_dir.xyz)), 0.0) * 0.2;
    let alpha = clamp(base.a + fresnel * 0.35, 0.05, 1.0);

    var out: WaterFrag;
    var surface = vec4<f32>(colour, alpha);
    if (scene.fog_params.y > 0.5) {
        let distance = length(scene.camera_pos.xyz - in.world_pos);
        let fog = clamp(
            (distance - scene.fog.w) / max(scene.fog_params.x - scene.fog.w, 1e-3),
            0.0,
            1.0
        );
        surface = vec4<f32>(mix(surface.rgb, scene.fog.rgb, fog), surface.a);
    }
    out.color = surface;
    // Alpha carries the surface transparency for the weighted-OIT pass.
    out.normal = vec4<f32>(normal * 0.5 + vec3<f32>(0.5), surface.a);
    out.ssr_color = vec4<f32>(colour, 1.0);
    return out;
}
