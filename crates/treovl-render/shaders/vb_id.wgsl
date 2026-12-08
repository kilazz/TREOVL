// Visibility-buffer ID pass.
//
// WGSL has no primitive index, so geometry is drawn non-indexed from an
// expanded position stream: `vertex_index / 3` is the triangle. The fragment
// writes (instance + 1, triangle + 1); zero means "nothing here".

struct SceneUniform {
    view_proj: mat4x4<f32>,
    params: vec4<f32>, // x: lighting_mode, y: is_skinned, z: up_axis, w: skin debug
};

@group(0) @binding(0)
var<uniform> scene: SceneUniform;

struct VertexInput {
    @location(0) position: vec3<f32>,
    // Instance matrix, four columns.
    @location(7) i0: vec4<f32>,
    @location(8) i1: vec4<f32>,
    @location(9) i2: vec4<f32>,
    @location(10) i3: vec4<f32>,
};

struct IdOutput {
    @builtin(position) clip: vec4<f32>,
    @location(0) @interpolate(flat) instance: u32,
    @location(1) @interpolate(flat) triangle: u32,
};

@vertex
fn vs_id(
    model: VertexInput,
    @builtin(vertex_index) vertex: u32,
    @builtin(instance_index) instance: u32,
) -> IdOutput {
    // The expanded position stream is already in final pre-instance space
    // (basis conversion, skinning and up axis were applied on upload).
    let instance_matrix = mat4x4<f32>(model.i0, model.i1, model.i2, model.i3);
    let world = (instance_matrix * vec4<f32>(model.position, 1.0)).xyz;
    var out: IdOutput;
    out.clip = scene.view_proj * vec4<f32>(world, 1.0);
    out.instance = instance;
    out.triangle = vertex / 3u;
    return out;
}

@fragment
fn fs_id(in: IdOutput) -> @location(0) vec2<u32> {
    return vec2<u32>(in.instance + 1u, in.triangle + 1u);
}
