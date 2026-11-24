// CORTAO reference implementation v1.0.3, MIT, ported from GLSL to WGSL
//
// Source: src/shaders/CORTAOFilterPass.h + reference/glsl/CORTAOFilterPassBentNormalReference.glsl
// Reference configuration reproduced here (was #defines in the wrapper):
//   CORTAO_GLSL=1, CORTAO_PERSPECTIVE_PROJECTION=1, CORTAO_FILTER_BENT_NORMAL=1,
//   CORTAO_LARGE_FILTER=1, CORTAO_FILTER_SYMMETRY=1.
//
// Deviations from the GLSL reference (WGSL limitations), all documented here:
//  * No preprocessor includes or push constants: CORTAOBase.h/CORTAOFilterPass.h
//    helpers are WGSL fns; parameters are a uniform buffer at binding 2.
//  * CORTAO_16_BIT=1 in the GLSL filter wrapper, but f16 is optional in wgpu 30.
//    All arithmetic is done in f32 instead; formulas/constants are unchanged.
//  * WGSL has no textureGather for integer textures (and gather offsets must be
//    compile-time constants). `textureGatherOffset` is emulated with four
//    textureLoad calls with CLAMP_TO_BORDER behaviour (out of bounds -> 0u),
//    preserving GLSL's component order: (i,j+1), (i+1,j+1), (i+1,j), (i,j).
//  * GLSL unpackSnorm4x8 is implemented explicitly.
//  * `cortao_unroll` has no WGSL equivalent.
//
// Entry point: `main`  (@compute @workgroup_size(8, 8, 1))
//
// Uniform layout — CORTAOFilterPassParameters, #[repr(C)], C size 12 bytes;
// WGSL uniform structs are padded to 16 bytes, so field 4 is explicit padding
// (the Rust side must supply a 16-byte buffer; first 12 bytes match the C struct):
//   offset 0  u32   packedResolution  (width | height << 16)
//   offset 4  f32   depthSensitivity
//   offset 8  f32   normalSensitivity
//   offset 12 u32   _padding0         (WGSL uniform alignment padding)
//
// Bind group 0:
//   binding 0  texture_2d<u32>       packed R32_UINT mip chain (mip 0 gathered)
//   binding 1  texture_2d<u32>       SSAO buffer, R32_UINT (packed R8G8B8A8_SNORM)
//   binding 2  uniform                CORTAOFilterPassParameters
//   binding 3  texture_storage_2d<rgba8snorm, write>  outputBuffer

const CORTAO_PACKED_NORMAL_BITS: u32 = 10u;

struct CORTAOFilterPassParameters {
    packedResolution: u32,
    depthSensitivity: f32,
    normalSensitivity: f32,
    _padding0: u32,
}

struct CORTAOWeightParams {
    depthMul: vec4<f32>,
    depthOffset: f32,
    deltaX: vec4<f32>,
    deltaY: vec4<f32>,

    centerNormalX: vec4<i32>,
    centerNormalY: vec4<i32>,

    normalErrorMul: f32,
}

@group(0) @binding(0) var packedDataBuffer: texture_2d<u32>;
@group(0) @binding(1) var ssaoBuffer: texture_2d<u32>;
@group(0) @binding(2) var<uniform> params: CORTAOFilterPassParameters;
@group(0) @binding(3) var outputBuffer: texture_storage_2d<rgba8snorm, write>;

// ----------------------------------------------------------------------------
// CORTAOBase.h helpers
// ----------------------------------------------------------------------------

fn cortao_unpack16(x: u32) -> vec2<u32> {
    return vec2<u32>(x & 0xFFFFu, x >> 16u);
}

fn cortao_getResolution(packedResolution: u32) -> vec2<u32> {
    return cortao_unpack16(packedResolution);
}

fn unpackSnorm4x8(packed: u32) -> vec4<f32> {
    let x = i32(packed << 24u) >> 24u;
    let y = i32(packed << 16u) >> 24u;
    let z = i32(packed << 8u) >> 24u;
    let w = i32(packed) >> 24u;
    return clamp(vec4<f32>(f32(x), f32(y), f32(z), f32(w)) / 127.0,
                 vec4<f32>(-1.0), vec4<f32>(1.0));
}

// ----------------------------------------------------------------------------
// Input callbacks: textureGatherOffset emulation
// ----------------------------------------------------------------------------

