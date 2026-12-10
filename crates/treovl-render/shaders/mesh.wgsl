// Bindless materials: the diffuse/normal/mask maps are texture arrays
// indexed by the per-instance material slot (see the MaterialBindings below).
enable wgpu_binding_array;

struct SceneUniform {
    view_proj: mat4x4<f32>,
    params: vec4<f32>, // x: lighting_mode, y: is_skinned, z: up_axis, w: skin debug
    extras: vec4<f32>, // x: brightness, y: lighting set, zw: reserved
    light_view_proj: mat4x4<f32>,
    far_light_view_proj: mat4x4<f32>,
    flags: vec4<f32>, // x: shadows, y: ao, zw: light direction xy
    cascade: vec4<f32>, // x: split, y: cascades, z: SSR strength, w: debug view
    camera_pos: vec4<f32>,
    point_meta: vec4<f32>, // x: active count
    point_positions: array<vec4<f32>, 8>, // xyz position, w radius
    point_colors: array<vec4<f32>, 8>, // rgb color, a intensity
    // Inverse view-projection for the fullscreen infinite grid.
    inv_view_proj: mat4x4<f32>,
    lightmap_uv: vec4<f32>,
    lightmap_extra: vec4<f32>,
    mask_debug0: vec4<f32>,
    mask_debug1: vec4<f32>,
    tile_debug0: vec4<f32>,
    tile_debug1: vec4<f32>,
    light0_dir: vec4<f32>,   // xyz: first light direction
    light0_color: vec4<f32>, // rgb: first light colour
    light1_dir: vec4<f32>,   // xyz: second light direction
    light1_color: vec4<f32>, // rgb: second light colour
    ambient: vec4<f32>,      // rgb: ambient colour
    fog: vec4<f32>,          // rgb: fog colour, a: fog start
    fog_params: vec4<f32>,   // x: fog end, y: fog enabled, z: sky enabled
    sky: array<vec4<f32>, 40>,
};

struct BonesUniform {
    matrices: array<mat4x4<f32>, 256>,
};

@group(0) @binding(0)
var<uniform> scene: SceneUniform;

@group(0) @binding(1)
var<uniform> bones: BonesUniform;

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

// =========================================================================
// 3D MESH SHADER PIPELINE (NORMAL MAPPING & SKELETAL SKINNING)
// =========================================================================

struct VertexInput {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) tangent: vec4<f32>,
    @location(3) tex_coords: vec2<f32>,
    @location(4) @interpolate(flat) joints: vec4<u32>,
    @location(5) weights: vec4<f32>,
    @location(6) color: vec4<f32>,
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
    @location(2) tex_coords: vec2<f32>,
    @location(3) world_pos: vec3<f32>,
    @location(4) @interpolate(flat) joints: vec4<u32>,
    @location(5) weights: vec4<f32>,
    @location(6) light_pos: vec4<f32>,
    @location(7) view_depth: f32,
    @location(8) color: vec4<f32>,
    // Bindless material slot, flat so every fragment of a triangle reads the
    // same texture array element.
    @location(9) @interpolate(flat) material: u32,
};

