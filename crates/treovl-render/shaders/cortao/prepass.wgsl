// CORTAO reference implementation v1.0.3, MIT, ported from GLSL to WGSL
//
// Source: src/shaders/CORTAOPrepass.h + reference/glsl/CORTAOPrepassReference.glsl
// Configuration of the reference wrapper: CORTAO_GLSL=1, CORTAO_PERSPECTIVE_PROJECTION=1,
// CORTAO_16_BIT=0, CORTAO_PACKED_NORMAL_BITS=10. All of those are hard-coded below.
//
// Deviations from the GLSL reference (WGSL limitations), all documented here:
//  * No preprocessor includes: the CORTAOBase.h helpers are reproduced as WGSL fns.
//  * No push constants: CORTAOPrepassParameters is a uniform buffer at @group(0) @binding(10).
//  * WGSL has no arrays of storage textures. The GLSL `uimage2D[8] packedDataBufferMipmaps`
//    is exposed as EIGHT separate storage textures at bindings 2..9. This requires
//    maxStorageTexturesPerShaderStage >= 8 on the wgpu adapter.
//  * `cortao_unroll` has no WGSL equivalent; loops use constant bounds so the
//    compiler can unroll them.
//  * GLSL imageStore() into R32_UINT with uvec4(data,0,0,0) writes only .r;
//    WGSL textureStore() on r32uint likewise only stores the first component.
//
// Entry point: `main`  (@compute @workgroup_size(8, 8, 1))
//
// Uniform layout — CORTAOPrepassParameters, #[repr(C)], 32 bytes, field order/sizes:
//   offset 0  u32   packedResolution   (width | height << 16)
//   offset 4  f32   depthScale
//   offset 8  f32   depthOffset
//   offset 12 u32   randomSeed
//   offset 16 u32   mipCount
//   offset 20 u32   _padding0
//   offset 24 u32   _padding1
//   offset 28 u32   _padding2
//
// Bind group 0:
//   binding 0  texture_depth_2d              depthBuffer
//   binding 1  texture_2d<f32>               normalBuffer
//   binding 2  texture_storage_2d<r32uint, write>  packed mip 0
//   binding 3  texture_storage_2d<r32uint, write>  packed mip 1
//   binding 4  texture_storage_2d<r32uint, write>  packed mip 2
//   binding 5  texture_storage_2d<r32uint, write>  packed mip 3
//   binding 6  texture_storage_2d<r32uint, write>  packed mip 4
//   binding 7  texture_storage_2d<r32uint, write>  packed mip 5
//   binding 8  texture_storage_2d<r32uint, write>  packed mip 6
//   binding 9  texture_storage_2d<r32uint, write>  packed mip 7
//   binding 10 uniform                        CORTAOPrepassParameters

const CORTAO_PI: f32 = 3.1415926535897932384626433832795;
const CORTAO_PI2: f32 = 6.283185307179586476925286766559;
const CORTAO_GOLDEN_ANGLE: f32 = 2.3999632297286533222315555066336;

const CORTAO_PACKED_NORMAL_BITS: u32 = 10u;

struct CORTAOPrepassParameters {
    packedResolution: u32,
    depthScale: f32,
    depthOffset: f32,
    randomSeed: u32,

    mipCount: u32,
    _padding0: u32,
    _padding1: u32,
    _padding2: u32,
}

@group(0) @binding(0) var depthBuffer: texture_depth_2d;
@group(0) @binding(1) var normalBuffer: texture_2d<f32>;

@group(0) @binding(2) var packedMip0: texture_storage_2d<r32uint, write>;
@group(0) @binding(3) var packedMip1: texture_storage_2d<r32uint, write>;
@group(0) @binding(4) var packedMip2: texture_storage_2d<r32uint, write>;
@group(0) @binding(5) var packedMip3: texture_storage_2d<r32uint, write>;
@group(0) @binding(6) var packedMip4: texture_storage_2d<r32uint, write>;
@group(0) @binding(7) var packedMip5: texture_storage_2d<r32uint, write>;
@group(0) @binding(8) var packedMip6: texture_storage_2d<r32uint, write>;
@group(0) @binding(9) var packedMip7: texture_storage_2d<r32uint, write>;

@group(0) @binding(10) var<uniform> params: CORTAOPrepassParameters;

// ----------------------------------------------------------------------------
// CORTAOBase.h helper translations
// ----------------------------------------------------------------------------

fn cortao_seed(coords: vec2<u32>) -> u32 {
    // 1719413*929 = 1597334677, 140473*2467*11 = 3812015801 (both fit in u32).
    let q = coords * vec2<u32>(1597334677u, 3812015801u);
    return q.x ^ q.y;
}

fn cortao_hash(n: u32) -> u32 {
    return n * (n ^ (n >> 15u));
}

fn cortao_hash2(n: vec2<u32>) -> vec2<u32> {
    return n * (n ^ (n >> vec2<u32>(15u, 15u)));
}

