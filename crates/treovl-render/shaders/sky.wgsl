// Sky dome from the map environment preset.
//
// The preset stores a 5 x 8 grid of colours: five elevation rows (row 0 the
// horizon, row 4 the zenith) and eight azimuth sectors of 45 degrees. This
// pass draws a fullscreen triangle before the opaque geometry and fills the
// background with that grid, bilinearly interpolated by the view direction,
// plus a sun disc around the first light direction, drifting clouds and
// stars on a dark sky. Below the horizon the fog colour stands in for the
// missing ground half.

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
    // Five rows of eight azimuth sectors, row 0 the horizon.
    sky: array<vec4<f32>, 40>,
    // rgb: sun colour, a: glare strength.
    sun: vec4<f32>,
};

@group(0) @binding(0)
var<uniform> scene: SceneUniform;

struct SkyOut {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) ndc: vec2<f32>,
};

@vertex
fn vs_sky(@builtin(vertex_index) index: u32) -> SkyOut {
    var out: SkyOut;
    // One oversized triangle covering the viewport.
    let pos = vec2<f32>(
        f32((index << 1u) & 2u) * 2.0 - 1.0,
        f32(index & 2u) * 2.0 - 1.0
    );
    out.clip_position = vec4<f32>(pos, 1.0, 1.0);
    out.ndc = pos;
    return out;
}

fn hash2(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2<f32>(127.1, 311.7))) * 43758.5453123);
}

fn value_noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(hash2(i), hash2(i + vec2<f32>(1.0, 0.0)), u.x),
        mix(hash2(i + vec2<f32>(0.0, 1.0)), hash2(i + vec2<f32>(1.0, 1.0)), u.x),
        u.y
    );
}

fn fbm(p: vec2<f32>) -> f32 {
    var value = 0.0;
    var amplitude = 0.5;
    var q = p;
    for (var octave = 0; octave < 4; octave = octave + 1) {
        value += amplitude * value_noise(q);
        q = q * 2.03 + vec2<f32>(1.7, 9.2);
        amplitude *= 0.5;
    }
    return value;
}

fn sky_colour(direction: vec3<f32>) -> vec3<f32> {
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
    var colour = mix(mix(c00, c10, fs), mix(c01, c11, fs), fr);

    // Clouds: projected on a plane above the viewer, stronger towards the
    // zenith, faded near the horizon.
    let cloud_uv = direction.xz / max(direction.y + 0.25, 0.15) * 1.6;
    let cloud = smoothstep(0.5, 0.85, fbm(cloud_uv)) * smoothstep(0.02, 0.3, elevation);
    colour = mix(colour, vec3<f32>(0.85), cloud * 0.35);

    // Stars: a hashed direction, only where the sky is dark.
    let darkness = 1.0 - clamp(dot(colour, vec3<f32>(0.333)), 0.0, 1.0);
    let star_cell = floor(direction * 260.0);
    let star_hash = hash2(star_cell.xz + star_cell.y);
    let star = smoothstep(0.9975, 1.0, star_hash) * darkness * darkness;
    colour += vec3<f32>(star);

    // Sun disc and halo around the first light direction.
    let sun_dir = normalize(scene.light0_dir.xyz);
    let sun_dot = max(dot(direction, sun_dir), 0.0);
    let disc = smoothstep(0.9996, 0.9999, sun_dot);
    let halo = pow(sun_dot, 256.0) * 0.6 + pow(sun_dot, 16.0) * 0.06;
    colour += scene.sun.rgb * (disc * 1.4 + halo * scene.sun.a);
    return colour;
}

struct SkyFrag {
    @location(0) color: vec4<f32>,
    @location(1) normal: vec4<f32>,
    @location(2) ssr_color: vec4<f32>,
};

@fragment
fn fs_sky(in: SkyOut) -> SkyFrag {
    let far = scene.inv_view_proj * vec4<f32>(in.ndc, 1.0, 1.0);
    let direction = normalize(far.xyz / far.w - scene.camera_pos.xyz);
    var out: SkyFrag;
    out.color = vec4<f32>(sky_colour(direction), 1.0);
    // The pass clears the normal target to this same flat value.
    out.normal = vec4<f32>(0.5, 0.5, 1.0, 1.0);
    out.ssr_color = out.color;
    return out;
}
