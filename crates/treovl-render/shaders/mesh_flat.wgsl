// Untextured mesh pipeline: no group(1) bind group and no shadow samples.
// Used for level parts whose source chunk has no texture.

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
};

@vertex
fn vs_main(model: VertexInput) -> VertexOutput {
    var out: VertexOutput;
    var world_pos = vec3<f32>(model.position.x, -model.position.z, model.position.y);
    var world_norm = vec3<f32>(model.normal.x, -model.normal.z, model.normal.y);
    let weight_sum = model.weights.x + model.weights.y + model.weights.z + model.weights.w;
    if (scene.params.y > 0.5 && weight_sum > 0.001) {
        let j_x = min(model.joints.x, 255u);
        let j_y = min(model.joints.y, 255u);
        let j_z = min(model.joints.z, 255u);
        let j_w = min(model.joints.w, 255u);
        let bone_m = model.weights.x * bones.matrices[j_x]
                   + model.weights.y * bones.matrices[j_y]
                   + model.weights.z * bones.matrices[j_z]
                   + model.weights.w * bones.matrices[j_w];
        world_pos = (bone_m * vec4<f32>(world_pos, 1.0)).xyz;
        world_norm = (bone_m * vec4<f32>(world_norm, 0.0)).xyz;
    }
    out.clip_position = scene.view_proj * vec4<f32>(world_pos, 1.0);
    out.world_normal = normalize(world_norm + vec3<f32>(0.0001, 0.0, 0.0));
    return out;
}

@fragment
fn fs_flat(in: VertexOutput) -> @location(0) vec4<f32> {
    let n = normalize(in.world_normal);
    let light = clamp(dot(n, normalize(vec3<f32>(0.35, 0.8, 0.45))) * 0.55 + 0.45, 0.0, 1.0);
    let base = vec3<f32>(0.68, 0.72, 0.78) * light * scene.extras.x;
    return vec4<f32>(base, 1.0);
}