fn cortao_unpack16(x: u32) -> vec2<u32> {
    return vec2<u32>(x & 0xFFFFu, x >> 16u);
}

fn cortao_getResolution(packedResolution: u32) -> vec2<u32> {
    return cortao_unpack16(packedResolution);
}

fn cortao_float_to_uint(f: f32) -> u32 {
    return bitcast<u32>(f);
}

fn cortao_encodeNormal(normal: vec3<f32>, dither: vec2<f32>) -> u32 {
    let bitsPerComponent: u32 = CORTAO_PACKED_NORMAL_BITS / 2u;
    let componentMask: u32 = (1u << bitsPerComponent) - 1u;
    let componentMax: u32 = componentMask >> 1u;

    let encodedNormal = normal.xy * inverseSqrt(fma(normal.z, 2.0, 2.0));
    let values = vec2<i32>(floor(fma(encodedNormal, vec2<f32>(f32(componentMax), f32(componentMax)), dither)));

    return (u32(values.x) & componentMask) | ((u32(values.y) & componentMask) << bitsPerComponent);
}

// ----------------------------------------------------------------------------
// Input / output callbacks of the GLSL reference wrapper
// ----------------------------------------------------------------------------

fn cortao_loadDepth(pixelCoords: vec2<i32>) -> f32 {
    return textureLoad(depthBuffer, pixelCoords, 0);
}

fn cortao_loadNormal(pixelCoords: vec2<i32>) -> vec3<f32> {
    return textureLoad(normalBuffer, pixelCoords, 0).xyz;
}

fn cortao_writePackedData(pixelCoords: vec2<i32>, mipLevel: u32, data: u32) {
    let value = vec4<u32>(data, 0u, 0u, 0u);
    switch (mipLevel) {
        case 0u: { textureStore(packedMip0, pixelCoords, value); }
        case 1u: { textureStore(packedMip1, pixelCoords, value); }
        case 2u: { textureStore(packedMip2, pixelCoords, value); }
        case 3u: { textureStore(packedMip3, pixelCoords, value); }
        case 4u: { textureStore(packedMip4, pixelCoords, value); }
        case 5u: { textureStore(packedMip5, pixelCoords, value); }
        case 6u: { textureStore(packedMip6, pixelCoords, value); }
        case 7u: { textureStore(packedMip7, pixelCoords, value); }
        default: { }
    }
}

// ----------------------------------------------------------------------------
// CORTAOPrepass.h
// ----------------------------------------------------------------------------

fn cortao_prepass(globalPixelCoords: vec2<u32>) {
    var pixelCoords = globalPixelCoords;

    // Out-of-bounds early out.
    var resolution = cortao_getResolution(params.packedResolution);
    if (pixelCoords.x >= resolution.x || pixelCoords.y >= resolution.y) {
        return;
    }

    let depth = cortao_loadDepth(vec2<i32>(pixelCoords));

    var packedData: u32 = 0u;

    // Handles both standard and inverted depth (depthScale < 0).
    let skyBoxDepth = select(0.0, 1.0, params.depthScale < 0.0);
    if (depth != skyBoxDepth) {
        // CORTAO_PERSPECTIVE_PROJECTION == 1
        let linearDepth = 1.0 / fma(depth, params.depthScale, params.depthOffset);

        let normal = cortao_loadNormal(vec2<i32>(pixelCoords));

        let seed = cortao_hash(cortao_seed(pixelCoords) + params.randomSeed);
        let dither = vec2<f32>(cortao_unpack16(seed)) * (1.0 / f32(0xFFFFu));
        let mask = (1u << CORTAO_PACKED_NORMAL_BITS) - 1u;
        let packedNormal = cortao_encodeNormal(normal, dither);

        packedData = (cortao_float_to_uint(linearDepth) & ~mask) | (packedNormal & mask);
    }

    cortao_writePackedData(vec2<i32>(pixelCoords), 0u, packedData);

    for (var mipLevel: u32 = 1u; mipLevel < 8u; mipLevel = mipLevel + 1u) {
        let nextCoords = pixelCoords >> vec2<u32>(1u, 1u);

        let dither = vec2<u32>(params.randomSeed, params.randomSeed) >>
            vec2<u32>(mipLevel * 2u, mipLevel * 2u + 1u);

        let wrongPixel = (((pixelCoords.x ^ nextCoords.y ^ dither.x) |
                           (pixelCoords.y ^ nextCoords.x ^ dither.y)) & 1u) != 0u;

        pixelCoords = nextCoords;
        resolution = max(resolution >> vec2<u32>(1u, 1u), vec2<u32>(1u, 1u));

        if (mipLevel >= params.mipCount || wrongPixel ||
            pixelCoords.x >= resolution.x || pixelCoords.y >= resolution.y) {
            return;
        }

        cortao_writePackedData(vec2<i32>(pixelCoords), mipLevel, packedData);
    }
}

@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) globalId: vec3<u32>) {
    cortao_prepass(globalId.xy);
}