@vertex
fn vs_main(model: VertexInput) -> VertexOutput {
    var out: VertexOutput;

    // The mesh chunks are authored Z-up, the world is Y-up. The conversion happens
    // before the skinning, because the skin matrices live in the world space of the
    // skeleton chunks (which are already Y-up).
    var base_world_pos = vec3<f32>(model.position.x, -model.position.z, model.position.y);
    var base_world_norm = vec3<f32>(model.normal.x, -model.normal.z, model.normal.y);
    var base_world_tan = vec4<f32>(model.tangent.x, -model.tangent.z, model.tangent.y, model.tangent.w);

    let is_skinned = scene.params.y > 0.5;
    let weight_sum = model.weights.x + model.weights.y + model.weights.z + model.weights.w;

    // GPU Hardware Skeletal Skinning
    if (is_skinned && weight_sum > 0.001) {
        let j_x = min(model.joints.x, 255u);
        let j_y = min(model.joints.y, 255u);
        let j_z = min(model.joints.z, 255u);
        let j_w = min(model.joints.w, 255u);

        let bone_m = model.weights.x * bones.matrices[j_x]
                   + model.weights.y * bones.matrices[j_y]
                   + model.weights.z * bones.matrices[j_z]
                   + model.weights.w * bones.matrices[j_w];

        base_world_pos = (bone_m * vec4<f32>(base_world_pos, 1.0)).xyz;
        base_world_norm = (bone_m * vec4<f32>(base_world_norm, 0.0)).xyz;
        base_world_tan = vec4<f32>((bone_m * vec4<f32>(base_world_tan.xyz, 0.0)).xyz, base_world_tan.w);
    }

    let up_axis = u32(scene.params.z);
    var world_pos = base_world_pos;
    var world_norm = base_world_norm;
    var world_tan = base_world_tan;

    if (up_axis == 1u) {
        // Pitch Up (+90°)
        world_pos = vec3<f32>(base_world_pos.x, -base_world_pos.z, base_world_pos.y);
        world_norm = vec3<f32>(base_world_norm.x, -base_world_norm.z, base_world_norm.y);
        world_tan = vec4<f32>(base_world_tan.x, -base_world_tan.z, base_world_tan.y, base_world_tan.w);
    } else if (up_axis == 2u) {
        // Pitch Down (-90°)
        world_pos = vec3<f32>(base_world_pos.x, base_world_pos.z, -base_world_pos.y);
        world_norm = vec3<f32>(base_world_norm.x, base_world_norm.z, -base_world_norm.y);
        world_tan = vec4<f32>(base_world_tan.x, base_world_tan.z, -base_world_tan.y, base_world_tan.w);
    } else if (up_axis == 3u) {
        // Inverted (180°)
        world_pos = vec3<f32>(base_world_pos.x, -base_world_pos.y, -base_world_pos.z);
        world_norm = vec3<f32>(base_world_norm.x, -base_world_norm.y, -base_world_norm.z);
        world_tan = vec4<f32>(base_world_tan.x, -base_world_tan.y, -base_world_tan.z, base_world_tan.w);
    } else if (up_axis == 4u) {
        // Roll Left (+90°)
        world_pos = vec3<f32>(-base_world_pos.y, base_world_pos.x, base_world_pos.z);
        world_norm = vec3<f32>(-base_world_norm.y, base_world_norm.x, base_world_norm.z);
        world_tan = vec4<f32>(-base_world_tan.y, base_world_tan.x, base_world_tan.z, base_world_tan.w);
    } else if (up_axis == 5u) {
        // Roll Right (-90°)
        world_pos = vec3<f32>(base_world_pos.y, -base_world_pos.x, base_world_pos.z);
        world_norm = vec3<f32>(base_world_norm.y, -base_world_norm.x, base_world_norm.z);
        world_tan = vec4<f32>(base_world_tan.y, -base_world_tan.x, base_world_tan.z, base_world_tan.w);
    }

    // Per-instance transform of the editor (move / rotate / scale). It acts on
    // the final world space, after the basis conversion and the skinning.
    let instance = mat4x4<f32>(model.i0, model.i1, model.i2, model.i3);
    world_pos = (instance * vec4<f32>(world_pos, 1.0)).xyz;
    world_norm = normalize((instance * vec4<f32>(world_norm, 0.0)).xyz);
    world_tan = vec4<f32>((instance * vec4<f32>(world_tan.xyz, 0.0)).xyz, world_tan.w);

    out.clip_position = scene.view_proj * vec4<f32>(world_pos, 1.0);
    out.world_normal = world_norm;
    out.world_tangent = world_tan;
    out.tex_coords = model.tex_coords;
    out.world_pos = world_pos;
    out.joints = model.joints;
    out.weights = model.weights;
    out.light_pos = scene.light_view_proj * vec4<f32>(world_pos, 1.0);
    out.view_depth = out.clip_position.w;
    out.color = model.color;
    // The material slot rides in i3.w, which the affine transform only scales
    // into the discarded clip-space w.
    out.material = bitcast<u32>(model.i3.w);
    return out;
}

@group(1) @binding(0)
var t_diffuse: binding_array<texture_2d<f32>>;
@group(1) @binding(1)
var s_diffuse: sampler;
@group(1) @binding(2)
var t_normal: binding_array<texture_2d<f32>>;
@group(1) @binding(3)
var s_normal: sampler;
@group(1) @binding(4)
var t_mask: binding_array<texture_2d<f32>>;

