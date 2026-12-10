use super::grid::GridVertex;
use anyhow::Result;
use bytemuck::{Pod, Zeroable};
use treovl_core::engine::math::MAX_SKIN_BONES;

const SHADER_SRC: &str = include_str!("../shaders/mesh.wgsl");
const TERRAIN_SHADER_SRC: &str = include_str!("../shaders/terrain.wgsl");
const TERRAIN_BAKE_SRC: &str = include_str!("../shaders/terrain_bake.wgsl");
const PARTICLE_SHADER_SRC: &str = include_str!("../shaders/particles.wgsl");
const FLAT_SHADER_SRC: &str = include_str!("../shaders/mesh_flat.wgsl");
const SKY_SHADER_SRC: &str = include_str!("../shaders/sky.wgsl");
const WATER_SHADER_SRC: &str = include_str!("../shaders/water.wgsl");
const VB_ID_SRC: &str = include_str!("../shaders/vb_id.wgsl");
const VB_RESOLVE_SRC: &str = include_str!("../shaders/vb_resolve.wgsl");
const VB_TERRAIN_SRC: &str = include_str!("../shaders/vb_terrain.wgsl");
const OIT_COMPOSITE_SRC: &str = include_str!("../shaders/oit_composite.wgsl");
const VB_RASTER_SRC: &str = include_str!("../shaders/vb_raster.wgsl");
const COMPACTION_SRC: &str = include_str!("../shaders/compaction.wgsl");

#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub tangent: [f32; 4],
    pub tex_coords: [f32; 2],
    pub joints: [u32; 4],
    pub weights: [f32; 4],
    /// Vertex colour: RGB multiplies the diffuse, A cuts out (white when the
    /// mesh carries none).
    pub color: [f32; 4],
}

#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct SceneUniform {
    pub view_proj: [f32; 16],
    pub params: [f32; 4], // x: lighting_mode, y: is_skinned, z: up_axis, w: skin debug
    pub extras: [f32; 4], // x: brightness, y: lighting set, zw: reserved
    pub light_view_proj: [f32; 16],
    pub far_light_view_proj: [f32; 16],
    pub flags: [f32; 4],
    /// x: cascade split distance, y: cascade count, z: SSR strength, w: debug view id.
    pub cascade: [f32; 4],
    pub camera_pos: [f32; 4],
    /// x: active point light count.
    pub point_meta: [f32; 4],
    /// xyz: world position, w: falloff radius.
    pub point_positions: [[f32; 4]; 8],
    /// rgb: color, a: intensity.
    pub point_colors: [[f32; 4]; 8],
    /// Inverse view-projection, used by the screen-space infinite grid to
    /// reconstruct a world ray per pixel.
    pub inv_view_proj: [f32; 16],
    /// Terrain lightmap UV: scale_u, scale_v, offset_u, offset_v.
    pub lightmap_uv: [f32; 4],
    /// rotation(rad), intensity, ambient, flip_v.
    pub lightmap_extra: [f32; 4],
    pub mask_debug0: [f32; 4],
    pub mask_debug1: [f32; 4],
    pub tile_debug0: [f32; 4],
    pub tile_debug1: [f32; 4],
    /// xyz: first light direction.
    pub light0_dir: [f32; 4],
    /// rgb: first light colour.
    pub light0_color: [f32; 4],
    /// xyz: second light direction.
    pub light1_dir: [f32; 4],
    /// rgb: second light colour.
    pub light1_color: [f32; 4],
    /// rgb: ambient colour.
    pub ambient: [f32; 4],
    /// rgb: fog colour, a: fog start.
    pub fog: [f32; 4],
    /// x: fog end, y: fog enabled, z: sky dome enabled.
    pub fog_params: [f32; 4],
    /// Sky dome: five rows of eight azimuth sectors, row 0 the horizon.
    pub sky: [[f32; 4]; 40],
    /// rgb: sun colour, a: glare strength.
    pub sun: [f32; 4],
    /// x: seconds since the viewport started redrawing.
    pub time: [f32; 4],
    /// x: terrain grid width, y: height, z: cell spacing.
    pub terrain_grid: [f32; 4],
}

#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct BonesUniform {
    pub matrices: [[f32; 16]; MAX_SKIN_BONES],
}

/// One billboard particle vertex: corner, world centre, RGBA and (size, aspect).
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct ParticleVertex {
    pub corner: [f32; 2],
    pub center: [f32; 3],
    pub color: [f32; 4],
    pub params: [f32; 2],
}

