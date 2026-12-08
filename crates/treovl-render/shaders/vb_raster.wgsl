// Compute rasterizer for the visibility ID buffer.
//
// One workgroup per triangle: the 8x8 threads cooperatively cover the
// triangle's screen bounding box in 8x8 chunks, evaluate edge functions and
// write (instance, triangle) where the fragment is not behind the depth
// prepass. No graphics pipeline, no helper lanes.

struct SceneUniform {
    view_proj: mat4x4<f32>,
};

@group(0) @binding(0)
var<uniform> scene: SceneUniform;

// Expanded positions: three f32 per index-order vertex.
@group(1) @binding(0)
var<storage, read> positions: array<f32>;
// Four matrix columns per instance.
@group(1) @binding(1)
var<storage, read> instances: array<vec4<f32>>;
// Per instance: x material slot, y flags (1 cutout, 2 visible to this pass),
// z terrain, w first triangle.
@group(1) @binding(2)
var<storage, read> draws: array<vec4<u32>>;
// Exact depth of the hardware prepass.
@group(1) @binding(3)
var depth_map: texture_depth_2d;
@group(1) @binding(4)
var id_out: texture_storage_2d<rg32uint, write>;
// x width, y height, z triangle count, w start count.
@group(1) @binding(5)
var<uniform> dims: vec4<u32>;
// Sorted (first triangle, instance) of every draw with geometry.
@group(1) @binding(6)
var<storage, read> starts: array<vec2<u32>>;

fn vertex_pos(v: u32) -> vec3<f32> {
    return vec3<f32>(positions[v * 3u], positions[v * 3u + 1u], positions[v * 3u + 2u]);
}

fn edge(a: vec2<f32>, b: vec2<f32>, p: vec2<f32>) -> f32 {
    return (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x);
}

/// Rasterizes one triangle already clipped to w > 0.
fn rasterize(
    c0: vec4<f32>,
    c1: vec4<f32>,
    c2: vec4<f32>,
    instance: u32,
    triangle: u32,
    local: vec2<u32>,
) {
    let size = vec2<f32>(f32(dims.x), f32(dims.y));
    let inv = vec3<f32>(1.0 / c0.w, 1.0 / c1.w, 1.0 / c2.w);
    let s0 = vec2<f32>(
        (c0.x * inv.x) * 0.5 + 0.5,
        0.5 - (c0.y * inv.x) * 0.5,
    ) * size;
    let s1 = vec2<f32>(
        (c1.x * inv.y) * 0.5 + 0.5,
        0.5 - (c1.y * inv.y) * 0.5,
    ) * size;
    let s2 = vec2<f32>(
        (c2.x * inv.z) * 0.5 + 0.5,
        0.5 - (c2.y * inv.z) * 0.5,
    ) * size;
    var area = edge(s0, s1, s2);
    if (abs(area) < 1e-6) {
        return;
    }
    var a0 = s0;
    var a1 = s1;
    var a2 = s2;
    var b0 = c0;
    var b1 = c1;
    var b2 = c2;
    var i0 = inv.x;
    var i1 = inv.y;
    var i2 = inv.z;
    if (area < 0.0) {
        let sa = a1;
        a1 = a2;
        a2 = sa;
        let sb = b1;
        b1 = b2;
        b2 = sb;
        let si = i1;
        i1 = i2;
        i2 = si;
        area = -area;
    }
    let bbox_min = vec2<i32>(floor(min(min(a0, a1), a2)));
    let bbox_max = vec2<i32>(ceil(max(max(a0, a1), a2)));
    let limit = vec2<i32>(i32(dims.x), i32(dims.y)) - vec2<i32>(1);
    let start = max(bbox_min, vec2<i32>(0));
    let end = min(bbox_max, limit);
    if (end.x < start.x || end.y < start.y) {
        return;
    }
    let span = vec2<u32>(end - start + vec2<i32>(1));
    let chunks = (span + vec2<u32>(7u)) / vec2<u32>(8u);
    for (var cy = 0u; cy < chunks.y; cy = cy + 1u) {
        for (var cx = 0u; cx < chunks.x; cx = cx + 1u) {
            let p = start
                + vec2<i32>(local)
                + vec2<i32>(i32(cx * 8u), i32(cy * 8u));
            if (p.x > end.x || p.y > end.y) {
                continue;
            }
            let pf = vec2<f32>(f32(p.x) + 0.5, f32(p.y) + 0.5);
            let w0 = edge(a1, a2, pf) / area;
            let w1 = edge(a2, a0, pf) / area;
            let w2 = edge(a0, a1, pf) / area;
            if (w0 < 0.0 || w1 < 0.0 || w2 < 0.0) {
                continue;
            }
            // ndc z is already perspective divided and linear in screen
            // space: plain screen barycentrics, no extra 1/w division.
            let z = w0 * b0.z * i0 + w1 * b1.z * i1 + w2 * b2.z * i2;
            let stored = textureLoad(depth_map, p, 0);
            if (z <= stored + 1e-5) {
                textureStore(
                    id_out,
                    p,
                    vec4<u32>(instance + 1u, triangle + 1u, 0u, 0u),
                );
            }
        }
    }
}

