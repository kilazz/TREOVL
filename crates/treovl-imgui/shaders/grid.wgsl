struct GridOut {
    @builtin(position) pos: vec4f,
    @location(0) world: vec3f,
};
struct Uniforms {
    mvp: mat4x4f,
    model: mat4x4f,
    light_mvp: mat4x4f,
    light_dir: vec4f,
    camera_pos: vec4f,
    bone_count: u32,
    use_texture: u32,
    shading_mode: u32,
    xray: u32,
    selected: u32,
    convert_zup: u32,
    grid_radius: f32,
    _pad3: u32,
};
@group(0) @binding(0) var<uniform> u: Uniforms;

@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> GridOut {
    let corners = array<vec2f, 6>(
        vec2f(-u.grid_radius, -u.grid_radius), vec2f(u.grid_radius, -u.grid_radius), vec2f(-u.grid_radius, u.grid_radius),
        vec2f(-u.grid_radius, u.grid_radius), vec2f(u.grid_radius, -u.grid_radius), vec2f(u.grid_radius, u.grid_radius),
    );
    let p = corners[i];
    var o: GridOut;
    o.world = vec3f(p.x, 0.0, p.y);
    o.pos = u.mvp * vec4f(o.world, 1.0);
    return o;
}

fn grid_line(coord: f32, spacing: f32, width: f32) -> f32 {
    let g = abs(fract(coord / spacing - 0.5) - 0.5) * spacing;
    return 1.0 - smoothstep(0.0, width, g);
}

@fragment
fn fs_main(in: GridOut) -> @location(0) vec4f {
    // Fade out with camera distance so the floor melts into the background.
    let d = length(in.world.xz - u.camera_pos.xz);
    let fade = 1.0 - smoothstep(u.grid_radius * 0.4, u.grid_radius, d);
    let minor = max(grid_line(in.world.x, max(0.2, u.grid_radius / 10.0), 0.012), grid_line(in.world.z, max(0.2, u.grid_radius / 10.0), 0.012));
    let major = max(grid_line(in.world.x, max(2.0, u.grid_radius), 0.02), grid_line(in.world.z, max(2.0, u.grid_radius), 0.02));
    // Axis lines: X red, Z green (Blender convention).
    let ax = 1.0 - smoothstep(0.0, 0.02, abs(in.world.z));
    let az = 1.0 - smoothstep(0.0, 0.02, abs(in.world.x));
    var c = vec3f(0.24) * minor * 0.45 + vec3f(0.32) * major * 0.6;
    c = mix(c, vec3f(0.72, 0.25, 0.25), ax);
    c = mix(c, vec3f(0.25, 0.65, 0.30), az);
    let a = max(max(minor * 0.45, major * 0.6), max(ax, az)) * fade;
    if (a < 0.01) { discard; }
    return vec4f(c, a);
}