pub struct Pipelines {
    pub mesh_pipeline: wgpu::RenderPipeline,
    /// Alpha-blended mesh pipeline without depth write (water).
    pub mesh_blend_pipeline: wgpu::RenderPipeline,
    /// Fullscreen sky dome drawn before the geometry.
    pub sky_pipeline: wgpu::RenderPipeline,
    /// Animated, alpha-blended water surface.
    pub water_pipeline: wgpu::RenderPipeline,
    /// OIT variants of the two transparent pipelines.
    pub mesh_blend_oit_pipeline: wgpu::RenderPipeline,
    pub water_oit_pipeline: wgpu::RenderPipeline,
    /// Fullscreen composite of the OIT accumulation targets.
    pub oit_composite_pipeline: wgpu::RenderPipeline,
    pub oit_composite_layout: wgpu::BindGroupLayout,
    /// Heightfield splat: two atlas tiles blended per pixel.
    pub terrain_pipeline: wgpu::RenderPipeline,
    /// GPU tile bake from vertex colours + atlas into a diffuse texture.
    pub terrain_bake_pipeline: wgpu::ComputePipeline,
    pub terrain_bake_layout: wgpu::BindGroupLayout,
    /// Optional on-disk terrain lightmap (OMP field 0x25).
    pub terrain_lightmap_layout: wgpu::BindGroupLayout,
    pub default_terrain_lightmap_bind_group: wgpu::BindGroup,
    /// Untextured meshes: no group(1) texture bind group.
    pub mesh_flat_pipeline: wgpu::RenderPipeline,
    pub grid_pipeline: wgpu::RenderPipeline,
    /// Fullscreen triangle grid that fills the viewport at any camera range.
    pub grid_fullscreen_pipeline: wgpu::RenderPipeline,
    pub particle_pipeline: wgpu::RenderPipeline,
    /// Wire overlay drawn on the solid surface (no depth write + depth bias).
    pub surface_wire_pipeline: wgpu::RenderPipeline,
    pub skeleton_xray_pipeline: wgpu::RenderPipeline,
    pub skeleton_depth_pipeline: wgpu::RenderPipeline,
    pub gizmo_pipeline: wgpu::RenderPipeline,
    pub scene_bind_group_layout: wgpu::BindGroupLayout,
    pub scene_buffer: wgpu::Buffer,
    pub bones_buffer: wgpu::Buffer,
    pub scene_bind_group: wgpu::BindGroup,
    pub texture_bind_group_layout: wgpu::BindGroupLayout,
    /// Bindless variant for the mesh pipeline: diffuse, normal and mask maps
    /// are arrays indexed by the per-instance material slot.
    pub bindless_texture_bind_group_layout: wgpu::BindGroupLayout,
    /// Number of material slots in the bindless arrays.
    pub bindless_capacity: u32,
    /// The device can sample BC compressed textures.
    pub texture_compression: bool,
    pub default_sampler: wgpu::Sampler,
    pub default_texture_bind_group: wgpu::BindGroup,
    pub fallback_normal_view: wgpu::TextureView,
    pub fallback_mask_view: wgpu::TextureView,
    pub fallback_diffuse_view: wgpu::TextureView,
    pub env_placeholder: wgpu::Texture,
    pub env_placeholder_view: wgpu::TextureView,
    pub env_view: Option<wgpu::TextureView>,
    pub env_sampler: wgpu::Sampler,
    pub ao_placeholder: wgpu::Texture,
    pub ao_placeholder_view: wgpu::TextureView,
    pub ao_view: Option<wgpu::TextureView>,
    pub prev_depth_texture: wgpu::Texture,
    pub prev_depth_view: wgpu::TextureView,
    pub shadow_sampler: wgpu::Sampler,
    pub shadow_buffer: wgpu::Buffer,
    pub shadow_scene_bind_group: wgpu::BindGroup,
    pub shadow_bind_group: wgpu::BindGroup,
    pub shadow_texture: wgpu::Texture,
    pub shadow_view: wgpu::TextureView,
    /// Far cascade of the 2-cascade shadow stack.
    pub shadow_far_texture: wgpu::Texture,
    pub shadow_far_view: wgpu::TextureView,
    pub shadow_far_buffer: wgpu::Buffer,
    pub shadow_far_scene_bind_group: wgpu::BindGroup,
    /// 1x1x6 placeholder cube depth until a level light is loaded.
    pub point_shadow_placeholder: wgpu::Texture,
    pub point_shadow_placeholder_view: wgpu::TextureView,
    pub point_shadow_view: Option<wgpu::TextureView>,
    pub reflection_placeholder: wgpu::Texture,
    pub reflection_placeholder_view: wgpu::TextureView,
    /// Mesh-only SSR source texture, exposed for raw buffer inspection.
    pub ssr_source_view: Option<wgpu::TextureView>,
    pub reflection_view: Option<wgpu::TextureView>,
    pub shadow_bind_group_layout: wgpu::BindGroupLayout,
    pub shadow_pipeline: wgpu::RenderPipeline,
    /// Hi-Z pyramid build: depth -> level 0, then level -> next level.
    pub hiz_build0_pipeline: wgpu::ComputePipeline,
    pub hiz_build0_layout: wgpu::BindGroupLayout,
    pub hiz_downsample_pipeline: wgpu::ComputePipeline,
    pub hiz_downsample_layout: wgpu::BindGroupLayout,
    /// Occlusion test of the draw AABBs against the Hi-Z pyramid.
    pub occlusion_pipeline: wgpu::ComputePipeline,
    pub occlusion_layout: wgpu::BindGroupLayout,
    /// Compacts the surviving indirect draws into one region per kind.
    pub compaction_pipeline: wgpu::ComputePipeline,
    pub compaction_layout: wgpu::BindGroupLayout,
    /// Visibility buffer: ID pass and the fullscreen material resolve.
    pub id_pipeline: wgpu::RenderPipeline,
    pub vb_resolve_pipeline: wgpu::RenderPipeline,
    pub vb_resolve_layout: wgpu::BindGroupLayout,
    /// Terrain resolve: second fullscreen pass with the terrain bindings.
    pub vb_terrain_pipeline: wgpu::RenderPipeline,
    /// Compute rasterizer that fills the ID buffer.
    pub vb_raster_pipeline: wgpu::ComputePipeline,
    pub vb_raster_layout: wgpu::BindGroupLayout,
}

/// The mesh pipeline, once opaque and once alpha-blended.
fn create_mesh_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    label: &str,
    blend: wgpu::BlendState,
    depth_write: bool,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[
                Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Vertex>() as wgpu::BufferAddress,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![
                        0 => Float32x3, // position
                        1 => Float32x3, // normal
                        2 => Float32x4, // tangent
                        3 => Float32x2, // tex_coords
                        4 => Uint32x4,  // joints
                        5 => Float32x4,  // weights
                        6 => Float32x4,  // vertex colour
                    ],
                }),
                Some(wgpu::VertexBufferLayout {
                    array_stride: 64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![
                        7 => Float32x4,
                        8 => Float32x4,
                        9 => Float32x4,
                        10 => Float32x4,
                    ],
                }),
            ],
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some("fs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[
                Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8UnormSrgb,
                    blend: Some(blend),
                    write_mask: wgpu::ColorWrites::ALL,
                }),
                Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    blend: Some(blend),
                    write_mask: wgpu::ColorWrites::ALL,
                }),
                Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8UnormSrgb,
                    blend: Some(blend),
                    write_mask: wgpu::ColorWrites::ALL,
                }),
            ],
        }),
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth32Float,
            depth_write_enabled: Some(depth_write),
            depth_compare: Some(wgpu::CompareFunction::LessEqual),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}

/// Colour targets of the weighted blended OIT pass: accumulation (premultiplied
/// colour and total weight) and revealage (product of 1 - alpha). The third
/// attachment is the mesh shader's SSR colour output, disabled here.
fn oit_targets() -> [Option<wgpu::ColorTargetState>; 3] {
    [
        Some(wgpu::ColorTargetState {
            format: wgpu::TextureFormat::Rgba16Float,
            blend: Some(wgpu::BlendState {
                color: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::SrcAlpha,
                    dst_factor: wgpu::BlendFactor::One,
                    operation: wgpu::BlendOperation::Add,
                },
                alpha: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::One,
                    dst_factor: wgpu::BlendFactor::One,
                    operation: wgpu::BlendOperation::Add,
                },
            }),
            write_mask: wgpu::ColorWrites::ALL,
        }),
        Some(wgpu::ColorTargetState {
            format: wgpu::TextureFormat::R16Float,
            blend: Some(wgpu::BlendState {
                color: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::Zero,
                    dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                    operation: wgpu::BlendOperation::Add,
                },
                alpha: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::Zero,
                    dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                    operation: wgpu::BlendOperation::Add,
                },
            }),
            write_mask: wgpu::ColorWrites::ALL,
        }),
        Some(wgpu::ColorTargetState {
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            blend: None,
            write_mask: wgpu::ColorWrites::empty(),
        }),
    ]
}

/// Transparent pipeline that writes into the OIT accumulation targets.
fn create_oit_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    entry: (&str, &str),
    label: &str,
    buffers: &[Option<wgpu::VertexBufferLayout>],
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some(entry.0),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers,
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(entry.1),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &oit_targets(),
        }),
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth32Float,
            depth_write_enabled: Some(false),
            depth_compare: Some(wgpu::CompareFunction::LessEqual),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}