@group(2) @binding(0)
var shadow_map: texture_depth_2d;
@group(2) @binding(1)
var shadow_sampler: sampler_comparison;
@group(2) @binding(5)
var shadow_map_far: texture_depth_2d;
@group(2) @binding(6)
var reflection_map: texture_2d<f32>;
// Mesh-only SSR source, bound for raw buffer inspection.
@group(2) @binding(7)
var ssr_source: texture_2d<f32>;
// Cube depth of the first point light and its comparison sampler.
@group(2) @binding(8)
var point_shadow_map: texture_depth_cube;
@group(2) @binding(9)
var point_shadow_sampler: sampler_comparison;
@group(2) @binding(2)
var ao_map: texture_2d<f32>;
@group(2) @binding(3)
var env_map: texture_2d_array<f32>;
@group(2) @binding(4)
var env_sampler: sampler;

@vertex
fn vs_shadow(model: VertexInput) -> @builtin(position) vec4<f32> {
    // Same Z-up -> Y-up mapping and skinning as vs_main (uses the shadow
    // uniform buffer's scene.params.y flag and the shared bone palette).
    var base_world_pos = vec3<f32>(model.position.x, -model.position.z, model.position.y);
    let is_skinned = scene.params.y > 0.5;
    let weight_sum = model.weights.x + model.weights.y + model.weights.z + model.weights.w;
    if (is_skinned && weight_sum > 0.001) {
        let j_x = min(model.joints.x, 255u);
        let j_y = min(model.joints.y, 255u);
        let j_z = min(model.joints.z, 255u);
        let j_w = min(model.joints.w, 255u);
        let bone_m = model.weights.x * bones.matrices[j_x]
                   + model.weights.y * bones.matrices[j_y]
                   + model.weights.z * bones.matrices[j_z]
                   + model.weights.w * bones.matrices[j_w];
        base_world_pos = (bone_m * vec4<f32>(base_world_pos, 1.0)).xyz;
    }
    let instance = mat4x4<f32>(model.i0, model.i1, model.i2, model.i3);
    let instance_pos = (instance * vec4<f32>(base_world_pos, 1.0)).xyz;
    return scene.view_proj * vec4<f32>(instance_pos, 1.0);
}

fn bone_color(bone: u32) -> vec3<f32> {
    let f = f32(bone);
    return vec3<f32>(
        fract(sin(f * 12.9898) * 43758.5453),
        fract(sin(f * 78.2330) * 12345.6789),
        fract(sin(f * 39.4250) * 23421.6312),
    );
}

