// Untextured mesh pipeline: no group(1) bind group and no shadow samples.
// Used for level parts whose source chunk has no texture. It still writes all
// three render targets so SSR/CORTAO see the same geometry as the textured
// pipeline, and it honours the Buf debug views from the viewport toolbar.

struct SceneUniform {
    view_proj: mat4x4<f32>,
    params: vec4<f32>,
    extras: vec4<f32>,
    light_view_proj: mat4x4<f32>,
    far_light_view_proj: mat4x4<f32>,
    flags: vec4<f32>,
    cascade: vec4<f32>,
    camera_pos: vec4<f32>,
    point_meta: vec4<f32>, // x/y: count flags, z: camera near, w: camera far
    point_positions: array<vec4<f32>, 8>,
    point_colors: array<vec4<f32>, 8>,
    inv_view_proj: mat4x4<f32>,
    lightmap_uv: vec4<f32>,
    lightmap_extra: vec4<f32>,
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
    // Instance matrix, four columns.
    @location(7) i0: vec4<f32>,
    @location(8) i1: vec4<f32>,
    @location(9) i2: vec4<f32>,
    @location(10) i3: vec4<f32>,
};

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) world_normal: vec3<f32>,
    @location(1) world_tangent: vec4<f32>,
};

@vertex
fn vs_main(model: VertexInput) -> VertexOutput {
    var out: VertexOutput;
    var world_pos = vec3<f32>(model.position.x, -model.position.z, model.position.y);
    var world_norm = vec3<f32>(model.normal.x, -model.normal.z, model.normal.y);
    var world_tan = vec3<f32>(model.tangent.x, -model.tangent.z, model.tangent.y);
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
        world_tan = (bone_m * vec4<f32>(world_tan, 0.0)).xyz;
    }
    // Per-instance transform of the editor, in final world space.
    let instance = mat4x4<f32>(model.i0, model.i1, model.i2, model.i3);
    world_pos = (instance * vec4<f32>(world_pos, 1.0)).xyz;
    world_norm = (instance * vec4<f32>(world_norm, 0.0)).xyz;
    world_tan = (instance * vec4<f32>(world_tan, 0.0)).xyz;
    out.clip_position = scene.view_proj * vec4<f32>(world_pos, 1.0);
    out.world_normal = normalize(world_norm + vec3<f32>(0.0001, 0.0, 0.0));
    out.world_tangent = vec4<f32>(
        normalize(world_tan + vec3<f32>(0.0001, 0.0, 0.0)),
        model.tangent.w
    );
    return out;
}

// Same near/far linearisation as mesh.wgsl, but driven by the actual camera
// planes (point_meta.z/.w) instead of a hard-coded 0.1/2000 pair.
fn linearize_depth(d: f32) -> f32 {
    let near = max(scene.point_meta.z, 0.0001);
    let far = max(scene.point_meta.w, near + 0.001);
    return near * far / max(far - d * (far - near), 0.0001);
}

struct FlatFragOut {
    @location(0) color: vec4<f32>,
    @location(1) normal: vec4<f32>,
    // Mesh-only SSR source, same meaning as in mesh.wgsl.
    @location(2) ssr_color: vec4<f32>,
};

@fragment
fn fs_flat(in: VertexOutput) -> FlatFragOut {
    let debug = u32(scene.cascade.w);
    if debug == 14u || debug == 15u {
        let c = vec3<f32>(select(0.0, 1.0, debug == 15u));
        var solid: FlatFragOut;
        solid.color = vec4<f32>(c, 1.0);
        solid.normal = vec4<f32>(0.5, 0.5, 1.0, 1.0);
        solid.ssr_color = solid.color;
        return solid;
    }
    let n = normalize(in.world_normal);
    let light = clamp(dot(n, normalize(vec3<f32>(0.35, 0.8, 0.45))) * 0.55 + 0.45, 0.0, 1.0);
    // LM Amb is scene-wide: untextured meshes get the same ambient lift.
    let base = (vec3<f32>(0.68, 0.72, 0.78) + vec3<f32>(scene.lightmap_extra.z))
        * light * scene.extras.x;
    let src = vec4<f32>(base, 1.0);

    let dbg = u32(scene.cascade.w);
    var color = src;
    if (dbg == 1u || dbg == 2u) {
        // WorldNormal / MappedNormal: an untextured mesh has no normal map, so
        // the mapped normal equals the world normal.
        color = vec4<f32>(n * 0.5 + vec3<f32>(0.5), 1.0);
    } else if (dbg == 3u) {
        color = vec4<f32>(normalize(in.world_tangent.xyz) * 0.5 + vec3<f32>(0.5), 1.0);
    } else if (dbg == 4u) {
        let d = clamp(
            linearize_depth(in.clip_position.z / in.clip_position.w) / 50.0,
            0.0,
            1.0
        );
        color = vec4<f32>(vec3<f32>(d), 1.0);
    } else if (dbg == 5u || dbg == 6u) {
        // No AO texture and no shadow bind group in this pipeline: fully lit.
        color = vec4<f32>(vec3<f32>(1.0), 1.0);
    } else if (dbg == 7u || dbg == 8u || dbg == 9u || dbg == 12u) {
        // No authored reflection/gloss/bent-normal data on untextured meshes.
        // Keep the geometry visible with its own color instead of solid black.
        color = src;
    } else if (dbg == 10u || dbg == 11u) {
        color = src;
    }

    var out: FlatFragOut;
    out.color = color;
    out.normal = vec4<f32>(n * 0.5 + vec3<f32>(0.5), 1.0);
    out.ssr_color = src;
    return out;
}
