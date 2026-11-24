// CORTAO reference implementation v1.0.3, MIT, ported from GLSL to WGSL
//
// Source: src/shaders/CORTAOMainPass.h + reference/glsl/CORTAOMainPassPackedBentNormalReference.glsl
// Reference configuration reproduced here (was #defines in the wrapper):
//   CORTAO_GLSL=1, CORTAO_PERSPECTIVE_PROJECTION=1, CORTAO_16_BIT=0,
//   CORTAO_SAMPLE_COUNT=16, CORTAO_RAY_COUNT=8,
//   CORTAO_OCCLUDER_LOOKUP_TABLE=1, CORTAO_BENT_NORMAL_LOOKUP_TABLE=1,
//   CORTAO_DEBUG_HOOKS=0.
//
// Deviations from the GLSL reference (WGSL limitations), all documented here:
//  * No preprocessor includes or push constants: CORTAOBase.h/CORTAOMainPass.h
//    helpers are WGSL fns; parameters are a uniform buffer at binding 4.
//  * The GLSL `utexture2D packedDataBuffer` / `utexture3D occluderLookupTable`
//    need integer sampling extensions unavailable in WGSL. Packed data is
//    emulated with textureLoad(..., explicit mip) plus manual nearest-mip
//    selection and CLAMP_TO_BORDER behaviour (out-of-bounds -> 0u == sky).
//  * LUT textures are declared as f32 (per integration request):
//      - occluder LUT: texture_3d<f32>, 24x24x16, uploaded with R8Unorm format
//        using the bytes of CORTAO's R8_UINT table. The 8-bit ray bit-mask is
//        recovered exactly with round(v * 255.0).
//      - bent normal LUT: texture_2d<f32>, 256x1, R8G8Snorm (GLSL samplerBuffer).
//        WGSL has no buffer textures, hence the 2D texture.
//  * `cortao_unroll` has no WGSL equivalent.
//  * GLSL packSnorm4x8 is implemented explicitly (round(clamp(v,-1,1)*127)).
//  * The reference wrapper uses 16 rays; this port uses 8 rays to match the
//    8-ray LUT tables shipped with this renderer (occluder_8rays_*,
//    bent_normal_8rays_*). All formulas/constants are otherwise unchanged.
//    To use the 16-ray reference LUTs, set RAY_COUNT=16, use a 16-ray bent
//    normal table and replace the 255.0 LUT scale with 65535.0.
//  * The reference wrapper deinterleaves threads in a 16x16 workgroup. The
//    required 8x8 workgroup keeps the same deinterleave permutation for 64
//    lanes; it only changes work assignment, never the result.
//
// Entry point: `main`  (@compute @workgroup_size(8, 8, 1))
//
// Uniform layout — CORTAOMainPassParameters, #[repr(C)], 80 bytes, fields/sizes:
//   offset 0  u32   packedResolution
//   offset 4  u32   randomSeed
//   offset 8  f32   normalBias
//   offset 12 f32   radius
//   offset 16 vec4<f32> unprojectParams  (X, Y, Z, W)
//   offset 32 vec4<f32> projectionParams (X, Y, Z, W)
//   offset 48 f32   maxApparentCircleRadiusCoefficient
//   offset 52 f32   mipBias
//   offset 56 f32   inverseMaxSlopeCompensation
//   offset 60 f32   backfaceThreshold
//   offset 64 f32   backfaceBoost
//   offset 68 u32   _padding0
//   offset 72 u32   _padding1
//   offset 76 u32   _padding2
//
// Bind group 0:
//   binding 0  texture_2d<u32>       packed R32_UINT mip chain
//   binding 1  texture_2d<f32>       normalBuffer
//   binding 2  texture_3d<f32>       occluder LUT (R8Unorm view of the R8_UINT data)
//   binding 3  texture_2d<f32>       bent normal LUT (R8G8Snorm, 256x1)
//   binding 4  uniform                CORTAOMainPassParameters
//   binding 5  texture_storage_2d<r32uint, write>  output (packed snorm4x8)

const CORTAO_PI: f32 = 3.1415926535897932384626433832795;
const CORTAO_PI2: f32 = 6.283185307179586476925286766559;
const CORTAO_GOLDEN_ANGLE: f32 = 2.3999632297286533222315555066336;

