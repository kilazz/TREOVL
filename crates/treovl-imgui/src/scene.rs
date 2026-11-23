//! WGPU scene renderer for the ImGui viewport: static + skinned meshes with animation.
use anyhow::Result;

#[repr(C)]
#[derive(Copy, Clone, bytemuck::Pod, bytemuck::Zeroable)]
struct Vertex {
    pos: [f32; 3],
    normal: [f32; 3],
    joints: [u16; 4],
    weights: [f32; 4],
}

#[repr(C)]
#[derive(Copy, Clone, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniforms {
    mvp: [f32; 16],
    light_dir: [f32; 4],
    bone_count: u32,
    _pad: [u32; 3],
}

const SHADER: &str = r#"
struct VSOut {
    @builtin(position) pos: vec4f,
    @location(0) normal: vec3f,
};

struct Uniforms {
    mvp: mat4x4f,
    light_dir: vec4f,
    bone_count: u32,
    _pad: vec3u,
};

@group(0) @binding(0) var<uniform> u: Uniforms;
@group(0) @binding(1) var<storage, read> bones: array<mat4x4f>;

fn skin(pos: vec3f, normal: vec3f, joints: vec4u, weights: vec4f) -> vec4f {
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
    @location(2) joints: vec4u,
    @location(3) weights: vec4f,
) -> VSOut {
    var out: VSOut;
    let p = skin(pos, normal, joints, weights);
    out.pos = u.mvp * p;
    out.normal = normal;
    return out;
}

@fragment
fn fs_main(in: VSOut) -> @location(0) vec4f {
    let n = normalize(in.normal);
    let l = normalize(u.light_dir.xyz);
    let d = max(dot(n, l), 0.0);
    let c = 0.25 + 0.75 * d;
    return vec4f(c, c, c, 1.0);
}
"#;

pub struct SceneRenderer {
    pipeline: wgpu::RenderPipeline,
    uniform_buf: wgpu::Buffer,
    bone_buf: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    color: wgpu::Texture,
    depth: wgpu::Texture,
    vertex_buf: Option<wgpu::Buffer>,
    index_buf: Option<wgpu::Buffer>,
    index_count: u32,
    extents: [u32; 2],
    yaw: f32,
    pitch: f32,
    distance: f32,
    bone_count: u32,
    // Animation
    mesh_bones: Vec<treovl_core::engine::assets::animation::ObjectBone>,
    rest_matrices: Vec<glam::Mat4>,
    clip: Option<treovl_core::engine::assets::animation::AnimationClip>,
    time: f32,
    playing: bool,
    frame_rate: f32,
    duration: f32,
}

