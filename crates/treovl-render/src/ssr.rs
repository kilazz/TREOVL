//! FFX SSSR compute pipeline (depth pyramid -> raymarch -> resolve).
//! The reflection texture is consumed by `mesh.wgsl` on the following frame.

use anyhow::Result;
use bytemuck::{Pod, Zeroable};

const MIP_COUNT: u32 = 6;

#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
struct SsrUniform {
    inv_view_proj: [[f32; 4]; 4],
    view_proj: [[f32; 4]; 4],
    prev_view_proj: [[f32; 4]; 4],
    camera_pos: [f32; 4],
    screen: [f32; 4],
    params: [f32; 4],
}

#[derive(Clone, Debug)]
pub(crate) struct FrameParams {
    pub inv_view_proj: glam::Mat4,
    pub view_proj: glam::Mat4,
    pub camera_pos: glam::Vec3,
    pub width: u32,
    pub height: u32,
    pub max_steps: u32,
    pub thickness: f32,
}

pub(crate) struct Ssr {
    uniform_buffer: wgpu::Buffer,
    pyramid0_layout: wgpu::BindGroupLayout,
    pyramid_layout: wgpu::BindGroupLayout,
    raymarch_layout: wgpu::BindGroupLayout,
    resolve_layout: wgpu::BindGroupLayout,
    pyramid0_pipeline: wgpu::ComputePipeline,
    pyramid_pipeline: wgpu::ComputePipeline,
    raymarch_pipeline: wgpu::ComputePipeline,
    resolve_pipeline: wgpu::ComputePipeline,
    sampler: wgpu::Sampler,

    width: u32,
    height: u32,
    pyramid: Option<wgpu::Texture>,
    pyramid_view: Option<wgpu::TextureView>,
    mip_views: Vec<wgpu::TextureView>,
    mip_bind_groups: Vec<wgpu::BindGroup>,
    hit: Option<wgpu::Texture>,
    hit_view: Option<wgpu::TextureView>,
    reflection: Option<wgpu::Texture>,
    reflection_view: Option<wgpu::TextureView>,
    history: Option<wgpu::Texture>,
    history_view: Option<wgpu::TextureView>,
    /// Written by the resolve pass, then copied into `history`. Its alpha holds
    /// the *surface depth* so the next frame can reject disoccluded history.
    history_next: Option<wgpu::Texture>,
    history_next_view: Option<wgpu::TextureView>,
    last_view_proj: Option<glam::Mat4>,
    history_valid: bool,
}

impl Ssr {
    pub(crate) fn new(device: &wgpu::Device, _queue: &wgpu::Queue) -> Result<Self> {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("FFX SSSR Compute"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/ssr.wgsl").into()),
        });

