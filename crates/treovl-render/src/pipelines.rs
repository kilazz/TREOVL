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

mod build;
pub(crate) use build::create_pipelines;

#[cfg(test)]
mod shader_tests;
mod views;