fn loadPackedBorder(coord: vec2<i32>) -> u32 {
    let dims = vec2<i32>(textureDimensions(packedDataBuffer, 0));
    if (coord.x < 0 || coord.y < 0 || coord.x >= dims.x || coord.y >= dims.y) {
        return 0u; // nearestBorderSampler, transparent black
    }
    return textureLoad(packedDataBuffer, coord, 0).r;
}

fn loadSsaoBorder(coord: vec2<i32>) -> u32 {
    let dims = vec2<i32>(textureDimensions(ssaoBuffer, 0));
    if (coord.x < 0 || coord.y < 0 || coord.x >= dims.x || coord.y >= dims.y) {
        return 0u;
    }
    return textureLoad(ssaoBuffer, coord, 0).r;
}

// Returns GLSL textureGather's order: (i,j+1), (i+1,j+1), (i+1,j), (i,j).
fn gatherBaseCoords(texCoords: vec2<f32>, offset: vec2<i32>, dims: vec2<i32>) -> vec2<i32> {
    return vec2<i32>(floor(texCoords * vec2<f32>(dims) - vec2<f32>(0.5))) + offset;
}

fn cortao_gatherPackedData(texCoords: vec2<f32>, offset: vec2<i32>) -> vec4<u32> {
    let ij = gatherBaseCoords(texCoords, offset, vec2<i32>(textureDimensions(packedDataBuffer, 0)));
    return vec4<u32>(
        loadPackedBorder(ij + vec2<i32>(0, 1)),
        loadPackedBorder(ij + vec2<i32>(1, 1)),
        loadPackedBorder(ij + vec2<i32>(1, 0)),
        loadPackedBorder(ij + vec2<i32>(0, 0))
    );
}

fn cortao_gatherSSAO(texCoords: vec2<f32>, offset: vec2<i32>) -> array<vec4<f32>, 4> {
    let ij = gatherBaseCoords(texCoords, offset, vec2<i32>(textureDimensions(ssaoBuffer, 0)));
    let p0 = loadSsaoBorder(ij + vec2<i32>(0, 1));
    let p1 = loadSsaoBorder(ij + vec2<i32>(1, 1));
    let p2 = loadSsaoBorder(ij + vec2<i32>(1, 0));
    let p3 = loadSsaoBorder(ij + vec2<i32>(0, 0));
    return array<vec4<f32>, 4>(
        unpackSnorm4x8(p0), unpackSnorm4x8(p1),
        unpackSnorm4x8(p2), unpackSnorm4x8(p3)
    );
}

// ----------------------------------------------------------------------------
// CORTAOFilterPass.h helpers
// ----------------------------------------------------------------------------

fn cortao_unpackNormalX(packedData: vec4<u32>) -> vec4<i32> {
    let normalBits: u32 = CORTAO_PACKED_NORMAL_BITS / 2u; // 5
    return (vec4<i32>(packedData) << vec4<u32>(32u - normalBits)) >> vec4<u32>(32u - normalBits);
}

fn cortao_unpackNormalY(packedData: vec4<u32>) -> vec4<i32> {
    let normalBits: u32 = CORTAO_PACKED_NORMAL_BITS / 2u;
    return (vec4<i32>(packedData) << vec4<u32>(32u - normalBits * 2u)) >> vec4<u32>(32u - normalBits);
}

fn calculateWeight(weightParams: CORTAOWeightParams, packedData: vec4<u32>, offset: vec2<i32>) -> vec4<f32> {
    let sampleDepth = fma(bitcast<vec4<f32>>(packedData), weightParams.depthMul,
                          vec4<f32>(weightParams.depthOffset));
    var error = abs(fma(weightParams.deltaX, vec4<f32>(vec4<i32>(offset.x)),
                        fma(weightParams.deltaY, vec4<f32>(vec4<i32>(offset.y)), sampleDepth)));

    let normalX = cortao_unpackNormalX(packedData) - weightParams.centerNormalX;
    let normalY = cortao_unpackNormalY(packedData) - weightParams.centerNormalY;
    let normalError = vec4<f32>(normalX * normalX + normalY * normalY); // no FMA in the reference
    error = fma(normalError, vec4<f32>(weightParams.normalErrorMul), error);

    return exp2(-error);
}

fn cortao_filterAccumulate(ssaoSum: ptr<function, array<vec4<f32>, 4>>,
                           texCoords: vec2<f32>, offset: vec2<i32>, weight: vec4<f32>) {
    let data = cortao_gatherSSAO(texCoords, offset);
    for (var i: u32 = 0u; i < 4u; i = i + 1u) {
        (*ssaoSum)[i] = fma(data[i], vec4<f32>(weight[i]), (*ssaoSum)[i]);
    }
}

