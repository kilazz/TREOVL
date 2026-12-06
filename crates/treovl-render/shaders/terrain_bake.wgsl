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
    /// Mip level of the atlas that matches one output texel (f32 bits).
    lod_bits: u32,
    // Packed into the pad u32s of the 80-byte uniform: side atlas width,
    // height and whether a real B1..B4 atlas was supplied.
    // (declared below via the original _pad fields)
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
@group(0) @binding(6)
var side_atlas: texture_2d<f32>;

fn mirror(v: f32, cell: f32) -> f32 {
    let period = 2.0 * cell;
    let t = (v % period + period) % period / cell;
    return select(t, 2.0 - t, t > 1.0);
}

fn tile_pixel(world: vec2<f32>, index: u32) -> vec3<f32> {
    let tile = clamp(index, 0u, 15u);
    let tx = f32(tile % 4u);
    let ty = f32(tile / 4u);
    // One ground atlas tile covers four world units: half a period per cell.
    let cell = 2.0;
    let u = (tx + 0.004 + mirror(world.x, cell) * 0.992) / 4.0;
    let v = (ty + 0.004 + mirror(world.y, cell) * 0.992) / 4.0;
    let lod = bitcast<f32>(params.lod_bits);
    return textureSampleLevel(atlas, soil_sampler, vec2<f32>(u, v), lod).rgb;
}

fn side_pixel(index: u32, world: vec2<f32>) -> vec3<f32> {
    // The four B1..B4 diffuse textures are composed into a 2x2 atlas.
    let tile = max(params._pad0 / 2u, 1u);
    // Cliff faces repeat every eight world units (TowerHeart side span).
    let u = fract(world.x / 8.0);
    let v = fract(world.y / 8.0);
    let sx = min(u32(u * f32(tile)), tile - 1u);
    let sy = min(u32(v * f32(tile)), tile - 1u);
    let ox = (index % 2u) * tile + sx;
    let oy = (index / 2u) * tile + sy;
    return textureLoad(side_atlas, vec2<i32>(i32(ox), i32(oy)), 0).rgb;
}

fn side_index(t: u32) -> u32 {
    return (t >> 24u) & 3u;
}

fn is_ground(t: u32) -> bool {
    return ((t >> 31u) & 1u) != 0u;
}

fn decode(t: u32) -> vec3<f32> {
    // Full 4-bit cliff index, matching the TileIndex debug view. The old
    // single-bit decode forced cliff into 0/15 and always hit the empty black
    // atlas cell for mask=1 regions.
    return vec3<f32>(f32(t & 15u) / 15.0, f32((t >> 8u) & 15u) / 15.0, f32((t >> 16u) & 15u) / 15.0);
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
    let world = vec2<f32>(f32(gx) + fx, f32(gy) + fy);
    let authored_ground = is_ground(tiles[i00]);
    var blend = clamp(col.g, 0.0, 1.0);
    if !authored_ground {
        // The authored cell flag marks cliff faces; they never take a ground
        // atlas tile regardless of the soil-mask tuning.
        blend = 1.0;
    } else if params.use_mask != 0u {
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
    var b = tile_pixel(world, cliff);
    if params._pad2 != 0u && !authored_ground {
        b = side_pixel(side_index(tiles[i00]), world);
    }
    let rgb = mix(a, b, vec3<f32>(blend));
    textureStore(out_image, vec2<i32>(i32(gid.x), i32(gid.y)), vec4<f32>(rgb, 1.0));
}