fn linearize_depth(d: f32) -> f32 {
    let near = max(scene.point_meta.z, 0.0001);
    let far = max(scene.point_meta.w, near + 0.001);
    return near * far / max(far - d * (far - near), 0.0001);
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
struct MeshFragOut {
    @location(0) color: vec4<f32>,
    @location(1) normal: vec4<f32>,
    // Mesh-only color, used as the SSR resolve source (no grid/wire overlay).
    @location(2) ssr_color: vec4<f32>,
};

fn mesh_out(c: vec4<f32>, n: vec3<f32>) -> MeshFragOut {
    return mesh_out_src(c, n, c);
}

/// `src` is the color written to the mesh-only SSR source attachment. It must
/// NOT contain reflections from the previous frame, otherwise SSR feeds itself
/// and the image blows out (very visible at strength 1.0).
fn mesh_out_src(c: vec4<f32>, n: vec3<f32>, src: vec4<f32>) -> MeshFragOut {
    var o: MeshFragOut;
    o.color = c;
    // Alpha carries the surface transparency: the weighted-OIT pass remaps
    // this attachment to the revealage target (see pass.rs).
    o.normal = vec4<f32>(normalize(n) * 0.5 + vec3<f32>(0.5), clamp(c.a, 0.0, 1.0));
    o.ssr_color = src;
    return o;
}

@fragment
fn fs_main(in: VertexOutput) -> MeshFragOut {
    let buffer_debug = u32(scene.cascade.w);
    if buffer_debug == 14u || buffer_debug == 15u {
        let c = vec3<f32>(select(0.0, 1.0, buffer_debug == 15u));
        return mesh_out(vec4<f32>(c, 1.0), vec3<f32>(0.0, 1.0, 0.0));
    }
    // Skin-binding debug. `params.w`: 0 = off, 1 = smooth blend of all four
    // bone colors by weight, >=2 = weight heatmap for bone slot u32(w)-2.
    let debug_mode = scene.params.w;
    if (debug_mode > 0.5) {
        let w = in.weights;
        let j = in.joints;
        if (debug_mode >= 1.5) {
            let selected: u32 = u32(debug_mode) - 2u;
            var weight: f32 = 0.0;
            if (j.x == selected) { weight = weight + w.x; }
            if (j.y == selected) { weight = weight + w.y; }
            if (j.z == selected) { weight = weight + w.z; }
            if (j.w == selected) { weight = weight + w.w; }
            // Maya-style ramp: blue -> cyan -> green -> yellow -> red.
            let t = clamp(weight, 0.0, 1.0);
            let heat = vec3<f32>(
                clamp(2.0 * t - 1.0, 0.0, 1.0),
                clamp(1.0 - abs(2.0 * t - 1.0), 0.0, 1.0),
                clamp(1.0 - 2.0 * t, 0.0, 1.0),
            );
            return mesh_out(vec4<f32>(heat, 1.0), normalize(in.world_normal));
        }
        // Smooth blend: weights are interpolated across the triangle by the
        // rasterizer, so boundaries are gradients like a weight-paint view.
        let c0 = bone_color(j.x);
        let c1 = bone_color(j.y);
        let c2 = bone_color(j.z);
        let c3 = bone_color(j.w);
        let sum = max(w.x + w.y + w.z + w.w, 1e-5);
        let rgb = (c0 * w.x + c1 * w.y + c2 * w.z + c3 * w.w) / sum;
        return mesh_out(vec4<f32>(rgb, 1.0), normalize(in.world_normal));
    }
    let tex_color = textureSample(t_diffuse[in.material], s_diffuse, in.tex_coords) * in.color;
    // Cutout parts (foliage, fences) discard their transparent texels; the
    // flag rides in the first joint slot with zero weights.
    let cutout = in.joints.x == 1u
        && (in.weights.x + in.weights.y + in.weights.z + in.weights.w) < 0.001;
    if (cutout && tex_color.a < 0.5) {
        discard;
    }
    let mode = u32(scene.params.x);

    // Mode 2: Unlit (still respects the brightness slider).
    if (mode == 2u) {
        return mesh_out(vec4<f32>(tex_color.rgb * scene.extras.x, 1.0), normalize(in.world_normal));
    }

    // TBN (Tangent, Bitangent, Normal) Basis Matrix Calculation
    let N = normalize(in.world_normal);
    let T_raw = normalize(in.world_tangent.xyz);
    let T = normalize(T_raw - dot(T_raw, N) * N);
    let B = cross(N, T) * in.world_tangent.w;
    let TBN = mat3x3<f32>(T, B, N);

    // Unpack Tangent Space Normal Vector
    let norm_map_raw = textureSample(t_normal[in.material], s_normal, in.tex_coords).rgb;
    let local_normal = normalize(norm_map_raw * 2.0 - vec3<f32>(1.0));
    let norm = normalize(TBN * local_normal);

    // 3-Point Studio Lighting, driven by the scene's environment preset.
    let key_dir = normalize(scene.light0_dir.xyz);
    let fill_dir = normalize(scene.light1_dir.xyz);
    let back_dir = normalize(vec3<f32>(0.0, -0.8, -0.6));

    let key_diff = max(dot(norm, key_dir), 0.0) * 0.85;
    let fill_diff = max(dot(norm, fill_dir), 0.0) * scene.light1_color.rgb;
    let back_diff = max(dot(norm, back_dir), 0.0) * 0.15;

    // Specular: Overlord mask texture stores gloss in R.
    let gloss = textureSample(t_mask[in.material], s_diffuse, in.tex_coords).r;
    let roughness = clamp(1.0 - gloss * 0.5, 0.25, 1.0);
    let view_dir = normalize(scene.camera_pos.xyz - in.world_pos);
    let half_vec = normalize(key_dir + view_dir);
    // Student's t lobe; nu follows roughness (sharp -> broad).
    let ndh = max(dot(norm, half_vec), 1e-4);
    let nu = mix(48.0, 2.0, roughness);
    let t = 1.0 + (1.0 - ndh * ndh) / (nu * ndh * ndh);
    let spec = pow(t, -(nu + 2.0) * 0.5) * mix(0.30, 0.06, roughness);

    // CORTAO filtered AO (computed in compute passes from the previous frame).
    let ao_dims = vec2<f32>(textureDimensions(ao_map));
    let ao_px = vec2<i32>(clamp(
        in.clip_position.xy,
        vec2<f32>(0.0),
        ao_dims - vec2<f32>(1.0)
    ));
    // Clamp and soften CORTAO occlusion so ambient never drops to black.
    let ao_data = textureLoad(ao_map, ao_px, 0);
    let ao_raw = select(1.0, clamp(ao_data.r, 0.0, 1.0), scene.flags.y > 0.5);
    let ao = mix(1.0, ao_raw, 0.65) * 0.5 + 0.5;
    var ambient = scene.ambient.rgb * ao;
    if (mode == 1u) {
        ambient = scene.ambient.rgb * 1.3 * ao;
    } else if (mode == 3u) {
        // Scene preset: rely more on the environment than on the key light.
        ambient = scene.ambient.rgb * 1.3 * ao;
    }
    // Lighting set tints the key light (Ground / Underground / Town / Sky).
    var key_tint = scene.light0_color.rgb;
    let light_set = u32(scene.extras.y);
    if (light_set == 1u) {
        key_tint = key_tint * vec3<f32>(1.0, 0.78, 0.62);
    } else if (light_set == 2u) {
        key_tint = key_tint * vec3<f32>(0.82, 0.9, 1.0);
    } else if (light_set == 3u) {
        key_tint = key_tint * vec3<f32>(0.72, 1.0, 0.78);
    }

    // Two cascades: normal-offset position, slope-scaled bias, 3x3 PCF.
    var key_shadow = 1.0;
    if (scene.flags.x > 0.5) {
        let N = normalize(in.world_normal);
        let light_dir = normalize(vec3<f32>(scene.flags.z, scene.flags.w, scene.extras.z));
        let ndl = max(dot(N, light_dir), 0.0);
        let offset_pos = in.world_pos + N * scene.extras.w * 2.0 * (1.0 - ndl);
        let use_far = in.view_depth > scene.cascade.x;
        var light_mat = scene.light_view_proj;
        if (use_far) {
            light_mat = scene.far_light_view_proj;
        }
        let lp = (light_mat * vec4<f32>(offset_pos, 1.0)).xyz;
        let suv = vec2<f32>(lp.x * 0.5 + 0.5, 0.5 - lp.y * 0.5);
        // Light projection already maps depth to WebGPU's [0, 1] range.
        let shadow_depth = lp.z;
        let texel = 1.0 / vec2<f32>(textureDimensions(shadow_map));
        let bias = max(0.0008 * (1.0 - ndl), 0.00015);
        if (suv.x >= 0.0 && suv.x <= 1.0 && suv.y >= 0.0 && suv.y <= 1.0
            && shadow_depth > 0.0 && shadow_depth < 1.0) {
            if (use_far) {
                key_shadow = pcf_shadow(shadow_map_far, shadow_sampler, suv, shadow_depth, texel, bias);
            } else {
                key_shadow = pcf_shadow(shadow_map, shadow_sampler, suv, shadow_depth, texel, bias);
            }
        }
    }
    let shadowed_key = key_diff * mix(0.18, 1.0, key_shadow)
        * select(1.0, 0.7, mode == 3u);

    // Optional environment lighting. Equirectangular maps live in layer 0;
    // cubemaps use the six D3D faces +X -X +Y -Y +Z -Z in layers 0..5.
    let refl = reflect(normalize(in.world_pos - scene.camera_pos.xyz), norm);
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
        let cube_uv = sc * 0.5 + vec2<f32>(0.5);
        env_sample = textureSampleLevel(env_map, env_sampler, cube_uv, u32(face), 0.0).rgb;
    } else {
        let env_uv = vec2<f32>(
            atan2(refl.z, refl.x) / 6.28318530718 + 0.5,
            acos(clamp(refl.y, -1.0, 1.0)) / 3.14159265359
        );
        env_sample = textureSampleLevel(env_map, env_sampler, env_uv, 0u, 0.0).rgb;
    }
    let env_base = env_sample * select(0.75, 1.25, mode == 3u);
    // Without a loaded HDRI the environment sample is black; the map's sky
    // dome stands in for it, so objects are lit by the preset they sit in.
    var sky_light = vec3<f32>(0.0);
    if (scene.fog_params.z > 0.5) {
        sky_light = sky_lookup(refl) * 0.45;
    }
    var env_light = env_base;
    // Screen-space reflections (FFX SSSR) replace the environment sample where
    // a valid screen-space hit was found. Alpha carries the hit confidence.
    let reflection_size = vec2<f32>(textureDimensions(reflection_map));
    let refl_uv = in.clip_position.xy / reflection_size;
    let reflection = textureSampleLevel(reflection_map, env_sampler, refl_uv, 0.0);
    // Blur wider where confidence is low: cheap approximation of roughness.
    let radius = ((1.0 - reflection.a) * 2.5 + roughness * 3.0) / reflection_size;
    var blurred = reflection.rgb * 0.4;
    blurred += textureSampleLevel(reflection_map, env_sampler, refl_uv + vec2<f32>(radius.x, 0.0), 0.0).rgb * 0.15;
    blurred += textureSampleLevel(reflection_map, env_sampler, refl_uv - vec2<f32>(radius.x, 0.0), 0.0).rgb * 0.15;
    blurred += textureSampleLevel(reflection_map, env_sampler, refl_uv + vec2<f32>(0.0, radius.y), 0.0).rgb * 0.15;
    blurred += textureSampleLevel(reflection_map, env_sampler, refl_uv - vec2<f32>(0.0, radius.y), 0.0).rgb * 0.15;
    env_light = mix(
        env_light,
        blurred,
        clamp(reflection.a * scene.cascade.z * (1.0 - roughness * 0.5), 0.0, 1.0)
    );

    let brightness = scene.extras.x;
    // Point lights imported from OMP LightMarker spawners. Inverse-square
    // falloff with a radius clamp keeps nearby markers from blowing out.
    var point_light = vec3<f32>(0.0);
    for (var li = 0u; li < u32(scene.point_meta.x); li = li + 1u) {
        let light = scene.point_positions[li];
        let color = scene.point_colors[li];
        let delta = light.xyz - in.world_pos;
        let dist = length(delta);
        let radius = max(light.w, 0.5);
        let attenuation = 1.0 / (1.0 + (dist / radius) * (dist / radius));
        let ndl = max(dot(norm, delta / max(dist, 1e-4)), 0.0);
        var light_shadow = 1.0;
        if (scene.point_meta.y > 0.5 && li == 0u) {
            let far = max(light.w, 0.5) * 4.0;
            light_shadow = textureSampleCompareLevel(
                point_shadow_map, point_shadow_sampler, delta, dist / far
            );
        }
        point_light += ndl * color.rgb * color.a * attenuation * mix(0.25, 1.0, light_shadow);
    }
    // The LM Amb slider is a scene-wide ambient term: terrain adds it to the
    // baked lightmap, meshes add it directly so untextured objects are lit too.
    let lighting_base = ambient + vec3<f32>(scene.lightmap_extra.z)
        + shadowed_key * key_tint + fill_diff + back_diff + env_base + sky_light + point_light;
    let spec_color = vec3<f32>(spec) * brightness;
    // Reflection-free source for the next frame's SSR resolve.
    let src_color = tex_color.rgb * lighting_base * brightness + spec_color;
    // The visible color additionally contains the screen-space reflection.
    let final_color = src_color + tex_color.rgb * (env_light - env_base) * brightness;

    // ---- Buffer inspection ------------------------------------------------
    // Values are taken from the same variables that feed the final shading, so
    // a bad normal/AO/shadow/reflection is visible at the exact pixel.
    let dbg = u32(scene.cascade.w);
    if (dbg == 1u) {
        return mesh_out_src(vec4<f32>(normalize(in.world_normal) * 0.5 + vec3<f32>(0.5), 1.0), norm, vec4<f32>(src_color, 1.0));
    }
    if (dbg == 2u) {
        return mesh_out_src(vec4<f32>(norm * 0.5 + vec3<f32>(0.5), 1.0), norm, vec4<f32>(src_color, 1.0));
    }
    if (dbg == 3u) {
        return mesh_out_src(vec4<f32>(T * 0.5 + vec3<f32>(0.5), 1.0), norm, vec4<f32>(src_color, 1.0));
    }
    if (dbg == 4u) {
        let d = clamp(linearize_depth(in.clip_position.z / in.clip_position.w) / 50.0, 0.0, 1.0);
        return mesh_out_src(vec4<f32>(vec3<f32>(d), 1.0), norm, vec4<f32>(src_color, 1.0));
    }
    if (dbg == 5u) {
        return mesh_out_src(vec4<f32>(vec3<f32>(ao_raw), 1.0), norm, vec4<f32>(src_color, 1.0));
    }
    if (dbg == 6u) {
        return mesh_out_src(vec4<f32>(vec3<f32>(key_shadow), 1.0), norm, vec4<f32>(src_color, 1.0));
    }
    if (dbg == 7u) {
        return mesh_out_src(vec4<f32>(vec3<f32>(reflection.a), 1.0), norm, vec4<f32>(src_color, 1.0));
    }
    if (dbg == 8u) {
        return mesh_out_src(vec4<f32>(reflection.rgb, 1.0), norm, vec4<f32>(src_color, 1.0));
    }
    if (dbg == 9u) {
        return mesh_out_src(vec4<f32>(vec3<f32>(gloss), 1.0), norm, vec4<f32>(src_color, 1.0));
    }
    if (dbg == 10u) {
        return mesh_out_src(vec4<f32>(src_color, 1.0), norm, vec4<f32>(src_color, 1.0));
    }
    if (dbg == 11u) {
        let source_dims = vec2<f32>(textureDimensions(ssr_source));
        let source_uv = in.clip_position.xy / source_dims;
        return mesh_out_src(vec4<f32>(textureSampleLevel(ssr_source, env_sampler, source_uv, 0.0).rgb, 1.0), norm, vec4<f32>(src_color, 1.0));
    }
    if (dbg == 12u) {
        // CORTAO bent normal lives in GBA of the filtered AO texture.
        let bent = clamp(ao_data.gba * 0.5 + vec3<f32>(0.5), vec3<f32>(0.0), vec3<f32>(1.0));
        return mesh_out_src(vec4<f32>(bent, 1.0), norm, vec4<f32>(src_color, 1.0));
    }

    var fogged = final_color;
    if (scene.fog_params.y > 0.5) {
        let fog_dist = length(scene.camera_pos.xyz - in.world_pos);
        let fog_t = clamp(
            (fog_dist - scene.fog.w) / max(scene.fog_params.x - scene.fog.w, 1e-3),
            0.0,
            1.0
        );
        fogged = mix(fogged, scene.fog.rgb, fog_t);
    }
    return mesh_out_src(vec4<f32>(fogged, tex_color.a), norm, vec4<f32>(src_color, 1.0));
}