pub fn create_pipelines(device: &wgpu::Device, queue: &wgpu::Queue) -> Result<Pipelines> {
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("TREOVL Unified WGSL Shader"),
        source: wgpu::ShaderSource::Wgsl(SHADER_SRC.into()),
    });

    let scene_bind_group_layout =
        device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Scene & Bones Bind Group Layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX
                        | wgpu::ShaderStages::FRAGMENT
                        | wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    // The visibility-buffer resolve skins in the fragment
                    // stage, so the palette is visible to both stages.
                    visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });

    let scene_buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Persistent Scene Uniform Buffer"),
        size: std::mem::size_of::<SceneUniform>() as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });

    let bones_buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Persistent Bones Palette Buffer"),
        size: std::mem::size_of::<BonesUniform>() as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });

    let scene_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Persistent Scene & Bones Bind Group"),
        layout: &scene_bind_group_layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: scene_buffer.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: bones_buffer.as_entire_binding(),
            },
        ],
    });

    // Texture Bind Group Layout supporting Diffuse and Normal maps
    let texture_bind_group_layout =
        device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Texture & Normal Map Bind Group Layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        multisampled: false,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        multisampled: false,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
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
                        multisampled: false,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    },
                    count: None,
                },
            ],
        });

    // Bindless layout for the mesh pipeline: the same five bindings, but the
    // three textures are arrays shared by every material of the frame. A draw
    // selects its material with the slot carried in the instance data, so the
    // whole opaque pass runs with one bind group instead of one per material.
    let bindless_capacity = {
        // The three arrays share the per-stage binding-array budget. The
        // adapter limit is huge on Vulkan (u32::MAX) and descriptor-heap sized
        // on D3D12; 16k material slots is far beyond any level.
        let limit = device.limits().max_binding_array_elements_per_shader_stage;
        (limit / 3).clamp(1, 16_384)
    };
    let texture_array_entry = |binding: u32| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            multisampled: false,
            view_dimension: wgpu::TextureViewDimension::D2,
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
        },
        count: std::num::NonZeroU32::new(bindless_capacity),
    };
    let bindless_texture_bind_group_layout =
        device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Bindless Texture Bind Group Layout"),
            entries: &[
                texture_array_entry(0),
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                texture_array_entry(2),
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                texture_array_entry(4),
            ],
        });

    let terrain_lightmap_layout =
        device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Terrain Lightmap Bind Group Layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        multisampled: false,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        multisampled: false,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    },
                    count: None,
                },
            ],
        });

    let default_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("Default Texture Sampler"),
        address_mode_u: wgpu::AddressMode::Repeat,
        address_mode_v: wgpu::AddressMode::Repeat,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    });

    // Neutral lightmap: white means "no occlusion", used until an OMP with
    // field 0x25 is loaded.
    let terrain_lightmap_white = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("1x1 Neutral Terrain Lightmap"),
        size: wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &terrain_lightmap_white,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        &[255u8, 255, 255, 255],
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(4),
            rows_per_image: Some(1),
        },
        wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
    );
    let terrain_lightmap_white_view =
        terrain_lightmap_white.create_view(&wgpu::TextureViewDescriptor::default());
    let dummy_tile_buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Dummy Tile Index Buffer"),
        size: 4,
        usage: wgpu::BufferUsages::STORAGE,
        mapped_at_creation: false,
    });
    let default_terrain_lightmap_bind_group =
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Default Terrain Lightmap Bind Group"),
            layout: &terrain_lightmap_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&terrain_lightmap_white_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&default_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Buffer(
                        dummy_tile_buffer.as_entire_buffer_binding(),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&terrain_lightmap_white_view),
                },
            ],
        });

    let extent_1x1 = wgpu::Extent3d {
        width: 1,
        height: 1,
        depth_or_array_layers: 1,
    };

    // 1x1 Neutral Gray Diffuse Texture
    let fallback_tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("1x1 Neutral Gray Texture"),
        size: extent_1x1,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });

    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &fallback_tex,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        &[185u8, 190, 200, 255],
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(4),
            rows_per_image: Some(1),
        },
        extent_1x1,
    );

    // 1x1 Flat Normal Map (Vector [0, 0, 1] mapped to RGB [128, 128, 255]).
    // Linear: normal maps are data, not color. sRGB would turn 128 into 0.216
    // and tilt every normal towards -X/-Y, shading meshes almost black.
    let fallback_normal_tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("1x1 Flat Normal Map"),
        size: extent_1x1,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });

    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &fallback_normal_tex,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        &[128u8, 128, 255, 255],
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(4),
            rows_per_image: Some(1),
        },
        extent_1x1,
    );

    let fallback_view = fallback_tex.create_view(&wgpu::TextureViewDescriptor::default());
    let fallback_normal_view =
        fallback_normal_tex.create_view(&wgpu::TextureViewDescriptor::default());
    let fallback_mask_tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Fallback Specular Mask"),
        size: extent_1x1,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &fallback_mask_tex,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        &[255u8, 0, 0, 255],
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(4),
            rows_per_image: Some(1),
        },
        extent_1x1,
    );
    let fallback_mask_view = fallback_mask_tex.create_view(&wgpu::TextureViewDescriptor::default());

    let default_texture_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Default Texture & Normal Bind Group"),
        layout: &texture_bind_group_layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&fallback_view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(&default_sampler),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::TextureView(&fallback_normal_view),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: wgpu::BindingResource::Sampler(&default_sampler),
            },
            wgpu::BindGroupEntry {
                binding: 4,
                resource: wgpu::BindingResource::TextureView(&fallback_mask_view),
            },
        ],
    });

    let env_placeholder = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("HDRI Placeholder"),
        size: wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba16Float,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let env_placeholder_view = env_placeholder.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    });
    let env_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("HDRI Sampler"),
        address_mode_u: wgpu::AddressMode::Repeat,
        address_mode_v: wgpu::AddressMode::ClampToEdge,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    });
    let ao_placeholder = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("AO Placeholder"),
        size: wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let ao_placeholder_view = ao_placeholder.create_view(&Default::default());
    let reflection_placeholder = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("SSR Reflection Placeholder"),
        size: wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba16Float,
        usage: wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let reflection_placeholder_view = reflection_placeholder.create_view(&Default::default());
    let point_shadow_placeholder = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Point Shadow Placeholder"),
        size: wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 6,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Depth32Float,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let point_shadow_placeholder_view =
        point_shadow_placeholder.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::Cube),
            ..Default::default()
        });
    // Previous-frame depth for the screen-space AO lookup (resized each frame).
    let prev_depth_texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Previous Frame Depth (SSAO)"),
        size: wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Depth32Float,
        usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let prev_depth_view = prev_depth_texture.create_view(&Default::default());

    // ---- Shadow map resources ------------------------------------------
    let shadow_extent = wgpu::Extent3d {
        width: 2048,
        height: 2048,
        depth_or_array_layers: 1,
    };
    let shadow_texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Key Light Shadow Map"),
        size: shadow_extent,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Depth32Float,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let shadow_view = shadow_texture.create_view(&Default::default());
    let shadow_far_texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Key Light Shadow Map (Far Cascade)"),
        size: shadow_extent,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Depth32Float,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let shadow_far_view = shadow_far_texture.create_view(&Default::default());
    let shadow_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("Shadow Comparison Sampler"),
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        compare: Some(wgpu::CompareFunction::LessEqual),
        ..Default::default()
    });
    let shadow_bind_group_layout =
        device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Shadow Map Bind Group Layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        multisampled: false,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        sample_type: wgpu::TextureSampleType::Depth,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        multisampled: false,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        multisampled: false,
                        // Environment is a 1-layer array for equirectangular
                        // maps and a 6-layer array for cubemaps.
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 5,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        multisampled: false,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        sample_type: wgpu::TextureSampleType::Depth,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 6,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        multisampled: false,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 7,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        multisampled: false,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 8,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        multisampled: false,
                        view_dimension: wgpu::TextureViewDimension::Cube,
                        sample_type: wgpu::TextureSampleType::Depth,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 9,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                    count: None,
                },
            ],
        });
    let shadow_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Shadow Map Bind Group"),
        layout: &shadow_bind_group_layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&shadow_view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(&shadow_sampler),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::TextureView(&ao_placeholder_view),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: wgpu::BindingResource::TextureView(&env_placeholder_view),
            },
            wgpu::BindGroupEntry {
                binding: 4,
                resource: wgpu::BindingResource::Sampler(&env_sampler),
            },
            wgpu::BindGroupEntry {
                binding: 5,
                resource: wgpu::BindingResource::TextureView(&shadow_far_view),
            },
            wgpu::BindGroupEntry {
                binding: 6,
                resource: wgpu::BindingResource::TextureView(&reflection_placeholder_view),
            },
            wgpu::BindGroupEntry {
                binding: 7,
                resource: wgpu::BindingResource::TextureView(&reflection_placeholder_view),
            },
            wgpu::BindGroupEntry {
                binding: 8,
                resource: wgpu::BindingResource::TextureView(&point_shadow_placeholder_view),
            },
            wgpu::BindGroupEntry {
                binding: 9,
                resource: wgpu::BindingResource::Sampler(&shadow_sampler),
            },
        ],
    });
    let shadow_buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Shadow Light Uniform Buffer"),
        size: std::mem::size_of::<SceneUniform>() as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let shadow_scene_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Shadow Scene Bind Group"),
        layout: &scene_bind_group_layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: shadow_buffer.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: bones_buffer.as_entire_binding(),
            },
        ],
    });

    let shadow_far_buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Far Cascade Light Uniform Buffer"),
        size: std::mem::size_of::<SceneUniform>() as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let shadow_far_scene_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Far Cascade Scene Bind Group"),
        layout: &scene_bind_group_layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: shadow_far_buffer.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: bones_buffer.as_entire_binding(),
            },
        ],
    });

    let mesh_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("Mesh Pipeline Layout"),
        bind_group_layouts: &[
            Some(&scene_bind_group_layout),
            Some(&bindless_texture_bind_group_layout),
            Some(&shadow_bind_group_layout),
        ],
        immediate_size: 0,
    });
    // Water keeps the classic one-texture-per-draw layout: its shader has no
    // per-instance material slot to index a bindless array with.
    let water_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("Water Pipeline Layout"),
        bind_group_layouts: &[
            Some(&scene_bind_group_layout),
            Some(&texture_bind_group_layout),
            Some(&shadow_bind_group_layout),
        ],
        immediate_size: 0,
    });

    let terrain_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("Terrain Pipeline Layout"),
        bind_group_layouts: &[
            Some(&scene_bind_group_layout),
            Some(&texture_bind_group_layout),
            Some(&shadow_bind_group_layout),
            Some(&terrain_lightmap_layout),
        ],
        immediate_size: 0,
    });

    let shadow_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("Shadow Pipeline Layout"),
        bind_group_layouts: &[Some(&scene_bind_group_layout)],
        immediate_size: 0,
    });
    let shadow_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("TREOVL Shadow Depth Pipeline"),
        layout: Some(&shadow_pipeline_layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_shadow"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[
                Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Vertex>() as wgpu::BufferAddress,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![
                        0 => Float32x3,
                        1 => Float32x3,
                        2 => Float32x4,
                        3 => Float32x2,
                        4 => Uint32x4,
                        5 => Float32x4,
                        6 => Float32x4,
                    ],
                }),
                Some(wgpu::VertexBufferLayout {
                    array_stride: 64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![
                        7 => Float32x4,
                        8 => Float32x4,
                        9 => Float32x4,
                        10 => Float32x4,
                    ],
                }),
            ],
        },
        fragment: None,
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth32Float,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::LessEqual),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState {
                constant: 2,
                slope_scale: 2.0,
                ..Default::default()
            },
        }),
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    });

    let mesh_pipeline = create_mesh_pipeline(
        device,
        &mesh_pipeline_layout,
        &shader,
        "TREOVL Mesh Render Pipeline",
        wgpu::BlendState::REPLACE,
        true,
    );
    // Alpha-blended variant for water and other translucent level parts: drawn
    // after the opaque pass, no depth write so overlapping surfaces add up.
    let mesh_blend_pipeline = create_mesh_pipeline(
        device,
        &mesh_pipeline_layout,
        &shader,
        "TREOVL Mesh Blend Pipeline",
        wgpu::BlendState::ALPHA_BLENDING,
        false,
    );

    // Water: animated ripples and fresnel, alpha blended, no depth write.
    let water_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("TREOVL Water Shader"),
        source: wgpu::ShaderSource::Wgsl(WATER_SHADER_SRC.into()),
    });
    let water_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("TREOVL Water Pipeline"),
        layout: Some(&water_pipeline_layout),
        vertex: wgpu::VertexState {
            module: &water_shader,
            entry_point: Some("vs_water"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<Vertex>() as wgpu::BufferAddress,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &wgpu::vertex_attr_array![
                    0 => Float32x3,
                    1 => Float32x3,
                    2 => Float32x4,
                    3 => Float32x2,
                    4 => Uint32x4,
                    5 => Float32x4,
                ],
            })],
        },
        fragment: Some(wgpu::FragmentState {
            module: &water_shader,
            entry_point: Some("fs_water"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[
                Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8UnormSrgb,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                }),
                Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                }),
                Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8UnormSrgb,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                }),
            ],
        }),
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth32Float,
            depth_write_enabled: Some(false),
            depth_compare: Some(wgpu::CompareFunction::LessEqual),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    });

    // Weighted blended OIT variants of the transparent pipelines: same
    // shaders and geometry, different colour targets.
    let mesh_blend_oit_pipeline = create_oit_pipeline(
        device,
        &mesh_pipeline_layout,
        &shader,
        ("vs_main", "fs_main"),
        "TREOVL Mesh OIT Pipeline",
        &[
            Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<Vertex>() as wgpu::BufferAddress,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &wgpu::vertex_attr_array![
                    0 => Float32x3,
                    1 => Float32x3,
                    2 => Float32x4,
                    3 => Float32x2,
                    4 => Uint32x4,
                    5 => Float32x4,
                    6 => Float32x4,
                ],
            }),
            Some(wgpu::VertexBufferLayout {
                array_stride: 64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &wgpu::vertex_attr_array![
                    7 => Float32x4,
                    8 => Float32x4,
                    9 => Float32x4,
                    10 => Float32x4,
                ],
            }),
        ],
    );
    let water_oit_pipeline = create_oit_pipeline(
        device,
        &water_pipeline_layout,
        &water_shader,
        ("vs_water", "fs_water"),
        "TREOVL Water OIT Pipeline",
        &[Some(wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Vertex>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![
                0 => Float32x3,
                1 => Float32x3,
                2 => Float32x4,
                3 => Float32x2,
                4 => Uint32x4,
                5 => Float32x4,
            ],
        })],
    );

    let oit_composite_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("TREOVL OIT Composite Shader"),
        source: wgpu::ShaderSource::Wgsl(OIT_COMPOSITE_SRC.into()),
    });
    let oit_composite_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("OIT Composite Layout"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    multisampled: false,
                    view_dimension: wgpu::TextureViewDimension::D2,
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    multisampled: false,
                    view_dimension: wgpu::TextureViewDimension::D2,
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
        ],
    });
    let oit_composite_pipeline_layout =
        device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("OIT Composite Pipeline Layout"),
            bind_group_layouts: &[Some(&oit_composite_layout)],
            immediate_size: 0,
        });
    let oit_composite_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("TREOVL OIT Composite Pipeline"),
        layout: Some(&oit_composite_pipeline_layout),
        vertex: wgpu::VertexState {
            module: &oit_composite_shader,
            entry_point: Some("vs_fullscreen"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module: &oit_composite_shader,
            entry_point: Some("fs_composite"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
                blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    });

    let sky_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("TREOVL Sky Shader"),
        source: wgpu::ShaderSource::Wgsl(SKY_SHADER_SRC.into()),
    });
    let sky_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("TREOVL Sky Pipeline Layout"),
        bind_group_layouts: &[Some(&scene_bind_group_layout)],
        immediate_size: 0,
    });
    let sky_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("TREOVL Sky Pipeline"),
        layout: Some(&sky_pipeline_layout),
        vertex: wgpu::VertexState {
            module: &sky_shader,
            entry_point: Some("vs_sky"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module: &sky_shader,
            entry_point: Some("fs_sky"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[
                Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8UnormSrgb,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                }),
                Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                }),
                Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8UnormSrgb,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                }),
            ],
        }),
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            cull_mode: None,
            ..Default::default()
        },
        // The pass carries a depth attachment, so the sky pipeline must name
        // the same format: it never writes and always passes the test.
        depth_stencil: Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth32Float,
            depth_write_enabled: Some(false),
            depth_compare: Some(wgpu::CompareFunction::Always),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    });

    let terrain_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("TREOVL Terrain Shader"),
        source: wgpu::ShaderSource::Wgsl(TERRAIN_SHADER_SRC.into()),
    });
    let terrain_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("TREOVL Terrain Splat Pipeline"),
        layout: Some(&terrain_pipeline_layout),
        vertex: wgpu::VertexState {
            module: &terrain_shader,
            entry_point: Some("vs_terrain"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<Vertex>() as wgpu::BufferAddress,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &wgpu::vertex_attr_array![
                    0 => Float32x3,
                    1 => Float32x3,
                    2 => Float32x4,
                    3 => Float32x2,
                    4 => Uint32x4,
                    5 => Float32x4,
                ],
            })],
        },
        fragment: Some(wgpu::FragmentState {
            module: &terrain_shader,
            entry_point: Some("fs_terrain"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[
                Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8UnormSrgb,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                }),
                Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                }),
                Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8UnormSrgb,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                }),
            ],
        }),
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth32Float,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::LessEqual),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    });

    let terrain_bake_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("TREOVL Terrain Bake Shader"),
        source: wgpu::ShaderSource::Wgsl(TERRAIN_BAKE_SRC.into()),
    });
    let terrain_bake_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("TREOVL Terrain Bake Layout"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::StorageTexture {
                    access: wgpu::StorageTextureAccess::WriteOnly,
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    view_dimension: wgpu::TextureViewDimension::D2,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 3,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 4,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 5,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 6,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
        ],
    });
    let terrain_bake_pipeline_layout =
        device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("TREOVL Terrain Bake Pipeline Layout"),
            bind_group_layouts: &[Some(&terrain_bake_layout)],
            immediate_size: 0,
        });
    let terrain_bake_pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some("TREOVL Terrain Bake Pipeline"),
        layout: Some(&terrain_bake_pipeline_layout),
        module: &terrain_bake_shader,
        entry_point: Some("bake"),
        compilation_options: wgpu::PipelineCompilationOptions::default(),
        cache: None,
    });

    // ---- Hi-Z occlusion culling -----------------------------------------
    // Depth pyramid: level 0 is the max of 2x2 depth texels, each next level
    // halves the previous one. The test pass reads it to hide fully occluded
    // indirect draws.
    let hiz_build0_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("TREOVL Hi-Z Build Shader"),
        source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/hiz_build0.wgsl").into()),
    });
    let hiz_build0_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Hi-Z Build Layout"),
        entries: &[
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
                ty: wgpu::BindingType::StorageTexture {
                    access: wgpu::StorageTextureAccess::WriteOnly,
                    format: wgpu::TextureFormat::R32Float,
                    view_dimension: wgpu::TextureViewDimension::D2,
                },
                count: None,
            },
        ],
    });
    let hiz_build0_pipeline_layout =
        device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Hi-Z Build Pipeline Layout"),
            bind_group_layouts: &[Some(&hiz_build0_layout)],
            immediate_size: 0,
        });
    let hiz_build0_pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some("TREOVL Hi-Z Build Pipeline"),
        layout: Some(&hiz_build0_pipeline_layout),
        module: &hiz_build0_shader,
        entry_point: Some("build"),
        compilation_options: wgpu::PipelineCompilationOptions::default(),
        cache: None,
    });

    let hiz_downsample_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("TREOVL Hi-Z Downsample Shader"),
        source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/hiz_downsample.wgsl").into()),
    });
    let hiz_downsample_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Hi-Z Downsample Layout"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Texture {
                    multisampled: false,
                    view_dimension: wgpu::TextureViewDimension::D2,
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::StorageTexture {
                    access: wgpu::StorageTextureAccess::WriteOnly,
                    format: wgpu::TextureFormat::R32Float,
                    view_dimension: wgpu::TextureViewDimension::D2,
                },
                count: None,
            },
        ],
    });
    let hiz_downsample_pipeline_layout =
        device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Hi-Z Downsample Pipeline Layout"),
            bind_group_layouts: &[Some(&hiz_downsample_layout)],
            immediate_size: 0,
        });
    let hiz_downsample_pipeline =
        device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("TREOVL Hi-Z Downsample Pipeline"),
            layout: Some(&hiz_downsample_pipeline_layout),
            module: &hiz_downsample_shader,
            entry_point: Some("downsample"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            cache: None,
        });

    let occlusion_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("TREOVL Occlusion Test Shader"),
        source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/occlusion.wgsl").into()),
    });
    let occlusion_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Occlusion Test Layout"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: false },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 3,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Texture {
                    multisampled: false,
                    view_dimension: wgpu::TextureViewDimension::D2,
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                },
                count: None,
            },
        ],
    });
    let occlusion_pipeline_layout =
        device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Occlusion Test Pipeline Layout"),
            bind_group_layouts: &[Some(&occlusion_layout)],
            immediate_size: 0,
        });
    let occlusion_pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some("TREOVL Occlusion Test Pipeline"),
        layout: Some(&occlusion_pipeline_layout),
        module: &occlusion_shader,
        entry_point: Some("cull"),
        compilation_options: wgpu::PipelineCompilationOptions::default(),
        cache: None,
    });

    // Compute rasterizer of the visibility ID pass: one workgroup per
    // triangle, no graphics pipeline, no helper lanes.
    let vb_raster_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("TREOVL Visibility Raster Shader"),
        source: wgpu::ShaderSource::Wgsl(VB_RASTER_SRC.into()),
    });
    let vb_raster_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Visibility Raster Layout"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 3,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Texture {
                    multisampled: false,
                    view_dimension: wgpu::TextureViewDimension::D2,
                    sample_type: wgpu::TextureSampleType::Depth,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 4,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::StorageTexture {
                    access: wgpu::StorageTextureAccess::WriteOnly,
                    format: wgpu::TextureFormat::Rg32Uint,
                    view_dimension: wgpu::TextureViewDimension::D2,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 5,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 6,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
        ],
    });
    let vb_raster_pipeline_layout =
        device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Visibility Raster Pipeline Layout"),
            bind_group_layouts: &[Some(&scene_bind_group_layout), Some(&vb_raster_layout)],
            immediate_size: 0,
        });
    let vb_raster_pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some("TREOVL Visibility Raster Pipeline"),
        layout: Some(&vb_raster_pipeline_layout),
        module: &vb_raster_shader,
        entry_point: Some("raster"),
        compilation_options: wgpu::PipelineCompilationOptions::default(),
        cache: None,
    });

    // Compaction: append the surviving indirect args into one region per
    // pipeline kind, counted by atomics on the GPU.
    let compaction_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("TREOVL Compaction Shader"),
        source: wgpu::ShaderSource::Wgsl(COMPACTION_SRC.into()),
    });
    let compaction_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Compaction Layout"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: false },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 3,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: false },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 4,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
        ],
    });
    let compaction_pipeline_layout =
        device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Compaction Pipeline Layout"),
            bind_group_layouts: &[Some(&compaction_layout)],
            immediate_size: 0,
        });
    let compaction_pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some("TREOVL Compaction Pipeline"),
        layout: Some(&compaction_pipeline_layout),
        module: &compaction_shader,
        entry_point: Some("compact"),
        compilation_options: wgpu::PipelineCompilationOptions::default(),
        cache: None,
    });

    // ---- Visibility buffer ----------------------------------------------
    // The ID pass rasterizes the expanded position stream (WGSL has no
    // primitive index) and the resolve shades every pixel exactly once.
    let vb_id_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("TREOVL Visibility ID Shader"),
        source: wgpu::ShaderSource::Wgsl(VB_ID_SRC.into()),
    });
    let id_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("Visibility ID Pipeline Layout"),
        bind_group_layouts: &[Some(&scene_bind_group_layout)],
        immediate_size: 0,
    });
    let id_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("TREOVL Visibility ID Pipeline"),
        layout: Some(&id_pipeline_layout),
        vertex: wgpu::VertexState {
            module: &vb_id_shader,
            entry_point: Some("vs_id"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[
                Some(wgpu::VertexBufferLayout {
                    array_stride: 12,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x3],
                }),
                Some(wgpu::VertexBufferLayout {
                    array_stride: 64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![
                        7 => Float32x4,
                        8 => Float32x4,
                        9 => Float32x4,
                        10 => Float32x4,
                    ],
                }),
            ],
        },
        fragment: Some(wgpu::FragmentState {
            module: &vb_id_shader,
            entry_point: Some("fs_id"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: wgpu::TextureFormat::Rg32Uint,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth32Float,
            depth_write_enabled: Some(false),
            depth_compare: Some(wgpu::CompareFunction::LessEqual),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    });

    let vb_resolve_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("TREOVL Visibility Resolve Shader"),
        source: wgpu::ShaderSource::Wgsl(VB_RESOLVE_SRC.into()),
    });
    let vb_resolve_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Visibility Resolve Layout"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    multisampled: false,
                    view_dimension: wgpu::TextureViewDimension::D2,
                    sample_type: wgpu::TextureSampleType::Uint,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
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
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 3,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 4,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            // One-shot numeric debug of the terrain resolve.
            wgpu::BindGroupLayoutEntry {
                binding: 5,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: false },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            // Expanded ID positions, to compare against the vertex fetch.
            wgpu::BindGroupLayoutEntry {
                binding: 6,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
        ],
    });
    let vb_resolve_pipeline_layout =
        device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Visibility Resolve Pipeline Layout"),
            bind_group_layouts: &[
                Some(&scene_bind_group_layout),
                Some(&bindless_texture_bind_group_layout),
                Some(&vb_resolve_layout),
                Some(&shadow_bind_group_layout),
            ],
            immediate_size: 0,
        });
    let vb_resolve_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("TREOVL Visibility Resolve Pipeline"),
        layout: Some(&vb_resolve_pipeline_layout),
        vertex: wgpu::VertexState {
            module: &vb_resolve_shader,
            entry_point: Some("vs_fullscreen"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module: &vb_resolve_shader,
            entry_point: Some("fs_resolve"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[
                Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8UnormSrgb,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                }),
                Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                }),
                Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8UnormSrgb,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                }),
            ],
        }),
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth32Float,
            depth_write_enabled: Some(false),
            depth_compare: Some(wgpu::CompareFunction::Always),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    });

    // Terrain resolve: its own pass because the terrain shader needs the
    // legacy texture group and the lightmap group (four groups is the limit).
    let vb_terrain_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("TREOVL Visibility Terrain Resolve Shader"),
        source: wgpu::ShaderSource::Wgsl(VB_TERRAIN_SRC.into()),
    });
    let vb_terrain_pipeline_layout =
        device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Visibility Terrain Resolve Pipeline Layout"),
            bind_group_layouts: &[
                Some(&scene_bind_group_layout),
                Some(&vb_resolve_layout),
                Some(&texture_bind_group_layout),
                Some(&terrain_lightmap_layout),
            ],
            immediate_size: 0,
        });
    let vb_terrain_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("TREOVL Visibility Terrain Resolve Pipeline"),
        layout: Some(&vb_terrain_pipeline_layout),
        vertex: wgpu::VertexState {
            module: &vb_terrain_shader,
            entry_point: Some("vs_fullscreen"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module: &vb_terrain_shader,
            entry_point: Some("fs_terrain"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[
                Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8UnormSrgb,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                }),
                Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                }),
                Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8UnormSrgb,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                }),
            ],
        }),
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth32Float,
            depth_write_enabled: Some(false),
            depth_compare: Some(wgpu::CompareFunction::Always),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    });

    let flat_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("TREOVL Flat Mesh Shader"),
        source: wgpu::ShaderSource::Wgsl(FLAT_SHADER_SRC.into()),
    });
    let flat_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("Flat Mesh Pipeline Layout"),
        bind_group_layouts: &[Some(&scene_bind_group_layout)],
        immediate_size: 0,
    });
    let mesh_flat_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("TREOVL Flat Mesh Pipeline"),
        layout: Some(&flat_pipeline_layout),
        vertex: wgpu::VertexState {
            module: &flat_shader,
            entry_point: Some("vs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[
                Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Vertex>() as wgpu::BufferAddress,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![
                        0 => Float32x3,
                        1 => Float32x3,
                        2 => Float32x4,
                        3 => Float32x2,
                        4 => Uint32x4,
                        5 => Float32x4,
                    ],
                }),
                Some(wgpu::VertexBufferLayout {
                    array_stride: 64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![
                        7 => Float32x4,
                        8 => Float32x4,
                        9 => Float32x4,
                        10 => Float32x4,
                    ],
                }),
            ],
        },
        fragment: Some(wgpu::FragmentState {
            module: &flat_shader,
            entry_point: Some("fs_flat"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[
                Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8UnormSrgb,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                }),
                Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                }),
                Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8UnormSrgb,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                }),
            ],
        }),
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth32Float,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::LessEqual),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    });

    let grid_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("Grid Pipeline Layout"),
        bind_group_layouts: &[Some(&scene_bind_group_layout)],
        immediate_size: 0,
    });

    let grid_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("TREOVL 3D Ground Grid Pipeline"),
        layout: Some(&grid_pipeline_layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_grid"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<GridVertex>() as wgpu::BufferAddress,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x4],
            })],
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_grid"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[
                Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8UnormSrgb,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                }),
                Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::empty(),
                }),
                // Mesh-only SSR attachment: overlays must not write here.
                Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8UnormSrgb,
                    blend: None,
                    write_mask: wgpu::ColorWrites::empty(),
                }),
            ],
        }),
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::LineList,
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth32Float,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::LessEqual),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    });

    let grid_fullscreen_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("TREOVL Infinite Grid Pipeline"),
        layout: Some(&grid_pipeline_layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_infinite_grid"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_infinite_grid"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[
                Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8UnormSrgb,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                }),
                Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    blend: None,
                    write_mask: wgpu::ColorWrites::empty(),
                }),
                Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8UnormSrgb,
                    blend: None,
                    write_mask: wgpu::ColorWrites::empty(),
                }),
            ],
        }),
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth32Float,
            depth_write_enabled: Some(false),
            depth_compare: Some(wgpu::CompareFunction::LessEqual),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    });

    let particle_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("TREOVL Particle Shader"),
        source: wgpu::ShaderSource::Wgsl(PARTICLE_SHADER_SRC.into()),
    });
    let particle_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("Particle Pipeline Layout"),
        bind_group_layouts: &[Some(&scene_bind_group_layout)],
        immediate_size: 0,
    });
    let particle_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("TREOVL Additive Particle Pipeline"),
        layout: Some(&particle_pipeline_layout),
        vertex: wgpu::VertexState {
            module: &particle_shader,
            entry_point: Some("vs_particle"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<ParticleVertex>() as wgpu::BufferAddress,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &wgpu::vertex_attr_array![
                    0 => Float32x2,
                    1 => Float32x3,
                    2 => Float32x4,
                    3 => Float32x2,
                ],
            })],
        },
        fragment: Some(wgpu::FragmentState {
            module: &particle_shader,
            entry_point: Some("fs_particle"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[
                Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8UnormSrgb,
                    blend: Some(wgpu::BlendState {
                        color: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::SrcAlpha,
                            dst_factor: wgpu::BlendFactor::One,
                            operation: wgpu::BlendOperation::Add,
                        },
                        alpha: wgpu::BlendComponent::REPLACE,
                    }),
                    write_mask: wgpu::ColorWrites::ALL,
                }),
                Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::empty(),
                }),
                Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8UnormSrgb,
                    blend: None,
                    write_mask: wgpu::ColorWrites::empty(),
                }),
            ],
        }),
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth32Float,
            depth_write_enabled: Some(false),
            depth_compare: Some(wgpu::CompareFunction::LessEqual),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    });

    // Surface wire overlay: line-list, alpha blended, but it does not write
    // depth and uses a negative bias so the coincident mesh does not occlude it.
    let surface_wire_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("TREOVL Surface Wire Pipeline"),
        layout: Some(&grid_pipeline_layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_grid"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<GridVertex>() as wgpu::BufferAddress,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x4],
            })],
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_grid"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[
                Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8UnormSrgb,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                }),
                Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::empty(),
                }),
                // Mesh-only SSR attachment: overlays must not write here.
                Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8UnormSrgb,
                    blend: None,
                    write_mask: wgpu::ColorWrites::empty(),
                }),
            ],
        }),
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::LineList,
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth32Float,
            depth_write_enabled: Some(false),
            // Line topology cannot use a depth bias, so the wire vertices are
            // nudged along their normals at upload time. A normal depth test
            // then keeps back-facing wire edges hidden behind the solid mesh.
            depth_compare: Some(wgpu::CompareFunction::LessEqual),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    });

    let skeleton_xray_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("TREOVL X-Ray Skeleton Pipeline"),
        layout: Some(&grid_pipeline_layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_grid"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<GridVertex>() as wgpu::BufferAddress,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x4],
            })],
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_grid"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[
                Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8UnormSrgb,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                }),
                Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::empty(),
                }),
                // Mesh-only SSR attachment: overlays must not write here.
                Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8UnormSrgb,
                    blend: None,
                    write_mask: wgpu::ColorWrites::empty(),
                }),
            ],
        }),
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::LineList,
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth32Float,
            depth_write_enabled: Some(false),
            depth_compare: Some(wgpu::CompareFunction::Always), // X-RAY: draws directly on top
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    });

    let skeleton_depth_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("TREOVL Depth-Tested Skeleton Pipeline"),
        layout: Some(&grid_pipeline_layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_grid"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<GridVertex>() as wgpu::BufferAddress,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x4],
            })],
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_grid"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[
                Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8UnormSrgb,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                }),
                Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::empty(),
                }),
                // Mesh-only SSR attachment: overlays must not write here.
                Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8UnormSrgb,
                    blend: None,
                    write_mask: wgpu::ColorWrites::empty(),
                }),
            ],
        }),
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::LineList,
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth32Float,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::LessEqual), // Hidden when inside mesh
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    });

    let gizmo_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("Gizmo Pipeline Layout"),
        bind_group_layouts: &[],
        immediate_size: 0,
    });

    let gizmo_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("TREOVL 3D Axis Gizmo Pipeline"),
        layout: Some(&gizmo_pipeline_layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_gizmo"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<GridVertex>() as wgpu::BufferAddress,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x4],
            })],
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_gizmo"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[
                Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8UnormSrgb,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                }),
                Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::empty(),
                }),
                // Mesh-only SSR attachment: overlays must not write here.
                Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8UnormSrgb,
                    blend: None,
                    write_mask: wgpu::ColorWrites::empty(),
                }),
            ],
        }),
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth32Float,
            depth_write_enabled: Some(false),
            depth_compare: Some(wgpu::CompareFunction::Always),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    });

    Ok(Pipelines {
        mesh_pipeline,
        mesh_blend_pipeline,
        sky_pipeline,
        water_pipeline,
        mesh_blend_oit_pipeline,
        water_oit_pipeline,
        oit_composite_pipeline,
        oit_composite_layout,
        terrain_pipeline,
        terrain_bake_pipeline,
        terrain_bake_layout,
        terrain_lightmap_layout,
        default_terrain_lightmap_bind_group,
        mesh_flat_pipeline,
        grid_pipeline,
        grid_fullscreen_pipeline,
        particle_pipeline,
        surface_wire_pipeline,
        skeleton_xray_pipeline,
        skeleton_depth_pipeline,
        gizmo_pipeline,
        scene_bind_group_layout,
        scene_buffer,
        bones_buffer,
        scene_bind_group,
        texture_bind_group_layout,
        bindless_texture_bind_group_layout,
        bindless_capacity,
        texture_compression: device
            .features()
            .contains(wgpu::Features::TEXTURE_COMPRESSION_BC),
        default_sampler,
        default_texture_bind_group,
        fallback_normal_view,
        fallback_mask_view,
        fallback_diffuse_view: fallback_view,
        env_placeholder,
        env_placeholder_view,
        env_view: None,
        env_sampler,
        ao_placeholder,
        ao_placeholder_view,
        ao_view: None,
        prev_depth_texture,
        prev_depth_view,
        shadow_sampler,
        shadow_texture,
        shadow_view,
        shadow_far_texture,
        shadow_far_view,
        shadow_far_buffer,
        shadow_far_scene_bind_group,
        point_shadow_placeholder,
        point_shadow_placeholder_view,
        point_shadow_view: None,
        reflection_placeholder,
        reflection_placeholder_view,
        ssr_source_view: None,
        reflection_view: None,
        shadow_bind_group_layout,
        shadow_buffer,
        shadow_scene_bind_group,
        shadow_bind_group,
        shadow_pipeline,
        hiz_build0_pipeline,
        hiz_build0_layout,
        hiz_downsample_pipeline,
        hiz_downsample_layout,
        occlusion_pipeline,
        occlusion_layout,
        compaction_pipeline,
        compaction_layout,
        id_pipeline,
        vb_resolve_pipeline,
        vb_resolve_layout,
        vb_terrain_pipeline,
        vb_raster_pipeline,
        vb_raster_layout,
    })
}

