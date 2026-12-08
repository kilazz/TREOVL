// Next Hi-Z level: the maximum of every 2x2 block of the previous level.

@group(0) @binding(0) var src: texture_2d<f32>;
@group(0) @binding(1) var dst: texture_storage_2d<r32float, write>;

@compute @workgroup_size(8, 8)
fn downsample(@builtin(global_invocation_id) id: vec3<u32>) {
    let dims = textureDimensions(dst);
    if (id.x >= dims.x || id.y >= dims.y) {
        return;
    }
    let src_dims = textureDimensions(src);
    let base = id.xy * 2u;
    var farthest = 0.0;
    for (var y = 0u; y < 2u; y = y + 1u) {
        for (var x = 0u; x < 2u; x = x + 1u) {
            let p = base + vec2<u32>(x, y);
            if (p.x < src_dims.x && p.y < src_dims.y) {
                farthest = max(farthest, textureLoad(src, p, 0).r);
            }
        }
    }
    textureStore(dst, id.xy, vec4<f32>(farthest, 0.0, 0.0, 0.0));
}