const SAMPLE_COUNT: u32 = 16u;
const RAY_COUNT: u32 = 8u;
const CORTAO_PACKED_NORMAL_BITS: u32 = 10u;
const MIP_LEVEL_COUNT: u32 = 8u;
const OCCLUDER_LUT_SCALE: f32 = 255.0;

struct CORTAOMainPassParameters {
    packedResolution: u32,
    randomSeed: u32,
    normalBias: f32,
    radius: f32,

    unprojectParams: vec4<f32>,
    projectionParams: vec4<f32>,

    maxApparentCircleRadiusCoefficient: f32,
    mipBias: f32,
    inverseMaxSlopeCompensation: f32,
    backfaceThreshold: f32,

    backfaceBoost: f32,
    _padding0: u32,
    _padding1: u32,
    _padding2: u32,
}

struct Basis {
    tangent: vec3<f32>,
    bitangent: vec3<f32>,
}

@group(0) @binding(0) var packedDataBuffer: texture_2d<u32>;
@group(0) @binding(1) var normalBuffer: texture_2d<f32>;
@group(0) @binding(2) var occluderLookupTable: texture_3d<f32>;
@group(0) @binding(3) var bentNormalLookupTable: texture_2d<f32>;
@group(0) @binding(4) var<uniform> params: CORTAOMainPassParameters;
@group(0) @binding(5) var outputBuffer: texture_storage_2d<r32uint, write>;

// ----------------------------------------------------------------------------
// CORTAOBase.h helpers
// ----------------------------------------------------------------------------