impl Pipelines {
    /// Point the mesh shader's reflection binding at the SSR resolve output.
    pub fn set_reflection_view(&mut self, device: &wgpu::Device, view: wgpu::TextureView) {
        self.reflection_view = Some(view);
        let (w, h) = (
            self.prev_depth_texture.width(),
            self.prev_depth_texture.height(),
        );
        self.resize_prev_depth(device, w.max(1), h.max(1), true);
    }

    /// Bind the cube depth map produced by the point-light shadow passes.
    pub fn set_point_shadow_view(&mut self, device: &wgpu::Device, view: wgpu::TextureView) {
        self.point_shadow_view = Some(view);
        let (w, h) = (
            self.prev_depth_texture.width(),
            self.prev_depth_texture.height(),
        );
        self.resize_prev_depth(device, w.max(1), h.max(1), true);
    }

    /// Expose the mesh-only SSR source texture for raw buffer inspection.
    pub fn set_ssr_source_view(&mut self, device: &wgpu::Device, view: wgpu::TextureView) {
        self.ssr_source_view = Some(view);
        let (w, h) = (
            self.prev_depth_texture.width(),
            self.prev_depth_texture.height(),
        );
        self.resize_prev_depth(device, w.max(1), h.max(1), true);
    }

    /// Point the mesh shader's AO binding at the filtered CORTAO output.
    pub fn set_ao_view(&mut self, device: &wgpu::Device, view: wgpu::TextureView) {
        self.ao_view = Some(view);
        self.shadow_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Shadow + CORTAO AO Bind Group"),
            layout: &self.shadow_bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&self.shadow_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.shadow_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(self.ao_view.as_ref().unwrap()),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(
                        self.env_view.as_ref().unwrap_or(&self.env_placeholder_view),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::Sampler(&self.env_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::TextureView(&self.shadow_far_view),
                },
                wgpu::BindGroupEntry {
                    binding: 6,
                    resource: wgpu::BindingResource::TextureView(
                        self.reflection_view
                            .as_ref()
                            .unwrap_or(&self.reflection_placeholder_view),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 7,
                    resource: wgpu::BindingResource::TextureView(
                        self.ssr_source_view
                            .as_ref()
                            .unwrap_or(&self.reflection_placeholder_view),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 8,
                    resource: wgpu::BindingResource::TextureView(
                        self.point_shadow_view
                            .as_ref()
                            .unwrap_or(&self.point_shadow_placeholder_view),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 9,
                    resource: wgpu::BindingResource::Sampler(&self.shadow_sampler),
                },
            ],
        });
    }

    /// Replace the environment map sampled for ambient lighting.
    pub fn set_env_view(&mut self, device: &wgpu::Device, view: wgpu::TextureView) {
        self.env_view = Some(view);
        // Reuse the AO refresh path to rebuild the combined bind group.
        let (w, h) = (
            self.prev_depth_texture.width(),
            self.prev_depth_texture.height(),
        );
        self.prev_depth_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Prev Depth (rebind)"),
            size: wgpu::Extent3d {
                width: w.max(1),
                height: h.max(1),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float,
            usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        self.prev_depth_view = self.prev_depth_texture.create_view(&Default::default());
        self.shadow_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Shadow + AO + HDRI Bind Group"),
            layout: &self.shadow_bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&self.shadow_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.shadow_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(
                        self.ao_view.as_ref().unwrap_or(&self.ao_placeholder_view),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(self.env_view.as_ref().unwrap()),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::Sampler(&self.env_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::TextureView(&self.shadow_far_view),
                },
                wgpu::BindGroupEntry {
                    binding: 6,
                    resource: wgpu::BindingResource::TextureView(
                        self.reflection_view
                            .as_ref()
                            .unwrap_or(&self.reflection_placeholder_view),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 7,
                    resource: wgpu::BindingResource::TextureView(
                        self.ssr_source_view
                            .as_ref()
                            .unwrap_or(&self.reflection_placeholder_view),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 8,
                    resource: wgpu::BindingResource::TextureView(
                        self.point_shadow_view
                            .as_ref()
                            .unwrap_or(&self.point_shadow_placeholder_view),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 9,
                    resource: wgpu::BindingResource::Sampler(&self.shadow_sampler),
                },
            ],
        });
    }

    /// Resize the previous-frame depth texture used by the AO lookup and
    /// refresh the bind group that samples it.
    pub fn resize_prev_depth(
        &mut self,
        device: &wgpu::Device,
        width: u32,
        height: u32,
        force: bool,
    ) {
        if !force
            && self.prev_depth_texture.width() == width
            && self.prev_depth_texture.height() == height
        {
            return;
        }
        self.prev_depth_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Previous Frame Depth (SSAO)"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float,
            usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        self.prev_depth_view = self.prev_depth_texture.create_view(&Default::default());
        self.shadow_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Shadow + AO Bind Group"),
            layout: &self.shadow_bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&self.shadow_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.shadow_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(
                        self.ao_view.as_ref().unwrap_or(&self.ao_placeholder_view),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(
                        self.env_view.as_ref().unwrap_or(&self.env_placeholder_view),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::Sampler(&self.env_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::TextureView(&self.shadow_far_view),
                },
                wgpu::BindGroupEntry {
                    binding: 6,
                    resource: wgpu::BindingResource::TextureView(
                        self.reflection_view
                            .as_ref()
                            .unwrap_or(&self.reflection_placeholder_view),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 7,
                    resource: wgpu::BindingResource::TextureView(
                        self.ssr_source_view
                            .as_ref()
                            .unwrap_or(&self.reflection_placeholder_view),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 8,
                    resource: wgpu::BindingResource::TextureView(
                        self.point_shadow_view
                            .as_ref()
                            .unwrap_or(&self.point_shadow_placeholder_view),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 9,
                    resource: wgpu::BindingResource::Sampler(&self.shadow_sampler),
                },
            ],
        });
    }
}
#[cfg(test)]
mod shader_tests {
    use super::{
        FLAT_SHADER_SRC, SHADER_SRC, SKY_SHADER_SRC, SceneUniform, TERRAIN_BAKE_SRC,
        TERRAIN_SHADER_SRC, WATER_SHADER_SRC,
    };
    fn validate(src: &str, name: &str) {
        let module = wgpu::naga::front::wgsl::parse_str(src)
            .unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(src)));
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap_or_else(|e| panic!("{name}: {e:?}"));
    }

    /// WGSL structs must declare `inv_view_proj` between point colors and the
    /// lightmap controls, otherwise the sliders write into the wrong bytes.
    /// The environment tail (lights, ambient, fog) follows the tile controls.
    #[test]
    fn scene_uniform_lightmap_layout() {
        assert_eq!(std::mem::offset_of!(SceneUniform, inv_view_proj), 544);
        assert_eq!(std::mem::offset_of!(SceneUniform, lightmap_uv), 608);
        assert_eq!(std::mem::offset_of!(SceneUniform, lightmap_extra), 624);
        assert_eq!(std::mem::offset_of!(SceneUniform, light0_dir), 704);
        assert_eq!(std::mem::offset_of!(SceneUniform, sky), 816);
        assert_eq!(std::mem::offset_of!(SceneUniform, sun), 1456);
        assert_eq!(std::mem::offset_of!(SceneUniform, terrain_grid), 1488);
        assert_eq!(std::mem::size_of::<SceneUniform>(), 1504);
    }

    #[test]
    fn mesh_shaders_are_valid_wgsl() {
        validate(SHADER_SRC, "mesh.wgsl");
        validate(FLAT_SHADER_SRC, "mesh_flat.wgsl");
        validate(TERRAIN_SHADER_SRC, "terrain.wgsl");
        validate(TERRAIN_BAKE_SRC, "terrain_bake.wgsl");
        validate(SKY_SHADER_SRC, "sky.wgsl");
        validate(WATER_SHADER_SRC, "water.wgsl");
    }
}
