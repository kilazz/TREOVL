// Terrain shader for Overlord heightfields.
//
// The diffuse lookup is baked into a texture per grid cell, so the terrain
// draws with ordinary bilinear UVs. Lighting follows the shipped
// `ps_PrimarySoil` / `vs_CliffSoil` shaders from System.psp:
//
//   diffuse = tex2D(Texels0, TEXCOORD)
//   normal  = reconstruct BC5-style normal map (Texels2) against the vertex
//             normal, then renormalize
//   color   = 4 * COLOR.w * (DL0 + DL1 + tex2Dproj(Texels1, TEXCOORD1) + spec)
//             * diffuse
//
// TEXCOORD is not present in the OMP terrain chunk, so the bake supplies it.
// Texels1 is a runtime lightmap render target with no on-disk asset; here its
// additive slot is filled by projecting the shadow map through the scene's
// light matrix (the same mul(position, TM) + tex2Dproj shape as the game).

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
    // Editor-controlled lightmap UV transform.
    lightmap_uv: vec4<f32>, // scale_u, scale_v, offset_u, offset_v
    lightmap_extra: vec4<f32>, // rotation, intensity, ambient, flip_v
    mask_debug0: vec4<f32>, // SoilMask scaleU/V, offsetU/V
    mask_debug1: vec4<f32>, // rotation, flags, 0, 0
    tile_debug0: vec4<f32>, // TileIndex R/G/B scale
    tile_debug1: vec4<f32>, // TileIndex R/G/B offset
    light0_dir: vec4<f32>,   // xyz: first light direction
    light0_color: vec4<f32>, // rgb: first light colour
    light1_dir: vec4<f32>,   // xyz: second light direction
    light1_color: vec4<f32>, // rgb: second light colour
    ambient: vec4<f32>,      // rgb: ambient colour
    fog: vec4<f32>,          // rgb: fog colour, a: fog start
    fog_params: vec4<f32>,   // x: fog end, y: fog enabled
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
@group(1) @binding(2)
var t_normal: texture_2d<f32>;
@group(1) @binding(3)
var s_normal: sampler;
// Atlas of the terrain texture set, bound in place of the unused mask slot.
@group(1) @binding(4)
var t_atlas: texture_2d<f32>;

// Terrain uses the mesh pipeline layout; only the projected-lightmap inputs
// are declared here. Group 2 also carries AO/env/point-shadow bindings which
// this shader does not read.
@group(2) @binding(0)
var shadow_map: texture_depth_2d;
@group(2) @binding(1)
var shadow_sampler: sampler_comparison;

// On-disk lightmap from OMP field 0x25, one 4-bit value per grid vertex.
@group(3) @binding(0)
var t_lightmap: texture_2d<f32>;
@group(3) @binding(1)
var s_lightmap: sampler;
@group(3) @binding(2)
var<storage, read> tile_debug: array<u32>;
// 2x2 atlas of the B1..B4 cliff diffuse textures.
@group(3) @binding(3)
var t_side: texture_2d<f32>;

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
    @location(1) tex_coords: vec2<f32>,
    @location(2) world_pos: vec3<f32>,
    @location(3) cell: vec4<f32>,
    @location(6) @interpolate(flat) vertex_index: u32,
};

@vertex
fn vs_terrain(
    model: VertexInput,
    @builtin(vertex_index) vidx: u32,
) -> VertexOutput {
    var out: VertexOutput;
    // Terrain vertices are baked into world space; convert the baked Z-up
    // basis to the Y-up camera basis, same as the mesh vertex shader.
    let world_pos = vec3<f32>(model.position.x, -model.position.z, model.position.y);
    let world_norm = vec3<f32>(model.normal.x, -model.normal.z, model.normal.y);
    out.clip_position = scene.view_proj * vec4<f32>(world_pos, 1.0);
    out.world_normal = normalize(world_norm + vec3<f32>(0.0001, 0.0, 0.0));
    out.tex_coords = model.tex_coords;
    out.world_pos = world_pos;
    // Interpolated per-cell data: main tile, cliff tile, side slot, ground.
    out.cell = model.weights;
    out.vertex_index = vidx;
    return out;
}

/// Exact normal reconstruction from `ps_PrimarySoil` (shader lines
/// `t1 = tex2D(Texels2, uv).yw; t2 = 2*(t1-0.5); ...`). The game's terrain
/// normal map is a two-channel (G/A) encoding; TREOVL currently binds a
/// neutral map, so `g` is 0.5 and the reconstruction reduces to the vertex
/// normal until a terrain normal atlas is authored.
fn soil_normal(n: vec3<f32>, uv: vec2<f32>) -> vec3<f32> {
    let g = textureSample(t_normal, s_normal, uv).y;
    let t1 = vec2<f32>(g, 0.5);
    let t2 = 2.0 * (t1 - vec2<f32>(0.5));
    let t3 = sqrt(max(dot(t2, -t2) + 1.0, 0.0));
    let t4 = -2.0 * (t1.yx - vec2<f32>(0.5)) + t3 * n.xz;
    let t5 = t3 * n.y;
    return normalize(vec3<f32>(t4.x, t5, t4.y) + vec3<f32>(0.000001));
}

