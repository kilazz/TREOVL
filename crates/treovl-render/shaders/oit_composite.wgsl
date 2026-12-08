// Weighted blended OIT composite: resolves the accumulation and revealage
// targets over the opaque image already in the target.
//
//   accum    = sum(colour * alpha)
//   accum.a  = sum(alpha)
//   reveal   = product(1 - alpha)
//
// The output is blended with SrcAlpha / OneMinusSrcAlpha, so the transparent
// layers land on top of the opaque colour in one fullscreen draw.

@group(0) @binding(0)
var accum: texture_2d<f32>;
@group(0) @binding(1)
var reveal: texture_2d<f32>;
@group(0) @binding(2)
var samp: sampler;

@vertex
fn vs_fullscreen(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let corners = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0),
    );
    return vec4<f32>(corners[index], 0.0, 1.0);
}

@fragment
fn fs_composite(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let pixel = vec2<i32>(position.xy);
    let a = textureLoad(accum, pixel, 0);
    let r = textureLoad(reveal, pixel, 0).r;
    let colour = a.rgb / max(a.a, 1e-4);
    return vec4<f32>(colour, clamp(1.0 - r, 0.0, 1.0));
}
