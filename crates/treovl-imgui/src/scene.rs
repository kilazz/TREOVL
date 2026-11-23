//! WGPU scene renderer: skinned meshes, DDS textures, Blinn-Phong + shadow map.
use anyhow::Result;

#[repr(C)]
#[derive(Copy, Clone, bytemuck::Pod, bytemuck::Zeroable)]
struct Vertex {
    pos: [f32; 3],
    normal: [f32; 3],
    uv: [f32; 2],
    joints: [u16; 4],
    weights: [f32; 4],
}

#[repr(C)]
#[derive(Copy, Clone, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniforms {
    mvp: [f32; 16],
    model: [f32; 16],
    light_mvp: [f32; 16],
    light_dir: [f32; 4],
    camera_pos: [f32; 4],
    bone_count: u32,
    use_texture: u32,
    shading_mode: u32,
    xray: u32,
    selected: u32,
    _pad2: u32,
}

const SHADER: &str = r#"
struct VSOut {
    @builtin(position) pos: vec4f,
    @location(0) world: vec3f,
    @location(1) normal: vec3f,
    @location(2) uv: vec2f,
    @location(3) light_pos: vec4f,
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
    _pad2: u32,
};

@group(0) @binding(0) var<uniform> u: Uniforms;
@group(0) @binding(1) var<storage, read> bones: array<mat4x4f>;
@group(0) @binding(2) var tex: texture_2d<f32>;
@group(0) @binding(3) var tex_sampler: sampler;
@group(0) @binding(4) var shadow_tex: texture_depth_2d;
@group(0) @binding(5) var shadow_sampler: sampler_comparison;

fn skin(pos: vec3f, joints: vec4u, weights: vec4f) -> vec4f {
    if (u.bone_count == 0u) { return vec4f(pos, 1.0); }
    var result = vec4f(0.0);
    for (var i = 0u; i < 4u; i = i + 1u) {
        let w = weights[i];
        if (w > 0.0001) {
            let j = joints[i];
            if (j < u.bone_count) {
                result = result + bones[j] * vec4f(pos, 1.0) * w;
            } else {
                result = result + vec4f(pos, 1.0) * w;
            }
        }
    }
    return result;
}

@vertex
fn vs_main(
    @location(0) pos: vec3f,
    @location(1) normal: vec3f,
    @location(2) uv: vec2f,
    @location(3) joints: vec4u,
    @location(4) weights: vec4f,
) -> VSOut {
    var out: VSOut;
    let p = skin(pos, joints, weights);
    out.pos = u.mvp * u.model * p;
    out.world = p.xyz;
    out.normal = normal;
    out.uv = uv;
    out.light_pos = u.light_mvp * p;
    return out;
}

fn shadow_factor(lp: vec4f, n: vec3f, l: vec3f) -> f32 {
    let proj = lp.xyz / lp.w;
    let uv = vec3f(proj.x * 0.5 + 0.5, 0.5 - proj.y * 0.5, proj.z);
    if (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0 || uv.z > 1.0) { return 1.0; }
    let bias = 0.0025;
    var sum = 0.0;
    for (var y = -1; y <= 1; y = y + 1) {
        for (var x = -1; x <= 1; x = x + 1) {
            let off = vec2f(f32(x), f32(y)) * 0.0015;
            let s = textureSampleCompareLevel(shadow_tex, shadow_sampler, uv.xy + off, uv.z - bias);
            sum = sum + s;
        }
    }
    return sum / 9.0;
}