@compute @workgroup_size(8, 8)
fn raster(
    @builtin(workgroup_id) group: vec3<u32>,
    @builtin(local_invocation_id) local: vec3<u32>,
) {
    let triangle = group.y * min(dims.z, 65535u) + group.x;
    if (triangle >= dims.z) {
        return;
    }
    if (dims.w == 0u) {
        return;
    }
    // Sorted by first triangle: binary search the draw owning this one.
    var lo = 0u;
    var hi = dims.w;
    while (lo + 1u < hi) {
        let mid = (lo + hi) / 2u;
        if (starts[mid].x <= triangle) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    if (starts[lo].x > triangle) {
        return;
    }
    let instance = starts[lo].y;
    if ((draws[instance].y & 2u) == 0u) {
        return;
    }
    // Hybrid split: draws assigned to the hardware pass are not rasterized here.
    if ((draws[instance].y & 4u) == 0u) {
        return;
    }
    let m = mat4x4<f32>(
        instances[instance * 4u],
        instances[instance * 4u + 1u],
        instances[instance * 4u + 2u],
        instances[instance * 4u + 3u],
    );
    let p0 = (m * vec4<f32>(vertex_pos(triangle * 3u), 1.0)).xyz;
    let p1 = (m * vec4<f32>(vertex_pos(triangle * 3u + 1u), 1.0)).xyz;
    let p2 = (m * vec4<f32>(vertex_pos(triangle * 3u + 2u), 1.0)).xyz;
    let verts = array<vec4<f32>, 3>(
        scene.view_proj * vec4<f32>(p0, 1.0),
        scene.view_proj * vec4<f32>(p1, 1.0),
        scene.view_proj * vec4<f32>(p2, 1.0),
    );
    // Clip against the w > 0 plane (near plane in clip space), keeping the
    // clipped polygon as clip-space positions.
    var poly = array<vec4<f32>, 4>(
        vec4<f32>(0.0),
        vec4<f32>(0.0),
        vec4<f32>(0.0),
        vec4<f32>(0.0),
    );
    var count = 0u;
    let eps = 1e-5;
    for (var i = 0u; i < 3u; i = i + 1u) {
        let a = verts[i];
        let b = verts[(i + 1u) % 3u];
        let a_in = a.w >= eps;
        let b_in = b.w >= eps;
        if (a_in) {
            poly[count] = a;
            count = count + 1u;
        }
        if (a_in != b_in) {
            let t = (eps - a.w) / (b.w - a.w);
            poly[count] = mix(a, b, t);
            count = count + 1u;
        }
    }
    if (count < 3u) {
        return;
    }
    for (var i = 1u; i + 1u < count; i = i + 1u) {
        rasterize(poly[0], poly[i], poly[i + 1u], instance, triangle, local.xy);
    }
}