// =========================================================================
// 3D GROUND GRID & DEBUG LINES SHADER PIPELINE
// =========================================================================

struct GridVertexInput {
    @location(0) position: vec3<f32>,
    @location(1) color: vec4<f32>,
};

struct GridVertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) color: vec4<f32>,
};

@vertex
fn vs_grid(model: GridVertexInput) -> GridVertexOutput {
    var out: GridVertexOutput;
    out.clip_position = scene.view_proj * vec4<f32>(model.position, 1.0);
    out.color = model.color;
    return out;
}

@fragment
fn fs_grid(in: GridVertexOutput) -> MeshFragOut {
    var o: MeshFragOut;
    o.color = in.color;
    o.normal = vec4<f32>(0.5, 0.5, 1.0, in.color.a);
    o.ssr_color = vec4<f32>(0.0, 0.0, 0.0, 0.0);
    return o;
}

// =========================================================================
// SCREEN-SPACE INFINITE GROUND GRID
// =========================================================================
// A fullscreen triangle reconstructs a world ray through inv_view_proj and
// intersects it with the y = 0 plane. The grid therefore covers the whole
// viewport at any camera distance, instead of ending at a finite line grid.

struct FullscreenGridOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) ndc: vec2<f32>,
};

@vertex
fn vs_infinite_grid(@builtin(vertex_index) idx: u32) -> FullscreenGridOut {
    let corners = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0),
    );
    var out: FullscreenGridOut;
    out.clip = vec4<f32>(corners[idx], 0.0, 1.0);
    out.ndc = corners[idx];
    return out;
}