impl SceneRenderer {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat, width: u32, height: u32) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("scene-shader"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let bind_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("scene-bind-layout"),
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
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("scene-pipeline-layout"),
            bind_group_layouts: &[Some(&bind_layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("scene-pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Vertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &[
                        wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x3, offset: 0, shader_location: 0 },
                        wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x3, offset: 12, shader_location: 1 },
                        wgpu::VertexAttribute { format: wgpu::VertexFormat::Uint16x4, offset: 24, shader_location: 2 },
                        wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x4, offset: 32, shader_location: 3 },
                    ],
                })],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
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
        let uniform_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("scene-uniforms"),
            size: std::mem::size_of::<Uniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bone_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("scene-bones"),
            size: 256 * 64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("scene-bind"),
            layout: &bind_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: uniform_buf.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: bone_buf.as_entire_binding() },
            ],
        });
        let (color, depth) = Self::make_targets(device, width, height, format);
        Self {
            pipeline, uniform_buf, bone_buf, bind_group, color, depth,
            vertex_buf: None, index_buf: None, index_count: 0,
            extents: [width, height],
            yaw: 0.6, pitch: 0.4, distance: 3.0,
            bone_count: 0,
            mesh_bones: Vec::new(), rest_matrices: Vec::new(), clip: None,
            time: 0.0, playing: false, frame_rate: 15.0, duration: 1.0,
        }
    }

    fn make_targets(device: &wgpu::Device, w: u32, h: u32, format: wgpu::TextureFormat) -> (wgpu::Texture, wgpu::Texture) {
        let color = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("scene-color"),
            size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2,
            format, usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let depth = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("scene-depth"),
            size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        (color, depth)
    }

    pub fn resize(&mut self, device: &wgpu::Device, format: wgpu::TextureFormat, w: u32, h: u32) {
        if self.extents == [w, h] { return; }
        self.extents = [w, h];
        let (c, d) = Self::make_targets(device, w, h, format);
        self.color = c; self.depth = d;
    }

    pub fn orbit(&mut self, dx: f32, dy: f32) {
        self.yaw += dx * 0.01;
        self.pitch = (self.pitch + dy * 0.01).clamp(-1.5, 1.5);
    }
    pub fn zoom(&mut self, delta: f32) {
        self.distance = (self.distance + delta * 0.01).clamp(0.5, 50.0);
    }

    pub fn load_mesh(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, chunk: &[u8]) -> Result<usize> {
        let mesh = treovl_core::engine::assets::mesh::extract_mesh_geometry(chunk)?;
        let mut verts = Vec::with_capacity(mesh.positions.len());
        for i in 0..mesh.positions.len() {
            let j = mesh.joints.get(i).copied().unwrap_or([0, 0, 0, 0]);
            let w = mesh.weights.get(i).copied();
            verts.push(Vertex {
                pos: [mesh.positions[i].x, mesh.positions[i].y, mesh.positions[i].z],
                normal: [mesh.normals.get(i).map(|n| n.x).unwrap_or(0.0),
                         mesh.normals.get(i).map(|n| n.y).unwrap_or(1.0),
                         mesh.normals.get(i).map(|n| n.z).unwrap_or(0.0)],
                joints: j,
                weights: w.map(|v| [v.x, v.y, v.z, v.w]).unwrap_or([1.0, 0.0, 0.0, 0.0]),
            });
        }
        if verts.is_empty() || mesh.indices.is_empty() { anyhow::bail!("empty mesh"); }
        use wgpu::util::DeviceExt;
        self.vertex_buf = Some(device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("scene-vertices"),
            contents: bytemuck::cast_slice(&verts),
            usage: wgpu::BufferUsages::VERTEX,
        }));
        self.index_buf = Some(device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("scene-indices"),
            contents: bytemuck::cast_slice(&mesh.indices),
            usage: wgpu::BufferUsages::INDEX,
        }));
        self.index_count = mesh.indices.len() as u32;
        // Bones + rest-pose matrices from the mesh.
        self.mesh_bones = mesh.bones.clone();
        self.rest_matrices = if mesh.auxiliary_matrices.is_empty() {
            self.mesh_bones.iter().map(|b| glam::Mat4::from_cols_array(&b.matrix)).collect()
        } else {
            mesh.auxiliary_matrices.iter().map(glam::Mat4::from_cols_array).collect()
        };
        self.bone_count = self.rest_matrices.len().min(256) as u32;
        let _ = queue;
        Ok(mesh.positions.len())
    }

    pub fn load_animation(&mut self, bytes: &[u8], json: bool) -> Result<String> {
        use treovl_core::engine::assets::animation::{parse_animation_clip, import_animation_from_json};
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

    pub fn toggle_play(&mut self) { self.playing = !self.playing; }
    pub fn is_playing(&self) -> bool { self.playing }
    pub fn timeline(&self) -> (f32, f32, f32) { (self.time, self.duration, self.frame_rate) }
    pub fn set_time(&mut self, t: f32) { self.time = t.clamp(0.0, self.duration); }

    fn update_bones(&mut self, queue: &wgpu::Queue) {
        use treovl_core::engine::assets::animation::{compute_skinning_matrices, SkinningOutput};
        let matrices: Vec<glam::Mat4> = if let Some(clip) = &self.clip {
            let out: SkinningOutput = compute_skinning_matrices(&self.mesh_bones, &self.mesh_bones, clip, self.time, false);
            out.matrices
        } else { self.rest_matrices.clone() };
        let count = matrices.len().min(256);
        let mut buf = vec![[0f32; 16]; 256];
        for (i, m) in matrices.iter().take(count).enumerate() {
            buf[i] = m.to_cols_array();
        }
        queue.write_buffer(&self.bone_buf, 0, bytemuck::cast_slice(&buf));
        self.bone_count = count as u32;
    }

    fn mvp(&self) -> [f32; 16] {
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        let eye = [self.distance * cp * sy, self.distance * sp, self.distance * cp * cy];
        let f = normalize([-eye[0], -eye[1], -eye[2]]);
        let r = normalize(cross(f, [0.0, 1.0, 0.0]));
        let u = cross(r, f);
        let aspect = self.extents[0] as f32 / self.extents[1].max(1) as f32;
        let view = [
            r[0], u[0], -f[0], 0.0,
            r[1], u[1], -f[1], 0.0,
            r[2], u[2], -f[2], 0.0,
            -(r[0]*eye[0]+r[1]*eye[1]+r[2]*eye[2]),
            -(u[0]*eye[0]+u[1]*eye[1]+u[2]*eye[2]),
             (f[0]*eye[0]+f[1]*eye[1]+f[2]*eye[2]), 1.0,
        ];
        let near = 0.1f32; let far = 100.0f32;
        let f = 1.0f32 / 0.5f32.tan();
        let proj = [
            f/aspect,0.0,0.0,0.0,
            0.0,f,0.0,0.0,
            0.0,0.0,far/(near-far),-1.0,
            0.0,0.0,far*near/(near-far),0.0,
        ];
        mat_mul(proj, view)
    }

    pub fn render(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, delta: f32) {
        if self.playing { self.time = (self.time + delta) % self.duration; }
        self.update_bones(queue);
        let u = Uniforms {
            mvp: self.mvp(),
            light_dir: [0.5, 0.8, 0.3, 0.0],
            bone_count: self.bone_count,
            _pad: [0; 3],
        };
        queue.write_buffer(&self.uniform_buf, 0, bytemuck::bytes_of(&u));
        let Some(vb) = &self.vertex_buf else { return };
        let Some(ib) = &self.index_buf else { return };
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("scene-encoder") });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("scene-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.color.create_view(&Default::default()),
                    resolve_target: None, depth_slice: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color { r: 0.1, g: 0.11, b: 0.13, a: 1.0 }), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth.create_view(&Default::default()),
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }),
                    stencil_ops: None,
                }),
                multiview_mask: None, timestamp_writes: None, occlusion_query_set: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.set_vertex_buffer(0, vb.slice(..));
            pass.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..self.index_count, 0, 0..1);
        }
        queue.submit(std::iter::once(encoder.finish()));
    }

    pub fn color_view(&self) -> wgpu::TextureView { self.color.create_view(&Default::default()) }
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1]*b[2]-a[2]*b[1], a[2]*b[0]-a[0]*b[2], a[0]*b[1]-a[1]*b[0]]
}
fn normalize(v: [f32; 3]) -> [f32; 3] {
    let l = (v[0]*v[0]+v[1]*v[1]+v[2]*v[2]).sqrt().max(1e-8);
    [v[0]/l, v[1]/l, v[2]/l]
}
fn mat_mul(a: [f32; 16], b: [f32; 16]) -> [f32; 16] {
    let mut out = [0f32; 16];
    for c in 0..4 { for r in 0..4 {
        out[c*4+r] = a[r]*b[c*4] + a[4+r]*b[c*4+1] + a[8+r]*b[c*4+2] + a[12+r]*b[c*4+3];
    }}
    out
}

