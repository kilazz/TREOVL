// Additive billboard particles for VFX emitters.
// Group 0 binding 0 mirrors the scene uniform used by mesh.wgsl.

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

@group(0) @binding(0)
var<uniform> scene: SceneUniform;

struct ParticleInput {
    @location(0) corner: vec2<f32>,
    @location(1) center: vec3<f32>,
    @location(2) color: vec4<f32>,
    @location(3) params: vec2<f32>, // x: size, y: aspect
};

struct ParticleOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
};

@vertex
fn vs_particle(input: ParticleInput) -> ParticleOutput {
    var out: ParticleOutput;
    let clip = scene.view_proj * vec4<f32>(input.center, 1.0);
    let scale = vec2<f32>(input.params.x / max(input.params.y, 0.001), input.params.x);
    out.clip_position = clip + vec4<f32>(input.corner * scale, 0.0, 0.0);
    out.uv = input.corner;
    out.color = input.color;
    return out;
}

struct ParticleFragOut {
    @location(0) color: vec4<f32>,
    @location(1) normal: vec4<f32>,
    @location(2) ssr_color: vec4<f32>,
};

@fragment
fn fs_particle(input: ParticleOutput) -> ParticleFragOut {
    // Debug views inspect terrain/mesh buffers; additive VFX must not paint
    // over them (their yellow specks survived SolidWhite/SolidBlack).
    if scene.cascade.w > 0.5 {
        discard;
    }
    let radius = length(input.uv);
    let falloff = clamp(1.0 - radius, 0.0, 1.0);
    var o: ParticleFragOut;
    o.color = vec4<f32>(input.color.rgb * falloff, input.color.a * falloff);
    o.normal = vec4<f32>(0.5, 0.5, 1.0, o.color.a);
    o.ssr_color = vec4<f32>(0.0, 0.0, 0.0, 0.0);
    return o;
}