fn cortao_seed(coords: vec2<u32>) -> u32 {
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

fn cortao_unpackDepth(packedData: u32) -> f32 {
    return bitcast<f32>(packedData);
}

fn cortao_decodeNormal(packedData: u32) -> vec3<f32> {
    let bitsPerComponent: u32 = CORTAO_PACKED_NORMAL_BITS / 2u; // 5
    let componentMask: u32 = (1u << bitsPerComponent) - 1u;     // 31
    let componentMax: u32 = componentMask >> 1u;                // 15

    // 32-bit variant: leftShift = (32-5, 32-10) = (27, 22), rightShift = (27, 27).
    let x = i32(packedData << (32u - bitsPerComponent)) >> (32u - bitsPerComponent);
    let y = i32(packedData << (32u - bitsPerComponent * 2u)) >> (32u - bitsPerComponent);

    let e = vec2<f32>(f32(x), f32(y)) * (1.0 / f32(componentMax));
    let z = fma(-e.x, e.x, fma(-e.y, e.y, 1.0));
    return vec3<f32>(e * (2.0 * sqrt(z)), fma(z, 2.0, -1.0));
}

// ----------------------------------------------------------------------------
// Input callbacks / sampled-resource emulation
// ----------------------------------------------------------------------------

fn cortao_loadNormal(pixelCoords: vec2<i32>) -> vec3<f32> {
    return textureLoad(normalBuffer, pixelCoords, 0).xyz;
}

fn mipDimensions(mip: u32) -> vec2<u32> {
    let resolution = cortao_getResolution(params.packedResolution);
    return max(resolution >> vec2<u32>(mip, mip), vec2<u32>(1u, 1u));
}

fn cortao_samplePackedData(texCoords: vec2<f32>, mipmap: f32) -> u32 {
    // Vulkan's NEAREST mipmapMode selects nearest(lod) = floor(lod+0.5)
    // (the spec's "alternative" rounding); explicit LOD, no bias.
    let lod = clamp(mipmap, 0.0, f32(MIP_LEVEL_COUNT - 1u));
    let mip = min(u32(floor(lod + 0.5)), MIP_LEVEL_COUNT - 1u);

    let dims = mipDimensions(mip);
    // NEAREST filtering maps normalized coords to floor(s * width), floor(t * height).
    let coord = vec2<i32>(floor(texCoords * vec2<f32>(dims)));
    if (coord.x < 0 || coord.y < 0 || coord.x >= i32(dims.x) || coord.y >= i32(dims.y)) {
        return 0u; // nearestBorderSampler, border = (0,0,0,0) -> depth 0 -> sky
    }
    return textureLoad(packedDataBuffer, coord, i32(mip)).r;
}

fn cortao_sampleOccluderLookupTable(texCoords: vec3<f32>) -> u32 {
    let dims = vec3<i32>(textureDimensions(occluderLookupTable, 0));
    // nearestClampSampler: NEAREST + CLAMP_TO_EDGE.
    let coord = clamp(vec3<i32>(floor(texCoords * vec3<f32>(dims))),
                      vec3<i32>(0), dims - vec3<i32>(1));
    // R8Unorm view of the R8_UINT bit-mask table: n/255 -> n, exactly.
    return u32(round(textureLoad(occluderLookupTable, coord, 0).r * OCCLUDER_LUT_SCALE));
}

fn cortao_loadBentNormalLookupTable(rayBits: u32) -> vec3<f32> {
    let width = i32(textureDimensions(bentNormalLookupTable, 0).x);
    let index = min(i32(rayBits), width - 1);
    let bentNormal = textureLoad(bentNormalLookupTable, vec2<i32>(index, 0), 0).xy;
    return vec3<f32>(bentNormal, sqrt(1.0 - dot(bentNormal, bentNormal)));
}

// GLSL packSnorm4x8.
fn packSnorm4x8(v: vec4<f32>) -> u32 {
    let q = vec4<i32>(round(clamp(v, vec4<f32>(-1.0), vec4<f32>(1.0)) * 127.0));
    return u32(q.x & 0xFF) | (u32(q.y & 0xFF) << 8u) |
           (u32(q.z & 0xFF) << 16u) | (u32(q.w & 0xFF) << 24u);
}

fn cortao_writeResult(pixelCoords: vec2<i32>, occlusion: f32, bentNormal: vec3<f32>) {
    textureStore(outputBuffer, pixelCoords,
                 vec4<u32>(packSnorm4x8(vec4<f32>(occlusion, bentNormal)), 0u, 0u, 0u));
}

// ----------------------------------------------------------------------------
// CORTAOMainPass.h helpers
// ----------------------------------------------------------------------------

fn cortao_rayDirection(rayIndex: u32) -> vec3<f32> {
    let angle = f32(rayIndex) * CORTAO_GOLDEN_ANGLE;
    let radius = sqrt((f32(rayIndex) + 0.5) / f32(RAY_COUNT));
    return vec3<f32>(cos(angle) * radius, sin(angle) * radius, sqrt(1.0 - radius * radius));
}

fn cortao_unprojectWithOffset(unprojectParameters: vec4<f32>, texCoords: vec2<f32>,
                              linearDepth: f32, offset: vec3<f32>) -> vec3<f32> {
    let direction = fma(texCoords, unprojectParameters.xy, unprojectParameters.zw);
    // CORTAO_PERSPECTIVE_PROJECTION == 1
    return fma(vec3<f32>(direction, -1.0), vec3<f32>(linearDepth), offset);
}

fn cortao_unproject(unprojectParameters: vec4<f32>, texCoords: vec2<f32>, linearDepth: f32) -> vec3<f32> {
    return cortao_unprojectWithOffset(unprojectParameters, texCoords, linearDepth, vec3<f32>(0.0));
}

fn cortao_computeRayOcclusion(
    offsetDither: f32,
    offsetTransform: mat3x3<f32>,
    tangentSpaceTransform: mat3x3<f32>,
    mipBias: f32,
    viewPosition: vec3<f32>,
    normal: vec3<f32>,
    viewDirection: vec3<f32>,
    maxRadius: f32
) -> u32 {
    var rayBits: u32 = 0u;

    // Preload the occluder LUT descriptor (no-op for the table: texel (0,0,0) == 0).
    rayBits = cortao_sampleOccluderLookupTable(vec3<f32>(0.0));

    for (var i: u32 = 0u; i < SAMPLE_COUNT; i = i + 1u) {
        let a = f32(i) * CORTAO_GOLDEN_ANGLE;
        let spiral = vec2<f32>(cos(a), sin(a));

        let inverseSampleCount = 1.0 / f32(SAMPLE_COUNT);
        let skew = 3.5;

        let innerRadius = pow((f32(i) + 0.0) * inverseSampleCount, skew * 0.5);
        let outerRadius = pow((f32(i) + 1.0) * inverseSampleCount, skew * 0.5);

        let innerSpiral = spiral * innerRadius;
        let outerSpiral = spiral * outerRadius;

        let sampleArea = outerRadius * outerRadius - innerRadius * innerRadius;
        let sampleWeight = sqrt(sampleArea);
        let sampleMipmap = log2(outerRadius);

        let sampleOffset = fma(outerSpiral - innerSpiral, vec2<f32>(offsetDither), innerSpiral);

        let projectedCoords = offsetTransform * vec3<f32>(sampleOffset, 1.0);
        var sampleCoords = projectedCoords.xy;
        sampleCoords = sampleCoords / projectedCoords.z;

        let mipmap = mipBias + sampleMipmap;

        let packedData = cortao_samplePackedData(sampleCoords, mipmap);
        let sampleDepth = cortao_unpackDepth(packedData);

        let dPos = cortao_unprojectWithOffset(params.unprojectParams, sampleCoords, sampleDepth, -viewPosition);

        let lengthSqrd = dot(dPos, dPos);
        if (lengthSqrd < maxRadius * maxRadius && dot(dPos, normal) > 0.0) {
            let inverseLength = inverseSqrt(lengthSqrd);
            var direction = dPos * inverseLength;

            let sampleNormal = cortao_decodeNormal(packedData);

            let slopeCompensation = inverseSqrt(max(dot(sampleNormal, viewDirection),
                                                    f32(params.inverseMaxSlopeCompensation)));
            var occluderRadius = (maxRadius * sampleWeight) * (slopeCompensation * inverseLength);

            let sampleDot = dot(sampleNormal, direction);
            if (sampleDot < f32(params.backfaceThreshold)) {
                let adjustedOffset = (-occluderRadius) /
                    max(1.0 - occluderRadius * occluderRadius * 0.5, 0.000001);
                direction = normalize(fma(sampleNormal, vec3<f32>(adjustedOffset), direction));
            } else {
                occluderRadius = occluderRadius * mix(1.0, slopeCompensation, params.backfaceBoost);
            }

            // GLSL `direction * tangentSpaceTransform` (row-vector times matrix).
            let hemisphereDirection = direction * tangentSpaceTransform;

            // CORTAO_OCCLUDER_LOOKUP_TABLE path.
            let mul = inverseSqrt(fma(hemisphereDirection.z, 8.0, 8.0));
            let sphereMapCoordinates = fma(hemisphereDirection.xy, vec2<f32>(mul), vec2<f32>(0.5));
            let lookupCoords = vec3<f32>(sphereMapCoordinates, occluderRadius * sqrt(0.5));

            let validMask = select(0u, 0xFFFFFFFFu, hemisphereDirection.z > -0.99);
            rayBits |= cortao_sampleOccluderLookupTable(lookupCoords) & validMask;
        }
    }

    return rayBits;
}

fn cortao_constructSamplingBasis(normal: vec3<f32>) -> Basis {
    let a = 1.0 / (1.0 + normal.z);
    let b = normal.x * normal.y * a;
    return Basis(
        vec3<f32>(fma(normal.x * normal.x, a, -1.0), b, normal.x),
        vec3<f32>(b, fma(normal.y * normal.y, a, -1.0), normal.y)
    );
}

fn cortao_constructTangentBasis(normal: vec3<f32>) -> Basis {
    let a = 1.0 / (1.0 + normal.z);
    let b = normal.x * normal.y * a;
    return Basis(
        vec3<f32>(fma(normal.x * normal.x, a, -1.0), b, normal.x),
        vec3<f32>(b, fma(normal.y * normal.y, a, -1.0), normal.y)
    );
}

fn cortao_resolveOcclusion(rayBits: u32) -> f32 {
    let numBits = countOneBits(rayBits);
    return fma(f32(numBits), -1.0 / f32(RAY_COUNT), 1.0);
}

fn cortao_resolveBentNormal(rayBits: u32) -> vec3<f32> {
    // CORTAO_BENT_NORMAL_LOOKUP_TABLE path.
    return cortao_loadBentNormalLookupTable(rayBits);
}

// Thread reordering from the GLSL wrapper (pure cache optimization).
fn deinterleave(index: u32) -> vec2<u32> {
    var p = vec2<u32>(index, index) >> vec2<u32>(0u, 1u);
    p = p & vec2<u32>(0x5555u);
    p = (p ^ (p >> vec2<u32>(1u))) & vec2<u32>(0x3333u);
    p = (p ^ (p >> vec2<u32>(2u))) & vec2<u32>(0x0f0fu);
    p = (p ^ (p >> vec2<u32>(4u))) & vec2<u32>(0x00ffu);
    return p;
}

fn cortao_mainPass(pixelCoords: vec2<u32>) {
    let resolution = cortao_getResolution(params.packedResolution);
    if (pixelCoords.x >= resolution.x || pixelCoords.y >= resolution.y) {
        return;
    }

    let texCoords = (vec2<f32>(pixelCoords) + vec2<f32>(0.5)) / vec2<f32>(resolution);

    let linearDepth = cortao_unpackDepth(cortao_samplePackedData(texCoords, 0.0));
    if (linearDepth == 0.0) {
        return; // skybox pixel
    }

    let normal = cortao_loadNormal(vec2<i32>(pixelCoords));
    var viewPosition = cortao_unproject(params.unprojectParams, texCoords, linearDepth);

    let random = cortao_hash2(cortao_seed(pixelCoords) + vec2<u32>(params.randomSeed));

    let randomSampleRotation = f32(random.x) * (CORTAO_PI2 / f32(0xFFFFFFFFu));
    let offsetDither = f32(random.y) * (1.0 / f32(0xFFFFFFFFu));
    let randomTangentRotation = f32(random.x ^ random.y ^ params.randomSeed) *
                                (CORTAO_PI2 / f32(0xFFFFFFFFu));
    let sampleRotation = vec2<f32>(sin(randomSampleRotation), cos(randomSampleRotation));

    // ---- Perspective projection path ---------------------------------------
    let clampedRadius = min(params.radius, linearDepth * params.maxApparentCircleRadiusCoefficient);

    let inverseCircleDistance = inverseSqrt(linearDepth * linearDepth - clampedRadius * clampedRadius);
    let apparentCircleRadius = clampedRadius * inverseCircleDistance;
    let circleRadius = apparentCircleRadius * linearDepth;

    let viewDirection = -normalize(viewPosition);

    let stretchMultiplier = inverseSqrt(viewDirection.z);
    let baseMipBias = log2(apparentCircleRadius * stretchMultiplier) + params.mipBias;

    let pixelSize = params.normalBias * linearDepth;
    viewPosition = fma(vec3<f32>(normal), vec3<f32>(pixelSize), viewPosition);

    let scaledRotation = sampleRotation * circleRadius;
    // GLSL mat3x3 constructor is column-major: these are the three columns.
    let rotationScaleMatrix = mat3x3<f32>(
        vec3<f32>(scaledRotation.x, -scaledRotation.y, 0.0),
        vec3<f32>(scaledRotation.y,  scaledRotation.x, 0.0),
        vec3<f32>(0.0, 0.0, 1.0)
    );

    let samplingBasis = cortao_constructSamplingBasis(viewDirection);
    var right = samplingBasis.tangent;
    let up = samplingBasis.bitangent;

    if ((random.x & 1u) == 0u) {
        right = -right;
    }

    let circleMatrix = mat3x3<f32>(right, up, viewPosition);

    let projectionMatrix = mat3x3<f32>(
        vec3<f32>(params.projectionParams.x, 0.0, 0.0),
        vec3<f32>(0.0, params.projectionParams.y, 0.0),
        vec3<f32>(params.projectionParams.z, params.projectionParams.w, -1.0)
    );

    let offsetTransform = projectionMatrix * (circleMatrix * rotationScaleMatrix);

    // ---- Tangent basis for the ray directions ------------------------------
    let tangentBasis = cortao_constructTangentBasis(normal);
    let s = sin(randomTangentRotation);
    let c = cos(randomTangentRotation);
    let tangent = c * tangentBasis.tangent + s * tangentBasis.bitangent;
    let bitangent = c * tangentBasis.bitangent - s * tangentBasis.tangent;
    let tangentSpaceTransform = mat3x3<f32>(tangent, bitangent, normal);

    // ---- Ray trace, resolve and write --------------------------------------
    let rayBits = cortao_computeRayOcclusion(offsetDither, offsetTransform, tangentSpaceTransform,
                                             baseMipBias, viewPosition, normal,
                                             vec3<f32>(viewDirection), clampedRadius);

    let occlusion = cortao_resolveOcclusion(rayBits);
    let bentNormal = tangentSpaceTransform * cortao_resolveBentNormal(rayBits);

    cortao_writeResult(vec2<i32>(pixelCoords), occlusion, bentNormal);
}

@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) globalId: vec3<u32>,
        @builtin(workgroup_id) workgroupId: vec3<u32>,
        @builtin(local_invocation_index) localIndex: u32) {
    // Same reordering as the GLSL wrapper, adapted to 8x8 workgroups.
    let pixelCoords = workgroupId.xy * vec2<u32>(8u, 8u) + deinterleave(localIndex);
    cortao_mainPass(pixelCoords);
}