        let uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("SSSR Uniform"),
            size: std::mem::size_of::<SsrUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let uniform_entry = |visibility| wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let texture =
            |binding: u32, sample_type: wgpu::TextureSampleType| wgpu::BindGroupLayoutEntry {
                binding,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Texture {
                    multisampled: false,
                    view_dimension: wgpu::TextureViewDimension::D2,
                    sample_type,
                },
                count: None,
            };
        let storage = |binding: u32, format: wgpu::TextureFormat| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::StorageTexture {
                access: wgpu::StorageTextureAccess::WriteOnly,
                view_dimension: wgpu::TextureViewDimension::D2,
                format,
            },
            count: None,
        };

        let pyramid0_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("SSSR Pyramid0 Layout"),
            entries: &[
                uniform_entry(wgpu::ShaderStages::COMPUTE),
                texture(1, wgpu::TextureSampleType::Depth),
                storage(2, wgpu::TextureFormat::R32Float),
            ],
        });
        let pyramid_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("SSSR Pyramid Layout"),
            entries: &[
                uniform_entry(wgpu::ShaderStages::COMPUTE),
                texture(1, wgpu::TextureSampleType::Float { filterable: false }),
                storage(2, wgpu::TextureFormat::R32Float),
            ],
        });
        let raymarch_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("SSSR Raymarch Layout"),
            entries: &[
                uniform_entry(wgpu::ShaderStages::COMPUTE),
                texture(1, wgpu::TextureSampleType::Float { filterable: false }),
                texture(2, wgpu::TextureSampleType::Float { filterable: true }),
                storage(3, wgpu::TextureFormat::Rgba16Float),
            ],
        });
        let resolve_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("SSSR Resolve Layout"),
            entries: &[
                uniform_entry(wgpu::ShaderStages::COMPUTE),
                texture(1, wgpu::TextureSampleType::Float { filterable: true }),
                texture(2, wgpu::TextureSampleType::Float { filterable: true }),
                storage(3, wgpu::TextureFormat::Rgba16Float),
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                texture(5, wgpu::TextureSampleType::Float { filterable: true }),
                texture(6, wgpu::TextureSampleType::Float { filterable: false }),
                // Next-frame history: rgb = reflection, a = surface depth.
                storage(7, wgpu::TextureFormat::Rgba16Float),
            ],
        });

        let pipeline = |label: &str, entry: &str, layout: &wgpu::BindGroupLayout| {
            let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: &[Some(layout)],
                immediate_size: 0,
            });
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(label),
                layout: Some(&pipeline_layout),
                module: &module,
                entry_point: Some(entry),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                cache: None,
            })
        };
        let pyramid0_pipeline = pipeline("SSSR Pyramid0", "cs_pyramid0", &pyramid0_layout);
        let pyramid_pipeline = pipeline("SSSR Pyramid", "cs_pyramid", &pyramid_layout);
        let raymarch_pipeline = pipeline("SSSR Raymarch", "cs_raymarch", &raymarch_layout);
        let resolve_pipeline = pipeline("SSSR Resolve", "cs_resolve", &resolve_layout);

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("SSSR Linear Sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            ..Default::default()
        });

        Ok(Self {
            uniform_buffer,
            pyramid0_layout,
            pyramid_layout,
            raymarch_layout,
            resolve_layout,
            pyramid0_pipeline,
            pyramid_pipeline,
            raymarch_pipeline,
            resolve_pipeline,
            sampler,
            width: 0,
            height: 0,
            pyramid: None,
            pyramid_view: None,
            mip_views: Vec::new(),
            mip_bind_groups: Vec::new(),
            hit: None,
            hit_view: None,
            reflection: None,
            reflection_view: None,
            history: None,
            history_view: None,
            history_next: None,
            history_next_view: None,
            last_view_proj: None,
            history_valid: false,
        })
    }

    pub(crate) fn reflection_view(&self) -> Option<&wgpu::TextureView> {
        self.reflection_view.as_ref()
    }

    /// Drop the temporal history after a render-mode change (e.g. wireframe),
    /// otherwise ghost reflections from the previous pass leak into shading.
    pub fn reset_history(&mut self) {
        self.history_valid = false;
        self.last_view_proj = None;
    }

    fn ensure_targets(&mut self, device: &wgpu::Device, width: u32, height: u32) {
        if self.width == width && self.height == height && self.pyramid.is_some() {
            return;
        }
        self.width = width;
        self.height = height;
        self.pyramid = Some(device.create_texture(&wgpu::TextureDescriptor {
            label: Some("SSSR Depth Pyramid"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: MIP_COUNT,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R32Float,
            usage: wgpu::TextureUsages::STORAGE_BINDING
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        }));
        self.pyramid_view = Some(
            self.pyramid
                .as_ref()
                .unwrap()
                .create_view(&Default::default()),
        );
        self.mip_views = (0..MIP_COUNT)
            .map(|mip| {
                self.pyramid
                    .as_ref()
                    .unwrap()
                    .create_view(&wgpu::TextureViewDescriptor {
                        base_mip_level: mip,
                        mip_level_count: Some(1),
                        ..Default::default()
                    })
            })
            .collect();
        self.mip_bind_groups = (1..MIP_COUNT)
            .map(|mip| {
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("SSSR Pyramid Mip Bind Group"),
                    layout: &self.pyramid_layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: self.uniform_buffer.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::TextureView(
                                &self.mip_views[(mip - 1) as usize],
                            ),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: wgpu::BindingResource::TextureView(
                                &self.mip_views[mip as usize],
                            ),
                        },
                    ],
                })
            })
            .collect();
        let make_color = |label: &'static str| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba16Float,
                usage: wgpu::TextureUsages::STORAGE_BINDING
                    | wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::COPY_SRC
                    | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
        };
        self.hit = Some(make_color("SSSR Hit Buffer"));
        self.hit_view = Some(self.hit.as_ref().unwrap().create_view(&Default::default()));
        self.reflection = Some(make_color("SSSR Reflection"));
        self.reflection_view = Some(
            self.reflection
                .as_ref()
                .unwrap()
                .create_view(&Default::default()),
        );
        self.history = Some(make_color("SSSR Temporal History"));
        self.history_view = Some(
            self.history
                .as_ref()
                .unwrap()
                .create_view(&Default::default()),
        );
        self.history_next = Some(make_color("SSSR Temporal History Next"));
        self.history_next_view = Some(
            self.history_next
                .as_ref()
                .unwrap()
                .create_view(&Default::default()),
        );
        self.last_view_proj = None;
        self.history_valid = false;
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn dispatch(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        depth_view: &wgpu::TextureView,
        normal_view: &wgpu::TextureView,
        scene_view: &wgpu::TextureView,
        frame: &FrameParams,
    ) {
        let width = frame.width.max(1);
        let height = frame.height.max(1);
        self.ensure_targets(device, width, height);

        let prev_view_proj = self
            .last_view_proj
            .unwrap_or(frame.view_proj)
            .to_cols_array_2d();
        let uniform = SsrUniform {
            inv_view_proj: frame.inv_view_proj.to_cols_array_2d(),
            view_proj: frame.view_proj.to_cols_array_2d(),
            prev_view_proj,
            camera_pos: [
                frame.camera_pos.x,
                frame.camera_pos.y,
                frame.camera_pos.z,
                1.0,
            ],
            screen: [
                width as f32,
                height as f32,
                1.0 / width as f32,
                1.0 / height as f32,
            ],
            params: [
                frame.max_steps as f32,
                frame.thickness,
                0.0,
                if self.history_valid { 0.5 } else { 0.0 },
            ],
        };
        queue.write_buffer(&self.uniform_buffer, 0, bytemuck::cast_slice(&[uniform]));

        let pyramid0_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("SSSR Pyramid0 Bind Group"),
            layout: &self.pyramid0_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.uniform_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(depth_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&self.mip_views[0]),
                },
            ],
        });
        let raymarch_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("SSSR Raymarch Bind Group"),
            layout: &self.raymarch_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.uniform_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(
                        self.pyramid_view.as_ref().unwrap(),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(normal_view),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(self.hit_view.as_ref().unwrap()),
                },
            ],
        });
        let resolve_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("SSSR Resolve Bind Group"),
            layout: &self.resolve_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.uniform_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(scene_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(self.hit_view.as_ref().unwrap()),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(
                        self.reflection_view.as_ref().unwrap(),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::TextureView(
                        self.history_view.as_ref().unwrap(),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 6,
                    resource: wgpu::BindingResource::TextureView(
                        self.pyramid_view.as_ref().unwrap(),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 7,
                    resource: wgpu::BindingResource::TextureView(
                        self.history_next_view.as_ref().unwrap(),
                    ),
                },
            ],
        });

        let groups = |w: u32, h: u32| (w.div_ceil(8), h.div_ceil(8), 1);
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("SSSR Encoder"),
        });
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("SSSR Depth Pyramid"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.pyramid0_pipeline);
            pass.set_bind_group(0, &pyramid0_group, &[]);
            let (x, y, z) = groups(width, height);
            pass.dispatch_workgroups(x, y, z);
            pass.set_pipeline(&self.pyramid_pipeline);
            for (mip, group) in self.mip_bind_groups.iter().enumerate() {
                let mw = width >> (mip + 1);
                let mh = height >> (mip + 1);
                let (x, y, z) = groups(mw.max(1), mh.max(1));
                pass.set_bind_group(0, group, &[]);
                pass.dispatch_workgroups(x, y, z);
            }
        }
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("SSSR Raymarch + Resolve"),
                timestamp_writes: None,
            });
            let (x, y, z) = groups(width, height);
            pass.set_pipeline(&self.raymarch_pipeline);
            pass.set_bind_group(0, &raymarch_group, &[]);
            pass.dispatch_workgroups(x, y, z);
            pass.set_pipeline(&self.resolve_pipeline);
            pass.set_bind_group(0, &resolve_group, &[]);
            pass.dispatch_workgroups(x, y, z);
        }
        // Keep this frame's result as next frame's temporal history. The resolve
        // pass writes surface depth into alpha, which is essential for rejecting
        // history from surfaces exposed by camera motion.
        encoder.copy_texture_to_texture(
            wgpu::TexelCopyTextureInfo {
                texture: self.history_next.as_ref().unwrap(),
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyTextureInfo {
                texture: self.history.as_ref().unwrap(),
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        queue.submit(std::iter::once(encoder.finish()));
        self.last_view_proj = Some(frame.view_proj);
        self.history_valid = true;
    }
}