fn cortao_filterPass(threadCoords: vec2<u32>) {
    let resolution = cortao_getResolution(params.packedResolution);

    let pixelCoords = (threadCoords << vec2<u32>(1u, 1u)) | vec2<u32>(1u, 1u);

    // ">" is correct: pixelCoords.x-1 is written as well.
    if (pixelCoords.x > resolution.x || pixelCoords.y > resolution.y) {
        return;
    }

    let texCoords = vec2<f32>(pixelCoords) / vec2<f32>(resolution);

    let centerPackedData = cortao_gatherPackedData(texCoords, vec2<i32>(0, 0));
    if (centerPackedData.x == 0u && centerPackedData.y == 0u &&
        centerPackedData.z == 0u && centerPackedData.w == 0u) {
        return;
    }

    let centerDepth = bitcast<vec4<f32>>(centerPackedData);
    let inverseCenterDepth = vec4<f32>(1.0) / centerDepth;

    let deltaX = (centerDepth.xxww - centerDepth.yyzz) * inverseCenterDepth;
    let deltaY = (centerDepth.wzzw - centerDepth.xyyx) * inverseCenterDepth;

    var weightParams: CORTAOWeightParams;
    weightParams.depthMul = params.depthSensitivity * inverseCenterDepth;
    weightParams.depthOffset = -params.depthSensitivity;
    weightParams.deltaX = deltaX * params.depthSensitivity;
    weightParams.deltaY = deltaY * params.depthSensitivity;
    weightParams.centerNormalX = cortao_unpackNormalX(centerPackedData);
    weightParams.centerNormalY = cortao_unpackNormalY(centerPackedData);

    let normalBits: u32 = CORTAO_PACKED_NORMAL_BITS / 2u;
    weightParams.normalErrorMul = params.normalSensitivity * (1.0 / f32(1u << normalBits));

    // CORTAO_FILTER_BENT_NORMAL: half4x4 -> array<vec4<f32>, 4>
    var ssaoSum = array<vec4<f32>, 4>(
        vec4<f32>(0.0), vec4<f32>(0.0), vec4<f32>(0.0), vec4<f32>(0.0)
    );

    cortao_filterAccumulate(&ssaoSum, texCoords, vec2<i32>(0, 0), vec4<f32>(1.0));
    var weightSum = vec4<f32>(1.0);

    // CORTAO_LARGE_FILTER
    let sampleCount: u32 = 6u;
    var offsets = array<vec2<i32>, 6>(
        vec2<i32>(3, 0), vec2<i32>(6, 0), vec2<i32>(3, 3),
        vec2<i32>(0, 3), vec2<i32>(0, 6), vec2<i32>(3, -3)
    );

    for (var i: u32 = 0u; i < sampleCount; i = i + 1u) {
        let offset = offsets[i];

        var weightA = calculateWeight(weightParams, cortao_gatherPackedData(texCoords, -offset), -offset);
        var weightB = calculateWeight(weightParams, cortao_gatherPackedData(texCoords,  offset),  offset);

        // CORTAO_FILTER_SYMMETRY
        let minWeight = min(weightA, weightB);
        weightA = minWeight;
        weightB = minWeight;
        weightSum = fma(minWeight, vec4<f32>(2.0), weightSum);

        cortao_filterAccumulate(&ssaoSum, texCoords, -offset, weightA);
        cortao_filterAccumulate(&ssaoSum, texCoords,  offset, weightB);
    }

    let inverseWeight = vec4<f32>(1.0) / weightSum;
    for (var i: u32 = 0u; i < 4u; i = i + 1u) {
        ssaoSum[i] = ssaoSum[i] * inverseWeight[i];
    }

    let coords = vec4<u32>(pixelCoords - vec2<u32>(1u), pixelCoords);
    var outputCoordArray = array<vec2<u32>, 4>(
        vec2<u32>(coords.x, coords.w),
        vec2<u32>(coords.z, coords.w),
        vec2<u32>(coords.z, coords.y),
        vec2<u32>(coords.x, coords.y)
    );

    for (var i: u32 = 0u; i < 4u; i = i + 1u) {
        let outputCoords = outputCoordArray[i];
        if (centerPackedData[i] != 0u &&
            outputCoords.x < resolution.x && outputCoords.y < resolution.y) {
            textureStore(outputBuffer, vec2<i32>(outputCoords), ssaoSum[i]);
        }
    }
}

@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) globalId: vec3<u32>) {
    cortao_filterPass(globalId.xy);
}