@fragment
fn fs_main(in: VSOut) -> @location(0) vec4f {
    let n = normalize(in.normal);
    let l = normalize(u.light_dir.xyz);
    let v = normalize(u.camera_pos.xyz - in.world);
    let h = normalize(l + v);
    var albedo = vec3f(0.72, 0.68, 0.62);
    if (u.use_texture == 1u) {
        albedo = textureSample(tex, tex_sampler, in.uv).rgb;
    }
    let ndl = max(dot(n, l), 0.0);
    let sh = shadow_factor(in.light_pos, n, l);
    let diff = ndl * sh;
    let spec = pow(max(dot(n, h), 0.0), 32.0) * sh * 0.35;
    let rim = pow(1.0 - max(dot(n, v), 0.0), 3.0) * 0.12;
    var ambient = 0.22;
    // Blender shading modes: 0 Studio, 1 MatCap, 2 Flat, 3 Scene lights.
    if (u.shading_mode == 2u) { // Flat: no diffuse specular, just albedo
        let flat = albedo * 0.85;
        return vec4f(flat, select(1.0, 0.45, u.xray == 1u));
    }
    if (u.shading_mode == 1u) { // MatCap: rim-weighted tint
        let mc = mix(albedo * 0.55, vec3f(0.95), pow(1.0 - max(dot(n, v), 0.0), 1.5));
        return vec4f(mc, select(1.0, 0.45, u.xray == 1u));
    }
    if (u.shading_mode == 3u) { ambient = 0.10; }
    var c = albedo * (ambient + diff * 0.85) + vec3f(spec + rim);
    // Selected-object warm highlight (reinforces the orange outline).
    if (u.selected == 1u) {
        let glow = pow(1.0 - max(dot(n, v), 0.0), 2.0) * 0.35;
        c = c + vec3f(1.0, 0.55, 0.12) * glow;
    }
    return vec4f(c, select(1.0, 0.45, u.xray == 1u));
}
"#;

const SHADOW_SHADER: &str = r#"
struct Out { @builtin(position) pos: vec4f };
@group(0) @binding(0) var<uniform> u: Uniforms;
@group(0) @binding(1) var<storage, read> bones: array<mat4x4f>;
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
    _pad2: u32,
};
fn skin(pos: vec3f, joints: vec4u, weights: vec4f) -> vec4f {
    if (u.bone_count == 0u) { return vec4f(pos, 1.0); }
    var result = vec4f(0.0);
    for (var i = 0u; i < 4u; i = i + 1u) {
        let w = weights[i];
        if (w > 0.0001) {
            let j = joints[i];
            if (j < u.bone_count) { result = result + bones[j] * vec4f(pos, 1.0) * w; }
            else { result = result + vec4f(pos, 1.0) * w; }
        }
    }
    return result;
}
@vertex
fn vs_main(
    @location(0) pos: vec3f,
    @location(1) normal: vec3f,
    @location(2) uv: vec2f,
    @location(3) joints: vec4u,
    @location(4) weights: vec4f,
) -> Out {
    var o: Out;
    o.pos = u.light_mvp * skin(pos, joints, weights);
    return o;
}
@fragment fn fs_main(_in: Out) -> @location(0) vec4f { return vec4f(1.0); }
"#;

// Floor grid generated from a single quad in the XZ plane, Blender-style.
const GRID_SHADER: &str = r#"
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
    _pad2: u32,
};
@group(0) @binding(0) var<uniform> u: Uniforms;

