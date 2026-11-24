struct VSOut {
    @builtin(position) pos: vec4f,
    @location(0) world: vec3f,
    @location(1) normal: vec3f,
    @location(2) uv: vec2f,
    @location(3) light_pos: vec4f,
};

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

@group(0) @binding(0) var<uniform> u: Uniforms;
@group(0) @binding(1) var<storage, read> bones: array<mat4x4f>;
@group(0) @binding(2) var tex: texture_2d<f32>;
@group(0) @binding(3) var tex_sampler: sampler;
@group(0) @binding(4) var shadow_tex: texture_depth_2d;
@group(0) @binding(5) var shadow_sampler: sampler_comparison;

fn skin(pos: vec3f, joints: vec4u, weights: vec4f) -> vec4f {
    if (u.bone_count == 0u) { return vec4f(pos, 1.0); }
    var result = vec4f(0.0);
    for (var i = 0u; i < 4u; i = i + 1u) {
        let w = weights[i];
        if (w > 0.0001) {
            let j = joints[i];
            if (j < u.bone_count) {
                result = result + bones[j] * vec4f(pos, 1.0) * w;
            } else {
                result = result + vec4f(pos, 1.0) * w;
            }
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
) -> VSOut {
    var out: VSOut;
    // Overlord mesh chunks are authored Z-up; the world is Y-up (as in the
    // original treovl-render). The default cube is already Y-up.
    var base = pos;
    var nrm = normal;
    if (u.convert_zup == 1u) {
        base = vec3f(pos.x, -pos.z, pos.y);
        nrm = vec3f(normal.x, -normal.z, normal.y);
    }
    let p = skin(base, joints, weights);
    out.pos = u.mvp * u.model * p;
    out.world = p.xyz;
    out.normal = nrm;
    out.uv = uv;
    out.light_pos = u.light_mvp * p;
    return out;
}

fn shadow_factor(lp: vec4f, n: vec3f, l: vec3f) -> f32 {
    let proj = lp.xyz / lp.w;
    let uv = vec3f(proj.x * 0.5 + 0.5, 0.5 - proj.y * 0.5, proj.z);
    if (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0 || uv.z > 1.0) { return 1.0; }
    let bias = 0.0025;
    var sum = 0.0;
    for (var y = -1; y <= 1; y = y + 1) {
        for (var x = -1; x <= 1; x = x + 1) {
            let off = vec2f(f32(x), f32(y)) * 0.0015;
            let s = textureSampleCompareLevel(shadow_tex, shadow_sampler, uv.xy + off, uv.z - bias);
            sum = sum + s;
        }
    }
    return sum / 9.0;
}

@fragment
fn fs_main(in: VSOut) -> @location(0) vec4f {
    let n = normalize(in.normal);
    let l = normalize(u.light_dir.xyz);
    let v = normalize(u.camera_pos.xyz - in.world);
    let h = normalize(l + v);
    var albedo = vec3f(0.72, 0.68, 0.62);
    if (u.use_texture == 1u) {
        albedo = textureSample(tex, tex_sampler, in.uv).rgb;
    }
    let ndl = max(dot(n, l), 0.0);
    let sh = shadow_factor(in.light_pos, n, l);
    let diff = ndl * sh;
    let spec = pow(max(dot(n, h), 0.0), 32.0) * sh * 0.35;
    let rim = pow(1.0 - max(dot(n, v), 0.0), 3.0) * 0.12;
    var ambient = 0.22;
    // Blender shading modes: 0 Studio, 1 MatCap, 2 Flat, 3 Scene lights.
    if (u.shading_mode == 2u) { // Flat: no diffuse specular, just albedo
        let flat = albedo * 0.85;
        return vec4f(flat, select(1.0, 0.45, u.xray == 1u));
    }
    if (u.shading_mode == 1u) { // MatCap: rim-weighted tint
        let mc = mix(albedo * 0.55, vec3f(0.95), pow(1.0 - max(dot(n, v), 0.0), 1.5));
        return vec4f(mc, select(1.0, 0.45, u.xray == 1u));
    }
    if (u.shading_mode == 3u) { ambient = 0.10; }
    var c = albedo * (ambient + diff * 0.85) + vec3f(spec + rim);
    // Selected-object warm highlight (reinforces the orange outline).
    if (u.selected == 1u) {
        let glow = pow(1.0 - max(dot(n, v), 0.0), 2.0) * 0.35;
        c = c + vec3f(1.0, 0.55, 0.12) * glow;
    }
    return vec4f(c, select(1.0, 0.45, u.xray == 1u));
}