/// Anti-aliased grid strength for one spacing. `deriv` is in world units per
/// pixel, so lines fade naturally once they get denser than a pixel.
fn grid_strength(world: vec2<f32>, spacing: f32, width: f32) -> f32 {
    let coord = world / spacing;
    let deriv = max(fwidth(coord), vec2<f32>(1e-5));
    let g = abs(fract(coord - vec2<f32>(0.5)) - vec2<f32>(0.5)) / deriv;
    let nearest = min(g.x, g.y);
    return 1.0 - min(nearest / width, 1.0);
}

struct InfiniteGridFragOut {
    @location(0) color: vec4<f32>,
    @location(1) normal: vec4<f32>,
    @location(2) ssr_color: vec4<f32>,
    @builtin(frag_depth) depth: f32,
};

@fragment
fn fs_infinite_grid(in: FullscreenGridOut) -> InfiniteGridFragOut {
    let near4 = scene.inv_view_proj * vec4<f32>(in.ndc, -1.0, 1.0);
    let far4 = scene.inv_view_proj * vec4<f32>(in.ndc, 1.0, 1.0);
    let near_pos = near4.xyz / near4.w;
    let far_pos = far4.xyz / far4.w;
    let ray = normalize(far_pos - near_pos);
    var out: InfiniteGridFragOut;
    out.normal = vec4<f32>(0.5, 0.5, 1.0, 0.0);
    out.ssr_color = vec4<f32>(0.0);
    if abs(ray.y) < 1e-5 {
        discard;
    }
    let dist = -scene.camera_pos.y / ray.y;
    if dist <= 0.0 {
        discard;
    }
    let hit = scene.camera_pos.xyz + ray * dist;
    let projected = scene.view_proj * vec4<f32>(hit, 1.0);
    out.depth = clamp(projected.z / projected.w, 0.0, 1.0);
    // World units per pixel drives the same LOD as the old adaptive step.
    let px = max(fwidth(hit.x), fwidth(hit.z));
    let minor_fade = clamp(2.0 - px, 0.0, 1.0);
    let major_fade = clamp(20.0 - px, 0.0, 1.0);
    let minor = grid_strength(hit.xz, 1.0, 1.0) * minor_fade;
    let major = grid_strength(hit.xz, 10.0, 1.2) * major_fade;
    let axis_z = 1.0 - min(abs(hit.x) / max(fwidth(hit.x), 1e-5), 1.0);
    let axis_x = 1.0 - min(abs(hit.z) / max(fwidth(hit.z), 1e-5), 1.0);
    let minor_color = vec3<f32>(0.18, 0.20, 0.25);
    let major_color = vec3<f32>(0.28, 0.35, 0.48);
    var color = mix(minor_color, major_color, major);
    color = mix(color, vec3<f32>(0.55, 0.22, 0.24), axis_z);
    color = mix(color, vec3<f32>(0.22, 0.38, 0.60), axis_x);
    let strength = max(max(minor, major), max(axis_x, axis_z));
    out.color = vec4<f32>(color, strength * 0.85);
    return out;
}

// =========================================================================
// HARDWARE-ACCELERATED AXIS GIZMO SHADER PIPELINE (SCREEN NDC OVERLAY)
// =========================================================================

@vertex
fn vs_gizmo(model: GridVertexInput) -> GridVertexOutput {
    var out: GridVertexOutput;
    out.clip_position = vec4<f32>(model.position.xy, 0.0, 1.0);
    out.color = model.color;
    return out;
}

@fragment
fn fs_gizmo(in: GridVertexOutput) -> MeshFragOut {
    var o: MeshFragOut;
    o.color = in.color;
    o.normal = vec4<f32>(0.5, 0.5, 1.0, in.color.a);
    o.ssr_color = vec4<f32>(0.0, 0.0, 0.0, 0.0);
    return o;
}