@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> GridOut {
    let corners = array<vec2f, 6>(
        vec2f(-50.0, -50.0), vec2f(50.0, -50.0), vec2f(-50.0, 50.0),
        vec2f(-50.0, 50.0), vec2f(50.0, -50.0), vec2f(50.0, 50.0),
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
    let fade = 1.0 - smoothstep(12.0, 45.0, d);
    let minor = max(grid_line(in.world.x, 1.0, 0.012), grid_line(in.world.z, 1.0, 0.012));
    let major = max(grid_line(in.world.x, 10.0, 0.02), grid_line(in.world.z, 10.0, 0.02));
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
"#;

pub struct SceneRenderer {
    pipeline: wgpu::RenderPipeline,
    shadow_pipeline: wgpu::RenderPipeline,
    grid_pipeline: wgpu::RenderPipeline,
    uniform_buf: wgpu::Buffer,
    bone_buf: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    shadow_bind_group: wgpu::BindGroup,
    bind_layout: wgpu::BindGroupLayout,
    tex_view: wgpu::TextureView,
    color: wgpu::Texture,
    depth: wgpu::Texture,
    shadow: wgpu::Texture,
    vertex_buf: Option<wgpu::Buffer>,
    index_buf: Option<wgpu::Buffer>,
    index_count: u32,
    extents: [u32; 2],
    yaw: f32,
    pitch: f32,
    distance: f32,
    bone_count: u32,
    use_texture: bool,
    // Viewport settings wired from the Blender-style popup menus.
    show_grid: bool,
    show_axes: bool,
    wireframe: bool,
    xray: bool,
    shading_mode: u8,
    // Object transform (Blender-style gizmo edits).
    obj_position: glam::Vec3,
    obj_rotation: f32,
    obj_scale: f32,
    selected: bool,
    mesh_bones: Vec<treovl_core::engine::assets::animation::ObjectBone>,
    rest_matrices: Vec<glam::Mat4>,
    clip: Option<treovl_core::engine::assets::animation::AnimationClip>,
    time: f32,
    playing: bool,
    frame_rate: f32,
    duration: f32,
}

impl SceneRenderer {
    pub fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        width: u32,
        height: u32,
    ) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("scene"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let shadow_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("shadow"),
            source: wgpu::ShaderSource::Wgsl(SHADOW_SHADER.into()),
        });
        let bind_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("scene-bind"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 5,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("scene-pl"),
            bind_group_layouts: &[Some(&bind_layout)],
            immediate_size: 0,
        });
        let vbl = [Some(wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Vertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32x3,
                    offset: 0,
                    shader_location: 0,
                },
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32x3,
                    offset: 12,
                    shader_location: 1,
                },
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32x2,
                    offset: 24,
                    shader_location: 2,
                },
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Uint16x4,
                    offset: 32,
                    shader_location: 3,
                },
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32x4,
                    offset: 40,
                    shader_location: 4,
                },
            ],
        })];
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("scene-pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &vbl,
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        let shadow_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("shadow-pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shadow_shader,
                entry_point: Some("vs_main"),
                buffers: &vbl,
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shadow_shader,
                entry_point: Some("fs_main"),
                targets: &[],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        let grid_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("grid"),
            source: wgpu::ShaderSource::Wgsl(GRID_SHADER.into()),
        });
        let grid_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("grid-pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &grid_shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &grid_shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        let uniform_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("uniforms"),
            // WGSL rounds the uniform struct up to 256 bytes (16-byte alignment);
            // Rust's size_of is 248 after adding selected/_pad2. Pad explicitly.
            size: std::mem::size_of::<Uniforms>().next_multiple_of(16) as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bone_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("bones"),
            size: 256 * 64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let white_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("white"),
            size: wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        // White fallback texture will be initialized on first use via queue in load_texture;
        // for now leave it zeroed (sampled only when use_texture=false, so unused).
        let white_view = white_tex.create_view(&Default::default());
        let tex_view = white_view.clone();
        let tex_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let shadow_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            compare: Some(wgpu::CompareFunction::LessEqual),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let shadow = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("shadowmap"),
            size: wgpu::Extent3d {
                width: 1024,
                height: 1024,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let shadow_view = shadow.create_view(&Default::default());
        // A separate view bound as a resource during the shadow pass, so the
        // shadowmap is never both sampled and written in the same usage scope.
        let shadow_dummy = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("shadow-dummy"),
            size: wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let shadow_dummy_view = shadow_dummy.create_view(&Default::default());
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("scene-bind-group"),
            layout: &bind_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: bone_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&tex_view),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(&tex_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(&shadow_view),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::Sampler(&shadow_sampler),
                },
            ],
        });
        let shadow_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("shadow-bind-group"),
            layout: &bind_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: bone_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&tex_view),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(&tex_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(&shadow_dummy_view),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::Sampler(&shadow_sampler),
                },
            ],
        });
        let (color, depth) = Self::make_targets(device, width, height, format);
        Self {
            pipeline,
            shadow_pipeline,
            grid_pipeline,
            uniform_buf,
            bone_buf,
            bind_group,
            shadow_bind_group,
            bind_layout,
            tex_view,
            color,
            depth,
            shadow,
            vertex_buf: None,
            index_buf: None,
            index_count: 0,
            extents: [width, height],
            yaw: 0.6,
            pitch: 0.55,
            distance: 8.0,
            bone_count: 0,
            use_texture: false,
            show_grid: true,
            show_axes: true,
            wireframe: false,
            xray: false,
            shading_mode: 0,
            obj_position: glam::Vec3::ZERO,
            obj_rotation: 0.0,
            obj_scale: 1.0,
            selected: false,
            mesh_bones: Vec::new(),
            rest_matrices: Vec::new(),
            clip: None,
            time: 0.0,
            playing: false,
            frame_rate: 15.0,
            duration: 1.0,
        }
    }

    fn make_targets(
        device: &wgpu::Device,
        w: u32,
        h: u32,
        format: wgpu::TextureFormat,
    ) -> (wgpu::Texture, wgpu::Texture) {
        let color = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("scene-color"),
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let depth = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("scene-depth"),
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        (color, depth)
    }

    pub fn resize(&mut self, device: &wgpu::Device, format: wgpu::TextureFormat, w: u32, h: u32) {
        if self.extents == [w, h] {
            return;
        }
        self.extents = [w, h];
        let (c, d) = Self::make_targets(device, w, h, format);
        self.color = c;
        self.depth = d;
    }
    /// Apply Blender-style viewport settings from the popup menus.
    pub fn set_view_flags(
        &mut self,
        show_grid: bool,
        show_axes: bool,
        wireframe: bool,
        xray: bool,
        shading_mode: u8,
    ) {
        self.show_grid = show_grid;
        self.show_axes = show_axes;
        self.wireframe = wireframe;
        self.xray = xray;
        self.shading_mode = shading_mode;
    }

    /// Set a named Blender-style viewport view (Perspective/Front/Top/Right).
    pub fn set_named_view(&mut self, view: u8) {
        match view {
            0 => {
                self.yaw = 0.6;
                self.pitch = 0.55;
                self.distance = 8.0;
            } // Perspective
            1 => {
                self.yaw = 0.0;
                self.pitch = 0.0;
                self.distance = 8.0;
            } // Front
            2 => {
                self.yaw = 0.0;
                self.pitch = 1.5;
                self.distance = 8.0;
            } // Top
            3 => {
                self.yaw = std::f32::consts::FRAC_PI_2;
                self.pitch = 0.0;
                self.distance = 8.0;
            } // Right
            _ => {}
        }
    }

    /// Object transform control (driven by Blender-style gizmo dragging).
    pub fn object_position(&self) -> [f32; 3] {
        self.obj_position.into()
    }
    pub fn set_selected(&mut self, s: bool) {
        self.selected = s;
    }
    pub fn reset_object(&mut self) {
        self.obj_position = glam::Vec3::ZERO;
        self.obj_rotation = 0.0;
        self.obj_scale = 1.0;
    }
    pub fn drag_object(&mut self, axis: usize, delta: f32, tool: u8) {
        match tool {
            2 => {
                // Move along axis
                let mut p = self.obj_position;
                p[axis] += delta;
                self.obj_position = p;
            }
            3 => self.obj_rotation += delta,
            4 => self.obj_scale = (self.obj_scale + delta * 0.01).clamp(0.1, 10.0),
            _ => {}
        }
    }
    /// Project the 8 corners of the transformed unit cube (for ImGui outline).
    pub fn cube_corners_ndc(&self) -> [[f32; 2]; 8] {
        let m = self.object_matrix();
        let mut out = [[0.0f32; 2]; 8];
        for (i, c) in [
            [-1.0, -1.0, -1.0],
            [1.0, -1.0, -1.0],
            [1.0, 1.0, -1.0],
            [-1.0, 1.0, -1.0],
            [-1.0, -1.0, 1.0],
            [1.0, -1.0, 1.0],
            [1.0, 1.0, 1.0],
            [-1.0, 1.0, 1.0],
        ]
        .iter()
        .enumerate()
        {
            let p = m.transform_point3(glam::Vec3::from(*c));
            out[i] = self.world_to_ndc(p.into());
        }
        out
    }

    /// Model matrix for the selected cube.
    fn object_matrix(&self) -> glam::Mat4 {
        glam::Mat4::from_scale_rotation_translation(
            glam::Vec3::splat(self.obj_scale),
            glam::Quat::from_rotation_y(self.obj_rotation),
            self.obj_position,
        )
    }

    /// Project a world-space point to normalized device coords [-1,1].
    /// Used to draw Blender-style 3D gizmos in the ImGui overlay.
    pub fn world_to_ndc(&self, p: [f32; 3]) -> [f32; 2] {
        let m = self.mvp();
        let x = m[0] * p[0] + m[4] * p[1] + m[8] * p[2] + m[12];
        let y = m[1] * p[0] + m[5] * p[1] + m[9] * p[2] + m[13];
        let w = m[3] * p[0] + m[7] * p[1] + m[11] * p[2] + m[15];
        if w.abs() < 1e-6 {
            return [0.0, 0.0];
        }
        [x / w, y / w]
    }

    pub fn orbit(&mut self, dx: f32, dy: f32) {
        self.yaw += dx * 0.01;
        self.pitch = (self.pitch + dy * 0.01).clamp(-1.5, 1.5);
    }
    pub fn zoom(&mut self, delta: f32) {
        self.distance = (self.distance + delta * 0.01).clamp(0.5, 50.0);
    }

    /// Load the default Blender-style 2x2x2 cube so the viewport is never empty.
    pub fn load_default_cube(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        use wgpu::util::DeviceExt;
        // 24 vertices (4 per face) with proper face normals.
        let faces: [([f32; 3], [f32; 3]); 6] = [
            ([0.0, 0.0, 1.0], [1.0, 1.0, 1.0]),   // +Z front
            ([0.0, 0.0, -1.0], [1.0, 1.0, -1.0]), // -Z back
            ([1.0, 0.0, 0.0], [1.0, 1.0, 1.0]),   // +X right
            ([-1.0, 0.0, 0.0], [-1.0, 1.0, 1.0]), // -X left
            ([0.0, 1.0, 0.0], [1.0, 1.0, 1.0]),   // +Y top
            ([0.0, -1.0, 0.0], [1.0, -1.0, 1.0]), // -Y bottom
        ];
        let mut verts: Vec<Vertex> = Vec::new();
        let mut indices: Vec<u32> = Vec::new();
        for (n, _corner) in faces {
            let base = verts.len() as u32;
            // Four corners of the face, generated from the normal axis.
            // The face's fixed coordinate is the normal component (Ã‚Â±1), and
            // the two tangent axes vary over Ã‚Â±1.
            let (u, v) = if n[0].abs() > 0.5 {
                ([0.0, 1.0, 0.0], [0.0, 0.0, 1.0])
            } else if n[1].abs() > 0.5 {
                ([1.0, 0.0, 0.0], [0.0, 0.0, 1.0])
            } else {
                ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0])
            };
            for (su, sv) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                verts.push(Vertex {
                    pos: [
                        n[0] + u[0] * su + v[0] * sv,
                        n[1] + u[1] * su + v[1] * sv,
                        n[2] + u[2] * su + v[2] * sv,
                    ],
                    normal: n,
                    uv: [(su + 1.0) * 0.5, (sv + 1.0) * 0.5],
                    joints: [0, 0, 0, 0],
                    weights: [1.0, 0.0, 0.0, 0.0],
                });
            }
            indices.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
        }
        self.vertex_buf = Some(
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("cube-verts"),
                contents: bytemuck::cast_slice(&verts),
                usage: wgpu::BufferUsages::VERTEX,
            }),
        );
        self.index_buf = Some(
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("cube-indices"),
                contents: bytemuck::cast_slice(&indices),
                usage: wgpu::BufferUsages::INDEX,
            }),
        );
        self.index_count = indices.len() as u32;
        self.mesh_bones.clear();
        self.rest_matrices.clear();
        self.bone_count = 0;
        self.clip = None;
        let _ = queue;
    }

    pub fn load_mesh(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        chunk: &[u8],
    ) -> Result<usize> {
        let mesh = treovl_core::engine::assets::mesh::extract_mesh_geometry(chunk)?;
        let mut verts = Vec::with_capacity(mesh.positions.len());
        for i in 0..mesh.positions.len() {
            let j = mesh.joints.get(i).copied().unwrap_or([0, 0, 0, 0]);
            let w = mesh.weights.get(i).copied();
            verts.push(Vertex {
                pos: [
                    mesh.positions[i].x,
                    mesh.positions[i].y,
                    mesh.positions[i].z,
                ],
                normal: [
                    mesh.normals.get(i).map(|n| n.x).unwrap_or(0.0),
                    mesh.normals.get(i).map(|n| n.y).unwrap_or(1.0),
                    mesh.normals.get(i).map(|n| n.z).unwrap_or(0.0),
                ],
                uv: mesh.uvs.get(i).map(|u| [u.x, u.y]).unwrap_or([0.0, 0.0]),
                joints: j,
                weights: w
                    .map(|v| [v.x, v.y, v.z, v.w])
                    .unwrap_or([1.0, 0.0, 0.0, 0.0]),
            });
        }
        if verts.is_empty() || mesh.indices.is_empty() {
            anyhow::bail!("empty mesh");
        }
        use wgpu::util::DeviceExt;
        self.vertex_buf = Some(
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("verts"),
                contents: bytemuck::cast_slice(&verts),
                usage: wgpu::BufferUsages::VERTEX,
            }),
        );
        self.index_buf = Some(
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("idx"),
                contents: bytemuck::cast_slice(&mesh.indices),
                usage: wgpu::BufferUsages::INDEX,
            }),
        );
        self.index_count = mesh.indices.len() as u32;
        self.mesh_bones = mesh.bones.clone();
        self.rest_matrices = if mesh.auxiliary_matrices.is_empty() {
            self.mesh_bones
                .iter()
                .map(|b| glam::Mat4::from_cols_array(&b.matrix))
                .collect()
        } else {
            mesh.auxiliary_matrices
                .iter()
                .map(glam::Mat4::from_cols_array)
                .collect()
        };
        self.bone_count = self.rest_matrices.len().min(256) as u32;
        let _ = queue;
        Ok(mesh.positions.len())
    }

    pub fn load_texture(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        chunk: &[u8],
    ) -> Result<String> {
        use treovl_core::engine::assets::media::texture::parse_texture_chunk;
        use treovl_core::utils::dds_decoder::decode_to_rgba;
        let tex = parse_texture_chunk(chunk)?;
        let rgba = decode_to_rgba(tex.width, tex.height, tex.format, &tex.pixel_data);
        if rgba.is_empty() {
            anyhow::bail!("texture decode failed");
        }
        let t = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("mesh-texture"),
            size: wgpu::Extent3d {
                width: tex.width,
                height: tex.height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &t,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(tex.width * 4),
                rows_per_image: Some(tex.height),
            },
            wgpu::Extent3d {
                width: tex.width,
                height: tex.height,
                depth_or_array_layers: 1,
            },
        );
        self.tex_view = t.create_view(&Default::default());
        self.use_texture = true;
        self.rebuild_bind(device);
        Ok(format!("{}x{} {:?}", tex.width, tex.height, tex.format))
    }

    fn rebuild_bind(&mut self, device: &wgpu::Device) {
        let layout = &self.bind_layout;
        // Recreate bind group with current views; samplers/shadow recreated from descriptors.
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let shadow_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            compare: Some(wgpu::CompareFunction::LessEqual),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let shadow_view = self.shadow.create_view(&Default::default());
        self.bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("scene-bind-group"),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.uniform_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: self.bone_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&self.tex_view),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(&shadow_view),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::Sampler(&shadow_sampler),
                },
            ],
        });
    }

    pub fn load_animation(&mut self, bytes: &[u8], json: bool) -> Result<String> {
        use treovl_core::engine::assets::animation::{
            import_animation_from_json, parse_animation_clip,
        };
        let clip = if json {
            let text = std::str::from_utf8(bytes)?;
            let raw = import_animation_from_json(text, &[])?;
            parse_animation_clip(&raw)?
        } else {
            parse_animation_clip(bytes)?
        };
        let name = clip.name.clone();
        self.frame_rate = clip.frame_rate.max(1.0);
        self.duration = clip.duration_seconds.max(0.1);
        self.clip = Some(clip);
        self.time = 0.0;
        self.playing = true;
        Ok(name)
    }
    pub fn toggle_play(&mut self) {
        self.playing = !self.playing;
    }
    pub fn is_playing(&self) -> bool {
        self.playing
    }
    pub fn timeline(&self) -> (f32, f32, f32) {
        (self.time, self.duration, self.frame_rate)
    }
    pub fn set_time(&mut self, t: f32) {
        self.time = t.clamp(0.0, self.duration);
    }

    fn update_bones(&mut self, queue: &wgpu::Queue) {
        use treovl_core::engine::assets::animation::{SkinningOutput, compute_skinning_matrices};
        let matrices: Vec<glam::Mat4> = if let Some(clip) = &self.clip {
            let out: SkinningOutput = compute_skinning_matrices(
                &self.mesh_bones,
                &self.mesh_bones,
                clip,
                self.time,
                false,
            );
            out.matrices
        } else {
            self.rest_matrices.clone()
        };
        let count = matrices.len().min(256);
        let mut buf = vec![[0f32; 16]; 256];
        for (i, m) in matrices.iter().take(count).enumerate() {
            buf[i] = m.to_cols_array();
        }
        queue.write_buffer(&self.bone_buf, 0, bytemuck::cast_slice(&buf));
        self.bone_count = count as u32;
    }

    fn light_matrix(&self) -> [f32; 16] {
        let l = normalize([0.5, 0.8, 0.3]);
        let eye = [l[0] * 8.0, l[1] * 8.0, l[2] * 8.0];
        let f = normalize([-eye[0], -eye[1], -eye[2]]);
        let r = normalize(cross(f, [0.0, 1.0, 0.0]));
        let u = cross(r, f);
        let view = [
            r[0],
            u[0],
            -f[0],
            0.0,
            r[1],
            u[1],
            -f[1],
            0.0,
            r[2],
            u[2],
            -f[2],
            0.0,
            -(r[0] * eye[0] + r[1] * eye[1] + r[2] * eye[2]),
            -(u[0] * eye[0] + u[1] * eye[1] + u[2] * eye[2]),
            (f[0] * eye[0] + f[1] * eye[1] + f[2] * eye[2]),
            1.0,
        ];
        let near_p = 0.1f32;
        let far = 30.0f32;
        let proj = [
            1.0 / 5.0,
            0.0,
            0.0,
            0.0,
            0.0,
            1.0 / 5.0,
            0.0,
            0.0,
            0.0,
            0.0,
            far / (near_p - far),
            -1.0,
            0.0,
            0.0,
            far * near_p / (near_p - far),
            0.0,
        ];
        mat_mul(proj, view)
    }

    fn mvp(&self) -> [f32; 16] {
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        let eye = [
            self.distance * cp * sy,
            self.distance * sp,
            self.distance * cp * cy,
        ];
        let f = normalize([-eye[0], -eye[1], -eye[2]]);
        let r = normalize(cross(f, [0.0, 1.0, 0.0]));
        let u = cross(r, f);
        let aspect = self.extents[0] as f32 / self.extents[1].max(1) as f32;
        let view = [
            r[0],
            u[0],
            -f[0],
            0.0,
            r[1],
            u[1],
            -f[1],
            0.0,
            r[2],
            u[2],
            -f[2],
            0.0,
            -(r[0] * eye[0] + r[1] * eye[1] + r[2] * eye[2]),
            -(u[0] * eye[0] + u[1] * eye[1] + u[2] * eye[2]),
            (f[0] * eye[0] + f[1] * eye[1] + f[2] * eye[2]),
            1.0,
        ];
        let near = 0.1f32;
        let far = 100.0f32;
        let f = 1.0f32 / 0.5f32.tan();
        let proj = [
            f / aspect,
            0.0,
            0.0,
            0.0,
            0.0,
            f,
            0.0,
            0.0,
            0.0,
            0.0,
            far / (near - far),
            -1.0,
            0.0,
            0.0,
            far * near / (near - far),
            0.0,
        ];
        mat_mul(proj, view)
    }

    pub fn render(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, delta: f32) {
        if self.playing {
            self.time = (self.time + delta) % self.duration;
        }
        self.update_bones(queue);
        let u = Uniforms {
            mvp: self.mvp(),
            model: self.object_matrix().to_cols_array(),
            light_mvp: self.light_matrix(),
            light_dir: [0.5, 0.8, 0.3, 0.0],
            camera_pos: [0.0, 0.0, 0.0, 0.0],
            bone_count: self.bone_count,
            use_texture: self.use_texture as u32,
            shading_mode: self.shading_mode as u32,
            xray: self.xray as u32,
            selected: self.selected as u32,
            _pad2: 0,
        };
        queue.write_buffer(&self.uniform_buf, 0, bytemuck::bytes_of(&u));
        let mesh = self.vertex_buf.as_ref().zip(self.index_buf.as_ref());
        let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("scene-enc"),
        });
        // Shadow pass (only when a mesh is loaded)
        if let Some((vb, ib)) = &mesh {
            let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("shadow-pass"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.shadow.create_view(&Default::default()),
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                multiview_mask: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            p.set_pipeline(&self.shadow_pipeline);
            p.set_bind_group(0, &self.shadow_bind_group, &[]);
            p.set_vertex_buffer(0, vb.slice(..));
            p.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint32);
            p.draw_indexed(0..self.index_count, 0, 0..1);
        }
        // Main pass
        {
            let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("scene-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.color.create_view(&Default::default()),
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.1,
                            g: 0.11,
                            b: 0.13,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth.create_view(&Default::default()),
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                multiview_mask: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            // Blender-style floor grid (drawn first, no depth write) Ã¢â‚¬â€ toggled by Overlays.
            if self.show_grid {
                p.set_pipeline(&self.grid_pipeline);
                p.set_bind_group(0, &self.bind_group, &[]);
                p.draw(0..6, 0..1);
            }

            if let Some((vb, ib)) = &mesh {
                p.set_pipeline(&self.pipeline);
                p.set_bind_group(0, &self.bind_group, &[]);
                p.set_vertex_buffer(0, vb.slice(..));
                p.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint32);
                p.draw_indexed(0..self.index_count, 0, 0..1);
            }
        }
        queue.submit(std::iter::once(enc.finish()));
    }

    pub fn color_view(&self) -> wgpu::TextureView {
        self.color.create_view(&Default::default())
    }
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn normalize(v: [f32; 3]) -> [f32; 3] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-8);
    [v[0] / l, v[1] / l, v[2] / l]
}
fn mat_mul(a: [f32; 16], b: [f32; 16]) -> [f32; 16] {
    let mut o = [0f32; 16];
    for c in 0..4 {
        for r in 0..4 {
            o[c * 4 + r] = a[r] * b[c * 4]
                + a[4 + r] * b[c * 4 + 1]
                + a[8 + r] * b[c * 4 + 2]
                + a[12 + r] * b[c * 4 + 3];
        }
    }
    o
}