struct FragOut {
    @location(0) color: vec4<f32>,
    @location(1) normal: vec4<f32>,
    @location(2) ssr_color: vec4<f32>,
};

@fragment
fn fs_terrain(in: VertexOutput) -> FragOut {
    let debug = u32(scene.cascade.w);
    if debug == 14u || debug == 15u {
        let c = vec3<f32>(select(0.0, 1.0, debug == 15u));
        var solid: FragOut;
        solid.color = vec4<f32>(c, 1.0);
        solid.normal = vec4<f32>(0.5, 0.5, 1.0, 1.0);
        solid.ssr_color = solid.color;
        return solid;
    }
    // Screen-resolution terrain texturing (TowerHeart `terrainCellColour`):
    // the per-cell tile indices arrive interpolated from the vertices, so the
    // 4x4 atlas is sampled with world-space UVs instead of the 8 texel/unit
    // bake. The baked texture stays for the debug views.
    let ground = clamp(in.cell.w, 0.0, 1.0);
    let main_tile = u32(round(in.cell.x)) & 15u;
    let side_slot = u32(round(in.cell.z)) & 3u;
    let tile_uv = vec2<f32>(f32(main_tile & 3u), f32(main_tile >> 2u));
    let ground_uv = (tile_uv + fract(in.world_pos.xz / 4.0)) * 0.25;
    let ground_colour = textureSample(t_atlas, s_diffuse, ground_uv).rgb;
    let side_uv = (vec2<f32>(f32(side_slot % 2u), f32(side_slot / 2u))
        + vec2<f32>(fract(in.world_pos.x / 8.0), fract(-in.world_pos.y / 8.0))) * 0.5;
    let side_colour = textureSample(t_side, s_diffuse, side_uv).rgb;
    let t0 = vec4<f32>(mix(ground_colour, side_colour, 1.0 - ground), 1.0);
    let n = soil_normal(normalize(in.world_normal), in.tex_coords);

    // DL[0] / DL[1] in the shipped pixel shader. The directions and colours
    // come from the map environment preset, shared with the mesh shader.
    let key_dir = normalize(scene.light0_dir.xyz);
    let fill_dir = normalize(scene.light1_dir.xyz);
    let dl0 = saturate(dot(n, key_dir)) * scene.light0_color.rgb;
    let dl1 = saturate(dot(n, fill_dir)) * scene.light1_color.rgb;

    // Additive lightmap slot. The shipped shader projects Texels1 with TM
    // (mul(position, TM) + tex2Dproj); the OMP stores this map in field 0x25
    // on the same 512x512 grid as the terrain, so the authored UV is directly
    // usable. Levels without field 0x25 bind a neutral white map.
    // Editor-controlled transform: rotate around the tile centre, then scale,
    // offset and optionally flip V. The sampler repeats, so scale > 1 tiles.
    let centred = in.tex_coords - vec2<f32>(0.5);
    let angle = scene.lightmap_extra.x;
    let rotated = vec2<f32>(
        centred.x * cos(angle) - centred.y * sin(angle),
        centred.x * sin(angle) + centred.y * cos(angle),
    );
    var lm_uv = rotated * scene.lightmap_uv.xy + vec2<f32>(0.5) + scene.lightmap_uv.zw;
    // lightmap_extra.w is a bit field: bit 0 = flip V, bit 1 = invert colors.
    let flags = u32(scene.lightmap_extra.w);
    if (flags & 1u) != 0u {
        lm_uv.y = 1.0 - lm_uv.y;
    }
    var lm = textureSampleLevel(t_lightmap, s_lightmap, lm_uv, 0.0).r;
    if (flags & 2u) != 0u {
        lm = 1.0 - lm;
    }
    let t13 = vec3<f32>(scene.lightmap_extra.z + scene.lightmap_extra.y * lm);

    let view_dir = normalize(scene.camera_pos.xyz - in.world_pos);
    let half_vec = normalize(2.0 * dot(n, key_dir) * -n + key_dir);
    let spec = pow(saturate(dot(half_vec, view_dir)), 16.0) * t0.a * 0.954929650;

    // Point lights from the level entities, the same falloff the mesh shader
    // uses so objects and terrain agree (the uploader keeps the nearest 8).
    var point_light = vec3<f32>(0.0);
    for (var li = 0u; li < u32(scene.point_meta.x); li = li + 1u) {
        let light = scene.point_positions[li];
        let color = scene.point_colors[li];
        let delta = light.xyz - in.world_pos;
        let dist = length(delta);
        let radius = max(light.w, 0.5);
        let attenuation = 1.0 / (1.0 + (dist / radius) * (dist / radius));
        let ndl = max(dot(n, delta / max(dist, 1e-4)), 0.0);
        point_light += ndl * color.rgb * color.a * attenuation;
    }

    // COLOR.w is a per-vertex light attenuation authored in the game's
    // terrain stream; the OMP chunk stores splat indices there instead.
    // 0.14 keeps the previous overall exposure (4 * 0.14 ~ 0.56).
    let color_w = 0.14;
    let shaded = 4.0 * color_w * (dl0 + dl1 + t13 + vec3<f32>(spec) + point_light)
        * t0.rgb * scene.extras.x;

    // Debug view 13: show the soil/cliff mask (field 0x25) in grayscale with
    // the same LM scale/offset/rotation/flip/invert the lighting term uses,
    // so the sliders can be tuned while looking at the raw map.
    let debug_id = u32(scene.cascade.w);
    if debug_id >= 17u {
        var color = vec3<f32>(0.0);
        if debug_id == 17u {
            color = t0.rgb;
        } else if debug_id == 18u {
            color = (dl0 + dl1 + t13 + vec3<f32>(spec)) * 0.25;
        } else if debug_id == 19u {
            let packed = tile_debug[in.vertex_index];
            color = vec3<f32>(
                f32(packed & 15u) / 15.0,
                f32((packed >> 16u) & 15u) / 15.0,
                f32((packed >> 8u) & 15u) / 15.0,
            ) * scene.tile_debug0.xyz + scene.tile_debug1.xyz;
        }
        var dbg_out: FragOut;
        dbg_out.color = vec4<f32>(color, 1.0);
        dbg_out.normal = vec4<f32>(n * 0.5 + vec3<f32>(0.5), 1.0);
        dbg_out.ssr_color = dbg_out.color;
        return dbg_out;
    }
    if debug_id == 13u || debug_id == 16u {
        // Dedicated MSK controls, independent of the LM lighting sliders.
        let m_centred = in.tex_coords - vec2<f32>(0.5);
        let m_angle = scene.mask_debug1.x;
        let m_rot = vec2<f32>(
            m_centred.x * cos(m_angle) - m_centred.y * sin(m_angle),
            m_centred.x * sin(m_angle) + m_centred.y * cos(m_angle),
        );
        var m_uv = m_rot * scene.mask_debug0.xy + vec2<f32>(0.5) + scene.mask_debug0.zw;
        let m_flags = u32(scene.mask_debug1.y);
        if (m_flags & 1u) != 0u {
            m_uv.y = 1.0 - m_uv.y;
        }
        let sampled = textureSampleLevel(t_lightmap, s_lightmap, m_uv, 0.0).r;
        var mask = sampled;
        if (m_flags & 2u) != 0u {
            mask = 1.0 - sampled;
        }
        // 16 shows the semantic choice: green = base soil, red = cliff, mixed
        // values are the actual blend weight fed to the bake.
        var color = vec3<f32>(mask);
        if debug_id == 16u {
            color = mix(vec3<f32>(0.1, 0.8, 0.2), vec3<f32>(0.9, 0.2, 0.15), mask);
        }
        var dbg_out: FragOut;
        dbg_out.color = vec4<f32>(color, 1.0);
        dbg_out.normal = vec4<f32>(0.5, 0.5, 1.0, 1.0);
        dbg_out.ssr_color = dbg_out.color;
        return dbg_out;
    }

    // Remaining Buf modes use the same semantics as mesh.wgsl so terrain can
    // be inspected with the whole debug toolbar, not just soil/cliff masks.
    if debug_id >= 1u && debug_id <= 12u {
        var color = shaded;
        if debug_id == 1u || debug_id == 2u || debug_id == 12u {
            color = n * 0.5 + vec3<f32>(0.5);
        } else if debug_id == 3u {
            color = normalize(vec3<f32>(n.z, 0.0, -n.x)) * 0.5 + vec3<f32>(0.5);
        } else if debug_id == 4u {
            let near = max(scene.point_meta.z, 0.0001);
            let far = max(scene.point_meta.w, near + 0.001);
            let d = in.clip_position.z / in.clip_position.w;
            let linear = near * far / max(far - d * (far - near), 0.0001);
            color = vec3<f32>(clamp(linear / 200.0, 0.0, 1.0));
        } else if debug_id == 5u || debug_id == 6u || debug_id == 7u {
            color = vec3<f32>(1.0);
        } else if debug_id == 9u {
            color = vec3<f32>(0.5);
        }
        var dbg_out: FragOut;
        dbg_out.color = vec4<f32>(color, 1.0);
        dbg_out.normal = vec4<f32>(n * 0.5 + vec3<f32>(0.5), 1.0);
        dbg_out.ssr_color = dbg_out.color;
        return dbg_out;
    }

    var out: FragOut;
    var color = shaded;
    if (scene.fog_params.y > 0.5) {
        let fog_dist = length(scene.camera_pos.xyz - in.world_pos);
        let fog_t = clamp(
            (fog_dist - scene.fog.w) / max(scene.fog_params.x - scene.fog.w, 1e-3),
            0.0,
            1.0
        );
        color = mix(color, scene.fog.rgb, fog_t);
    }
    out.color = vec4<f32>(color, 1.0);
    out.normal = vec4<f32>(n * 0.5 + vec3<f32>(0.5), 1.0);
    out.ssr_color = vec4<f32>(shaded, 1.0);
    return out;
}
