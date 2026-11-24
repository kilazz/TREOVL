struct Out { @builtin(position) pos: vec4f };
@group(0) @binding(0) var<uniform> u: Uniforms;
@group(0) @binding(1) var<storage, read> bones: array<mat4x4f>;
struct Uniforms {
    mvp: mat4x4f,
    model: mat4x4f,
    light_mvp: mat4x4f,
    light_dir: vec4f,
    camera_pos: vec4f,
    bone_count: u32,
    use_texture: u32,
    shading_mode: u32,
    xray: u32,
    selected: u32,
    convert_zup: u32,
    grid_radius: f32,
    _pad3: u32,
};
fn skin(pos: vec3f, joints: vec4u, weights: vec4f) -> vec4f {
    if (u.bone_count == 0u) { return vec4f(pos, 1.0); }
    var result = vec4f(0.0);
    for (var i = 0u; i < 4u; i = i + 1u) {
        let w = weights[i];
        if (w > 0.0001) {
            let j = joints[i];
            if (j < u.bone_count) { result = result + bones[j] * vec4f(pos, 1.0) * w; }
            else { result = result + vec4f(pos, 1.0) * w; }
        }
    }
    return result;
}
@vertex
fn vs_main(
    @location(0) pos: vec3f,
    @location(1) normal: vec3f,
    @location(2) uv: vec2f,
    @location(3) joints: vec4u,
    @location(4) weights: vec4f,
) -> Out {
    var o: Out;
    o.pos = u.light_mvp * skin(pos, joints, weights);
    return o;
}
@fragment fn fs_main(_in: Out) -> @location(0) vec4f { return vec4f(1.0); }
