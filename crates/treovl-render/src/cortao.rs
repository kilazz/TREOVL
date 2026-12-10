//! CORTAO reference SSAO (MIT, theagentd/CORTAO) — WGSL compute integration.
//! Three passes: prepass (packed depth+normal mip chain), main (occluder raytracing),
//! filter (bilateral prefilter). Output is sampled by the mesh shader next frame.
use anyhow::Result;
use bytemuck::{Pod, Zeroable};

const PREPASS_SRC: &str = include_str!("../shaders/cortao/prepass.wgsl");
const MAIN_SRC: &str = include_str!("../shaders/cortao/main.wgsl");
const FILTER_SRC: &str = include_str!("../shaders/cortao/filter.wgsl");
const OCCLUDER_LUT: &[u8] =
    include_bytes!("../shaders/cortao/occluder_16rays_24x24x16_r16uint.bin");
const BENT_NORMAL_LUT: &[u8] = include_bytes!("../shaders/cortao/bent_normal_16rays_r8snorm.bin");

const MIPS: u32 = 8;
const WIDTH: u32 = 24;
const HEIGHT: u32 = 24;
const DEPTH: u32 = 16;

#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
struct PrepassParams {
    packed_resolution: u32,
    depth_scale: f32,
    depth_offset: f32,
    random_seed: u32,
    mip_count: u32,
    pad0: u32,
    pad1: u32,
    pad2: u32,
}

#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
struct MainParams {
    packed_resolution: u32,
    random_seed: u32,
    normal_bias: f32,
    radius: f32,
    unproject: [f32; 4],
    projection: [f32; 4],
    max_circle_coeff: f32,
    mip_bias: f32,
    inv_slope_comp: f32,
    backface_threshold: f32,
    backface_boost: f32,
    pad0: u32,
    pad1: u32,
    pad2: u32,
}

#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
struct FilterParams {
    packed_resolution: u32,
    depth_sensitivity: f32,
    normal_sensitivity: f32,
    pad0: u32,
}

/// Camera/projection values needed to populate CORTAO parameter structs.
#[derive(Clone, Debug)]
pub(crate) struct FrameParams {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) proj: glam::Mat4,
    pub(crate) near: f32,
    pub(crate) far: f32,
    pub(crate) max_radius: f32,
}

pub(crate) struct Cortao {
    prepass_pipeline: wgpu::ComputePipeline,
    main_pipeline: wgpu::ComputePipeline,
    filter_pipeline: wgpu::ComputePipeline,
    prepass_layout: wgpu::BindGroupLayout,
    main_layout: wgpu::BindGroupLayout,
    filter_layout: wgpu::BindGroupLayout,
    prepass_bg: Option<wgpu::BindGroup>,
    main_bg: Option<wgpu::BindGroup>,
    filter_bg: Option<wgpu::BindGroup>,
    prepass_params: wgpu::Buffer,
    main_params: wgpu::Buffer,
    filter_params: wgpu::Buffer,
    packed: Option<wgpu::Texture>,
    packed_views: Vec<wgpu::TextureView>,
    ssao: Option<wgpu::Texture>,
    ssao_view: Option<wgpu::TextureView>,
    output: Option<wgpu::Texture>,
    output_view: Option<wgpu::TextureView>,
    occluder_lut: wgpu::Texture,
    bent_normal_lut: wgpu::Texture,
    width: u32,
    height: u32,
    seed: u32,
}

