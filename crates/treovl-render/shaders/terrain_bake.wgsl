// Bake terrain tile selection on the GPU. Input tile indices come from the
// vertex colours; the 4x4 atlas is sampled with a mirrored repeat inside each
// tile. Output is a diffuse image that terrain.wgsl samples with ordinary UVs.

struct Params {
    grid_w: u32,
    grid_h: u32,
    atlas_w: u32,
    atlas_h: u32,
    /// Output pixels per terrain grid cell (bake resolution).
    scale: u32,
    _pad0: u32,
    _pad1: u32,
    _pad2: u32,
    /// Optional soil mask transform, identical to the terrain LM controls.
    lm_uv: vec4<f32>,
    lm_extra: vec4<f32>,
    use_mask: u32,
};

@group(0) @binding(0)
var atlas: texture_2d<f32>;
@group(0) @binding(1)
var<storage, read> tiles: array<u32>;
@group(0) @binding(2)
var out_image: texture_storage_2d<rgba8unorm, write>;
@group(0) @binding(3)
var<uniform> params: Params;
@group(0) @binding(4)
var soil_mask: texture_2d<f32>;
@group(0) @binding(5)
var soil_sampler: sampler;

fn mirror(v: f32, cell: f32) -> f32 {
    let period = 2.0 * cell;
    let t = (v % period + period) % period / cell;
    return select(t, 2.0 - t, t > 1.0);
}

fn tile_pixel(world: vec2<f32>, index: u32) -> vec3<f32> {
    let tile = clamp(index, 0u, 15u);
    let tx = f32(tile % 4u);
    let ty = f32(tile / 4u);
    let cell = 64.0;
    let u = (tx + 0.004 + mirror(world.x, cell) * 0.992) / 4.0;
    let v = (ty + 0.004 + mirror(world.y, cell) * 0.992) / 4.0;
    let x = min(u32(u * f32(params.atlas_w)), params.atlas_w - 1u);
    let y = min(u32(v * f32(params.atlas_h)), params.atlas_h - 1u);
    let rgb = textureLoad(atlas, vec2<i32>(i32(x), i32(y)), 0).rgb;
    // Several atlas cells in shipped terrain textures are empty (0,16,0).
    // Fall back to tile 0's colour at the same world position so those slots
    // do not punch black holes in the heightfield.
    if max(rgb.r, max(rgb.g, rgb.b)) < 0.06 {
        let fu = (0.004 + mirror(world.x, cell) * 0.992) / 4.0;
        let fv = (0.004 + mirror(world.y, cell) * 0.992) / 4.0;
        let fx = min(u32(fu * f32(params.atlas_w)), params.atlas_w - 1u);
        let fy = min(u32(fv * f32(params.atlas_h)), params.atlas_h - 1u);
        return textureLoad(atlas, vec2<i32>(i32(fx), i32(fy)), 0).rgb;
    }
    return rgb;
}

fn decode(t: u32) -> vec3<f32> {
    return vec3<f32>(f32(t & 15u) / 15.0, f32((t >> 8u) & 15u) / 15.0, f32((t >> 16u) & 1u));
}

@compute @workgroup_size(8, 8)
fn bake(@builtin(global_invocation_id) gid: vec3<u32>) {
    if gid.x >= params.grid_w * params.scale || gid.y >= params.grid_h * params.scale {
        return;
    }
    let gx = gid.x / params.scale;
    let gy = gid.y / params.scale;
    let fx = f32(gid.x % params.scale) / f32(params.scale);
    let fy = f32(gid.y % params.scale) / f32(params.scale);
    let x1 = min(gx + 1u, params.grid_w - 1u);
    let y1 = min(gy + 1u, params.grid_h - 1u);
    let i00 = gy * params.grid_w + gx;
    let i10 = gy * params.grid_w + x1;
    let i01 = y1 * params.grid_w + gx;
    let i11 = y1 * params.grid_w + x1;

    let c00 = decode(tiles[i00]);
    let c10 = decode(tiles[i10]);
    let c01 = decode(tiles[i01]);
    let c11 = decode(tiles[i11]);
    let top = mix(c00, c10, vec3<f32>(fx));
    let bottom = mix(c01, c11, vec3<f32>(fx));
    let col = mix(top, bottom, vec3<f32>(fy));
    let main = u32(round(col.r * 15.0));
    let cliff = u32(round(col.b * 15.0));
    let world = vec2<f32>(f32(gx) + fx, f32(gy) + fy) * 2.0;
    var blend = clamp(col.g, 0.0, 1.0);
    if params.use_mask != 0u {
        // Sample the authored soil/cliff mask with the same scale/offset/
        // rotation the LM controls apply to the debug and lighting views.
        let uv = vec2<f32>(
            (f32(gx) + fx) / f32(params.grid_w),
            (f32(gy) + fy) / f32(params.grid_h),
        );
        let centred = uv - vec2<f32>(0.5);
        let angle = params.lm_extra.x;
        let rotated = vec2<f32>(
            centred.x * cos(angle) - centred.y * sin(angle),
            centred.x * sin(angle) + centred.y * cos(angle),
        );
        var mask_uv = rotated * params.lm_uv.xy + vec2<f32>(0.5) + params.lm_uv.zw;
        let flags = u32(params.lm_extra.w);
        if (flags & 1u) != 0u {
            mask_uv.y = 1.0 - mask_uv.y;
        }
        var mask = textureSampleLevel(soil_mask, soil_sampler, mask_uv, 0.0).r;
        if (flags & 2u) != 0u {
            mask = 1.0 - mask;
        }
        blend = clamp(mask, 0.0, 1.0);
    }
    let a = tile_pixel(world, main);
    let b = tile_pixel(world, cliff);
    let rgb = mix(a, b, vec3<f32>(blend));
    textureStore(out_image, vec2<i32>(i32(gid.x), i32(gid.y)), vec4<f32>(rgb, 1.0));
}