impl Cortao {
    pub(crate) fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Result<Self> {
        let prepass_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("CORTAO Prepass"),
            source: wgpu::ShaderSource::Wgsl(PREPASS_SRC.into()),
        });
        let main_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("CORTAO Main"),
            source: wgpu::ShaderSource::Wgsl(MAIN_SRC.into()),
        });
        let filter_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("CORTAO Filter"),
            source: wgpu::ShaderSource::Wgsl(FILTER_SRC.into()),
        });

        let storage_rw = |binding: u32| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::StorageTexture {
                access: wgpu::StorageTextureAccess::WriteOnly,
                format: wgpu::TextureFormat::R32Uint,
                view_dimension: wgpu::TextureViewDimension::D2,
            },
            count: None,
        };

        let mut prepass_entries = vec![
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Texture {
                    multisampled: false,
                    view_dimension: wgpu::TextureViewDimension::D2,
                    sample_type: wgpu::TextureSampleType::Depth,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Texture {
                    multisampled: false,
                    view_dimension: wgpu::TextureViewDimension::D2,
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                },
                count: None,
            },
        ];
        for i in 0..MIPS {
            prepass_entries.push(storage_rw(2 + i));
        }
        prepass_entries.push(wgpu::BindGroupLayoutEntry {
            binding: 10,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        });
        let prepass_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("CORTAO Prepass Layout"),
            entries: &prepass_entries,
        });

        let tex_u32 = |binding: u32| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Texture {
                multisampled: false,
                view_dimension: wgpu::TextureViewDimension::D2,
                sample_type: wgpu::TextureSampleType::Uint,
            },
            count: None,
        };
        let tex_f32 = |binding: u32| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Texture {
                multisampled: false,
                view_dimension: wgpu::TextureViewDimension::D2,
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
            },
            count: None,
        };
        let uniform = |binding: u32| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let main_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("CORTAO Main Layout"),
            entries: &[
                tex_u32(0),
                tex_f32(1),
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        multisampled: false,
                        view_dimension: wgpu::TextureViewDimension::D3,
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    },
                    count: None,
                },
                tex_f32(3),
                uniform(4),
                storage_rw(5),
            ],
        });
        let filter_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("CORTAO Filter Layout"),
            entries: &[
                tex_u32(0),
                tex_u32(1),
                uniform(2),
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::StorageTexture {
                        access: wgpu::StorageTextureAccess::WriteOnly,
                        format: wgpu::TextureFormat::Rgba8Snorm,
                        view_dimension: wgpu::TextureViewDimension::D2,
                    },
                    count: None,
                },
            ],
        });

        let make_pipeline = |module: &wgpu::ShaderModule, layout: &wgpu::BindGroupLayout| {
            let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("CORTAO Pipeline Layout"),
                bind_group_layouts: &[Some(layout)],
                immediate_size: 0,
            });
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some("CORTAO Compute Pipeline"),
                layout: Some(&pl),
                module,
                entry_point: Some("main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                cache: None,
            })
        };
        let prepass_pipeline = make_pipeline(&prepass_module, &prepass_layout);
        let main_pipeline = make_pipeline(&main_module, &main_layout);
        let filter_pipeline = make_pipeline(&filter_module, &filter_layout);

        let mk_buf = |label: &str, size: u64| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let prepass_params = mk_buf("CORTAO Prepass Params", 32);
        let main_params = mk_buf("CORTAO Main Params", 80);
        let filter_params = mk_buf("CORTAO Filter Params", 16);

        let occluder_lut = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("CORTAO Occluder LUT"),
            size: wgpu::Extent3d {
                width: WIDTH,
                height: HEIGHT,
                depth_or_array_layers: DEPTH,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: wgpu::TextureFormat::R16Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &occluder_lut,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            OCCLUDER_LUT,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(WIDTH * 2),
                rows_per_image: Some(HEIGHT),
            },
            wgpu::Extent3d {
                width: WIDTH,
                height: HEIGHT,
                depth_or_array_layers: DEPTH,
            },
        );
        let bent_normal_lut = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("CORTAO Bent Normal LUT"),
            size: wgpu::Extent3d {
                width: 256,
                height: 256,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rg8Snorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &bent_normal_lut,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            BENT_NORMAL_LUT,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(512),
                rows_per_image: Some(256),
            },
            wgpu::Extent3d {
                width: 256,
                height: 256,
                depth_or_array_layers: 1,
            },
        );

        Ok(Self {
            prepass_pipeline,
            main_pipeline,
            filter_pipeline,
            prepass_layout,
            main_layout,
            filter_layout,
            prepass_bg: None,
            main_bg: None,
            filter_bg: None,
            prepass_params,
            main_params,
            filter_params,
            packed: None,
            packed_views: Vec::new(),
            ssao: None,
            ssao_view: None,
            output: None,
            output_view: None,
            occluder_lut,
            bent_normal_lut,
            width: 0,
            height: 0,
            seed: 0,
        })
    }

    fn resize(&mut self, device: &wgpu::Device, width: u32, height: u32) {
        if self.width == width && self.height == height {
            return;
        }
        self.width = width;
        self.height = height;
        // The prepass bind group has one view per mip (fixed 8), so the packed
        // texture needs at least 128px to legally host all levels. The shader
        // still uses the real frame resolution from `packedResolution`.
        let packed_size = width.max(128);
        let packed_size_h = height.max(128);
        self.packed = Some(device.create_texture(&wgpu::TextureDescriptor {
            label: Some("CORTAO Packed Depth+Normal Mips"),
            size: wgpu::Extent3d {
                width: packed_size,
                height: packed_size_h,
                depth_or_array_layers: 1,
            },
            mip_level_count: MIPS,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R32Uint,
            usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        }));
        self.packed_views = (0..MIPS)
            .map(|mip| {
                self.packed
                    .as_ref()
                    .unwrap()
                    .create_view(&wgpu::TextureViewDescriptor {
                        base_mip_level: mip,
                        mip_level_count: Some(1),
                        ..Default::default()
                    })
            })
            .collect();
        self.ssao = Some(device.create_texture(&wgpu::TextureDescriptor {
            label: Some("CORTAO SSAO Output"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R32Uint,
            usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        }));
        self.ssao_view = Some(self.ssao.as_ref().unwrap().create_view(&Default::default()));
        self.output = Some(device.create_texture(&wgpu::TextureDescriptor {
            label: Some("CORTAO Filtered AO"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Snorm,
            usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        }));
        self.output_view = Some(
            self.output
                .as_ref()
                .unwrap()
                .create_view(&Default::default()),
        );
    }

    pub(crate) fn ao_view(&self) -> Option<wgpu::TextureView> {
        self.output_view.clone()
    }

    pub(crate) fn dispatch(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        depth_view: &wgpu::TextureView,
        normal_view: &wgpu::TextureView,
        frame: &FrameParams,
    ) {
        let (width, height) = (frame.width.max(1), frame.height.max(1));
        self.resize(device, width, height);
        let packed_res = width | (height << 16);
        self.seed = self.seed.wrapping_add(1);

        let (near, far) = (frame.near, frame.far);
        let prepass = PrepassParams {
            packed_resolution: packed_res,
            depth_scale: (near - far) / (near * far),
            depth_offset: 1.0 / near,
            random_seed: self.seed,
            mip_count: MIPS,
            pad0: 0,
            pad1: 0,
            pad2: 0,
        };
        queue.write_buffer(&self.prepass_params, 0, bytemuck::bytes_of(&prepass));

        let proj = frame.proj;
        let inv = proj.inverse();
        let proj_x = proj.x_axis.x;
        let proj_y = proj.y_axis.y;
        let inv_x = inv.x_axis.x;
        let inv_y = inv.y_axis.y;
        let inv_ox = inv.w_axis.x;
        let inv_oy = inv.w_axis.y;
        let max_circle = inv_y * 0.2 * 2.0;
        let main = MainParams {
            packed_resolution: packed_res,
            random_seed: self.seed,
            normal_bias: inv_x / width as f32 * 2.0_f32.sqrt(),
            radius: frame.max_radius,
            unproject: [2.0 * inv_x, 2.0 * inv_y, -inv_x + inv_ox, -inv_y + inv_oy],
            projection: [
                0.5 * proj_x,
                0.5 * proj_y,
                -0.5 + 0.5 * inv_ox,
                -0.5 - 0.5 * inv_oy,
            ],
            max_circle_coeff: max_circle / (max_circle * max_circle + 1.0).sqrt(),
            mip_bias: (proj_y * height as f32 * 0.5).log2() - 4.0,
            inv_slope_comp: 0.25,
            backface_threshold: 0.5,
            backface_boost: 0.0,
            pad0: 0,
            pad1: 0,
            pad2: 0,
        };
        queue.write_buffer(&self.main_params, 0, bytemuck::bytes_of(&main));
        let filter = FilterParams {
            packed_resolution: packed_res,
            // Reference values from CORTAOParameters.h v1.0.3 (512 / 128).
            depth_sensitivity: 512.0,
            normal_sensitivity: 128.0,
            pad0: 0,
        };
        queue.write_buffer(&self.filter_params, 0, bytemuck::bytes_of(&filter));

        // Bind groups (rebuilt on resize).
        let mut pp = vec![
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(depth_view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(normal_view),
            },
        ];
        for (i, view) in self.packed_views.iter().enumerate() {
            pp.push(wgpu::BindGroupEntry {
                binding: 2 + i as u32,
                resource: wgpu::BindingResource::TextureView(view),
            });
        }
        pp.push(wgpu::BindGroupEntry {
            binding: 10,
            resource: self.prepass_params.as_entire_binding(),
        });
        self.prepass_bg = Some(device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("CORTAO Prepass BG"),
            layout: &self.prepass_layout,
            entries: &pp,
        }));
        self.main_bg = Some(
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("CORTAO Main BG"),
                layout: &self.main_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(
                            &self
                                .packed
                                .as_ref()
                                .unwrap()
                                .create_view(&Default::default()),
                        ),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(normal_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::TextureView(
                            &self.occluder_lut.create_view(&Default::default()),
                        ),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::TextureView(
                            &self.bent_normal_lut.create_view(&Default::default()),
                        ),
                    },
                    wgpu::BindGroupEntry {
                        binding: 4,
                        resource: self.main_params.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 5,
                        resource: wgpu::BindingResource::TextureView(
                            self.ssao_view.as_ref().unwrap(),
                        ),
                    },
                ],
            }),
        );
        self.filter_bg = Some(
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("CORTAO Filter BG"),
                layout: &self.filter_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(
                            &self
                                .packed
                                .as_ref()
                                .unwrap()
                                .create_view(&Default::default()),
                        ),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(
                            self.ssao_view.as_ref().unwrap(),
                        ),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: self.filter_params.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::TextureView(
                            self.output_view.as_ref().unwrap(),
                        ),
                    },
                ],
            }),
        );

        let groups = width.div_ceil(8);
        let groups_y = height.div_ceil(8);
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("CORTAO Encoder"),
        });
        for (pipeline, bg) in [
            (&self.prepass_pipeline, self.prepass_bg.as_ref().unwrap()),
            (&self.main_pipeline, self.main_bg.as_ref().unwrap()),
            (&self.filter_pipeline, self.filter_bg.as_ref().unwrap()),
        ] {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("CORTAO Pass"),
                timestamp_writes: None,
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, bg, &[]);
            pass.dispatch_workgroups(groups, groups_y, 1);
        }
        queue.submit(std::iter::once(encoder.finish()));
    }
}
