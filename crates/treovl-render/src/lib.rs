mod ao_temporal;
pub mod camera;
mod compress;
pub mod cortao;
mod dds;
mod frame;
pub mod gizmo;
pub mod grid;
pub mod hdri;
mod pass;
pub mod pipelines;
mod point_shadow;
mod ssr;
pub mod targets;
pub mod texture;
mod upload;

pub use camera::{ViewportCamera, look_at_rh, perspective_rh_zo};
pub use gizmo::build_gpu_gizmo_vertices;
pub use grid::build_gpu_grid_vertices;
pub use texture::TextureData;
pub use upload::map_palette_slot;

use anyhow::{Context, Result, bail};
use std::collections::HashMap;
use std::time::Instant;
use texture::RgbaBuffer;

/// Convert TREOVL geometry skin matrices to the renderer's `BonesUniform`.
///
/// Geometry stores row-vector matrices with the translation in the last row,
/// while the mesh shader multiplies `matrix * vec4(position, 1)` and converts
/// the Z-up chunk space to Y-up before skinning. The conversion transposes the
/// row-vector matrix and conjugates it with the Z-up -> Y-up axis swap, so the
/// result can be written into `BonesUniform.matrices` unchanged.
pub fn geometry_skin_palette(
    matrices: &[treovl_core::engine::assets::geometry::Mat4],
) -> Vec<glam::Mat4> {
    // (x, y, z) -> (x, -z, y): maps Z-up chunk space into the Y-up render space.
    let axis = glam::Mat4::from_cols_array(&[
        1.0, 0.0, 0.0, 0.0, //
        0.0, 0.0, 1.0, 0.0, //
        0.0, -1.0, 0.0, 0.0, //
        0.0, 0.0, 0.0, 1.0,
    ]);
    matrices
        .iter()
        .map(|matrix| {
            let rows = matrix.m;
            // Column 0 is the original row 0: this is the transpose that turns
            // the game's row-vector matrix into a column-vector matrix.
            let column_major = glam::Mat4::from_cols_array(&[
                rows[0][0], rows[0][1], rows[0][2], rows[0][3], rows[1][0], rows[1][1], rows[1][2],
                rows[1][3], rows[2][0], rows[2][1], rows[2][2], rows[2][3], rows[3][0], rows[3][1],
                rows[3][2], rows[3][3],
            ]);
            axis * column_major * axis.transpose()
        })
        .collect()
}

#[cfg(test)]
mod mip_chain_tests {
    use super::build_mip_chain;

    #[test]
    fn mip_chain_halves_and_averages() {
        // 4x4 checker of black and white pixels.
        let mut rgba = vec![0u8; 4 * 4 * 4];
        for y in 0..4usize {
            for x in 0..4usize {
                let v = if (x + y) % 2 == 0 { 255 } else { 0 };
                let i = (y * 4 + x) * 4;
                rgba[i..i + 3].fill(v);
                rgba[i + 3] = 255;
            }
        }
        let mips = build_mip_chain(&rgba, 4, 4);
        assert_eq!(mips.len(), 3);
        assert_eq!((mips[1].0, mips[1].1), (2, 2));
        assert_eq!((mips[2].0, mips[2].1), (1, 1));
        // two black and two white texels average to 127 in every channel
        assert!(
            mips[1]
                .2
                .chunks(4)
                .all(|texel| texel[..3].iter().all(|c| *c == 127))
        );
    }

    #[test]
    fn mip_chain_rejects_short_data() {
        assert!(build_mip_chain(&[0; 4], 4, 4).is_empty());
        assert!(build_mip_chain(&[], 0, 0).is_empty());
    }
}

#[cfg(test)]
mod geometry_palette_tests;

use pipelines::{ParticleVertex, Pipelines, create_pipelines};
use targets::RenderTargetManager;
use treovl_core::engine::math::{GridVertex, Vector2, Vector3, Vector4};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RenderOptions {
    pub is_skinning_enabled: bool,
    pub show_grid: bool,
    /// Show the 3D coordinate axis gizmo.
    pub show_axes: bool,
    pub show_wire: bool,
    /// Opaque textured geometry goes through the visibility buffer (ID pass +
    /// fullscreen material resolve) instead of the forward mesh pipeline.
    pub visibility_buffer: bool,
    pub show_xray: bool,
    /// Color the mesh by vertex joint weights (skin-binding debug view).
    pub skin_debug: bool,
    pub smooth_weights: bool,
    pub shadows: bool,
    pub ao: bool,
    /// Strength of screen-space reflections mixed over the environment.
    pub ssr_strength: f32,
    /// Shared camera far plane (meshes and levels use the same value).
    pub far_plane: f32,
    /// Palette slot to heatmap, or None for the smooth all-bone blend.
    pub skin_debug_bone: Option<u32>,
    /// Draw a translucent wire grid ON the solid surface (not a hollow shell).
    pub surface_wire: bool,
    /// Alpha of the surface wire overlay, 0..1.
    pub wire_opacity: f32,
    /// Multiplier applied to the final shaded color.
    pub brightness: f32,
    /// Lighting preset index (0 Ground, 1 Underground, 2 Town, 3 Sky).
    pub light_set: u8,
    /// Point lights imported from the level (at most 8 are uploaded).
    pub point_lights: [PointLight; 8],
    pub point_light_count: usize,
    /// 0 = normal shading, 1.. = visualize an intermediate buffer.
    pub debug_view: u8,
    pub size: (u32, u32),
    pub bounds_min: [f32; 3],
    pub bounds_max: [f32; 3],
    /// Terrain lightmap UV: scale_u, scale_v, offset_u, offset_v.
    pub lightmap_uv: [f32; 4],
    /// rotation(rad), intensity, ambient, flip_v.
    pub lightmap_extra: [f32; 4],
    pub mask_debug0: [f32; 4],
    pub mask_debug1: [f32; 4],
    pub tile_debug0: [f32; 4],
    pub tile_debug1: [f32; 4],
    /// Directional lights, ambient, fog and background of the scene.
    pub lighting: SceneLighting,
    /// Seconds since the viewport started redrawing, for animated surfaces.
    pub time: f32,
    /// Terrain grid: x width, y height, z cell spacing (0 when no terrain).
    pub terrain_grid: [f32; 4],
}

/// One point light from a level marker.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PointLight {
    pub position: [f32; 3],
    pub color: [f32; 3],
    pub radius: f32,
    pub intensity: f32,
}

/// What the last rendered frame cost, for the viewport statistics overlay.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RenderStats {
    pub draw_calls: u32,
    /// State batches the opaque draws collapse into (multi-draw groups).
    pub batches: u32,
    pub opaque_draws: u32,
    pub blended_draws: u32,
    /// Calls skipped by the frustum / group / category filters this frame.
    pub culled: u32,
    pub vertices: u32,
    pub triangles: u32,
    /// Milliseconds spent preparing and uploading draws.
    pub upload_ms: f32,
    /// Milliseconds spent rendering after scene setup, including upload.
    pub render_ms: f32,
    /// Raw visibility-buffer terrain probe: instance, triangle, three vertex
    /// indices, expanded position, first vertex words, clip w, material slot,
    /// perspective weights, screen positions and the winning pixel.
    pub vb_probe: [u32; 32],
    /// Whether the probe was filled by a visibility-buffer frame.
    pub vb_probe_valid: bool,
}

/// Directional lighting, ambient, fog and background of the scene.
///
/// The defaults are the fixed studio lighting the shaders used before a map
/// environment could drive them, so a scene without a preset is unchanged.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SceneLighting {
    /// First (key) light direction, pointing from the surface to the light.
    pub light0_dir: [f32; 3],
    pub light0_color: [f32; 3],
    /// Second (fill) light direction.
    pub light1_dir: [f32; 3],
    pub light1_color: [f32; 3],
    /// Ambient colour (grey 0.5 is the neutral default).
    pub ambient: [f32; 3],
    /// Fog colour; fog is off while `fog_end <= fog_start`.
    pub fog_color: [f32; 3],
    pub fog_start: f32,
    pub fog_end: f32,
    /// Viewport clear colour.
    pub background: [f32; 3],
    /// Sky dome: five rows of eight azimuth sectors (row 0 the horizon),
    /// linear RGB.
    pub sky: [[f32; 4]; 40],
    /// Draw the sky dome behind the geometry.
    pub sky_enabled: bool,
    /// Sun disc colour of the sky.
    pub sun_color: [f32; 3],
    /// Additive glare strength; zero draws no sun.
    pub glare: f32,
}

impl Default for SceneLighting {
    fn default() -> Self {
        Self {
            light0_dir: normalized([0.5, 0.85, 0.65]),
            light0_color: [1.0, 0.96, 0.88],
            light1_dir: normalized([-0.6, 0.35, -0.5]),
            light1_color: [0.45, 0.55, 0.7],
            ambient: [0.5, 0.5, 0.5],
            fog_color: [0.0; 3],
            fog_start: 0.0,
            fog_end: 0.0,
            background: [0.11, 0.11, 0.13],
            sky: [[0.0; 4]; 40],
            sky_enabled: false,
            sun_color: [1.0, 0.95, 0.8],
            glare: 0.0,
        }
    }
}

impl SceneLighting {
    pub fn fog_enabled(&self) -> bool {
        self.fog_end > self.fog_start
    }
}

fn normalized(v: [f32; 3]) -> [f32; 3] {
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if len > 1e-6 {
        [v[0] / len, v[1] / len, v[2] / len]
    } else {
        [0.0, 1.0, 0.0]
    }
}

/// Full mip chain of an RGBA8 image (level 0 first), each level the box filter
/// of the previous one. Used for the terrain atlas so the dense tile repeat in
/// the bake is sampled at a mip instead of point-sampled.
pub fn build_mip_chain(rgba: &[u8], width: u32, height: u32) -> Vec<(u32, u32, Vec<u8>)> {
    let mut out = Vec::new();
    if width == 0 || height == 0 || rgba.len() < (width as usize * height as usize * 4) {
        return out;
    }
    out.push((
        width,
        height,
        rgba[..width as usize * height as usize * 4].to_vec(),
    ));
    let (mut w, mut h) = (width, height);
    while w > 1 || h > 1 {
        let nw = (w / 2).max(1);
        let nh = (h / 2).max(1);
        let (pw, ph, previous) = &out[out.len() - 1];
        let mut next = vec![0u8; nw as usize * nh as usize * 4];
        for y in 0..nh {
            for x in 0..nw {
                let mut sum = [0u32; 4];
                let mut count = 0u32;
                for dy in 0..2 {
                    for dx in 0..2 {
                        let sx = x * 2 + dx;
                        let sy = y * 2 + dy;
                        if sx >= *pw || sy >= *ph {
                            continue;
                        }
                        let i = (sy * pw + sx) as usize * 4;
                        for channel in 0..4 {
                            sum[channel] += previous[i + channel] as u32;
                        }
                        count += 1;
                    }
                }
                let o = (y * nw + x) as usize * 4;
                for channel in 0..4 {
                    next[o + channel] = (sum[channel] / count.max(1)) as u8;
                }
            }
        }
        out.push((nw, nh, next));
        w = nw;
        h = nh;
    }
    out
}

/// One animated billboard particle, uploaded as six vertices by `set_particles`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ParticleData {
    pub position: [f32; 3],
    pub color: [f32; 4],
    /// World-space half-size.
    pub size: f32,
}

/// Category/level filter for the renderer diagnostic log.
///
/// `TREOVL_DEBUG=terrain,textures,occlusion,draws,...` selects categories;
/// `TREOVL_DEBUG=all` enables every category. `TREOVL_DEBUG_LEVEL=trace|info|warn`
/// sets the minimum level (info by default). Parsed once, so a debug session
/// needs no rebuild and the hot path only does a few string comparisons.
struct DebugLogConfig {
    categories: Vec<String>,
    all: bool,
    min_level: u8,
}

static DEBUG_LOG_CONFIG: std::sync::OnceLock<DebugLogConfig> = std::sync::OnceLock::new();

fn debug_config() -> &'static DebugLogConfig {
    DEBUG_LOG_CONFIG.get_or_init(|| {
        // Unset means the previous behaviour: every category is logged.
        // An explicitly set (even empty) value is a real filter.
        let spec = std::env::var("TREOVL_DEBUG");
        let categories: Vec<String> = spec
            .as_deref()
            .unwrap_or_default()
            .split(',')
            .map(|part| part.trim().to_ascii_lowercase())
            .filter(|part| !part.is_empty())
            .collect();
        let all = spec.is_err() || categories.iter().any(|part| part == "all");
        let level = std::env::var("TREOVL_DEBUG_LEVEL").unwrap_or_default();
        let min_level = match level.trim().to_ascii_lowercase().as_str() {
            "trace" => 0,
            "warn" => 2,
            _ => 1,
        };
        DebugLogConfig {
            categories,
            all,
            min_level,
        }
    })
}

fn level_rank(level: &str) -> u8 {
    match level {
        "trace" => 0,
        "warn" => 2,
        _ => 1,
    }
}

/// Writes a categorized, level-tagged line when the env filter allows it.
pub(crate) fn debug_log(category: &str, level: &str, line: &str) {
    let config = debug_config();
    if level_rank(level) < config.min_level {
        return;
    }
    if !config.all && !config.categories.iter().any(|entry| entry == category) {
        return;
    }
    append_debug_log(&format!("[{level}][{category}] {line}"));
}

/// Appends one diagnostic line to `treovl_debug.log` next to the executable.
///
/// The GUI does not capture stderr, so renderer diagnostics go to a file the
/// user (and the developer) can read after a run.
pub(crate) fn append_debug_log(line: &str) {
    use std::io::Write as _;
    let dir = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(std::path::Path::to_path_buf))
        .unwrap_or_else(std::env::temp_dir);
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("treovl_debug.log"))
    {
        let _ = writeln!(file, "{line}");
    }
}

pub struct SubmeshDrawData<'a> {
    pub positions: &'a [Vector3],
    pub indices: &'a [u32],
    pub normals: &'a [Vector3],
    pub tangents: &'a [Vector4],
    pub uvs: &'a [Vector2],
    pub joints: &'a [[u16; 4]],
    pub weights: &'a [Vector4],
    /// Whether this submesh carries usable joint indices and skin weights.
    ///
    /// A submesh without skin data has to stay in its bind pose. Defaulting the
    /// weight to 1.0 instead would bind the whole model to bone 0 and drag it along
    /// with that bone while the skeleton is drawn somewhere else.
    pub has_skin_data: bool,
    /// Heightfield: use the two-tile splat shader.
    pub is_terrain: bool,
    /// Maps the submesh's local joint indices onto skinning palette slots.
    /// `None` means the local indices already address the palette directly.
    pub joint_remap: Option<&'a [u16]>,
    pub texture: Option<TextureData<'a>>,
    pub normal_texture: Option<TextureData<'a>>,
    /// Specular/mask texture (R = gloss).
    pub mask_texture: Option<TextureData<'a>>,
    /// Render in the transparent OIT pass after opaque geometry.
    pub blend: bool,
    /// Draw with the animated water shader instead of the mesh shader.
    pub water: bool,
    /// False when the part is culled (hidden group, category or frustum): it
    /// stays uploaded so the batch cache survives camera movement, but the
    /// pass skips its draw calls.
    pub visible: bool,
    /// Discard fragments whose diffuse alpha is below one half (foliage).
    pub cutout: bool,
    /// Per-vertex colours (RGB multiplies diffuse; A multiplies alpha and cutout coverage).
    pub colors: &'a [Vector4],
    /// World transform of this instance (editor move / rotate / scale).
    pub transform: glam::Mat4,
}

struct CachedSubmeshBuffers {
    wire_buffer: Option<wgpu::Buffer>,
    wire_capacity: usize,
}

type TextureKey = (usize, u32, u32, usize, u32, u32, usize, u32, u32);

struct CachedTextureResource {
    _texture: wgpu::Texture,
    _view: wgpu::TextureView,
    _normal_texture: Option<wgpu::Texture>,
    _normal_view: Option<wgpu::TextureView>,
    _mask_texture: Option<wgpu::Texture>,
    _mask_view: Option<wgpu::TextureView>,
    bind_group: wgpu::BindGroup,
}

/// Shared texture arrays of the mesh pipeline's bindless material group.
///
/// Slot 0 is the neutral fallback material; every new texture combination is
/// appended. The group is rebuilt lazily, once per upload, with one entry per
/// live slot, so a frame with a thousand materials still binds one group.
struct BindlessTextures {
    /// Maximum number of material slots the bind group layout declares.
    capacity: u32,
    slot_of: HashMap<TextureKey, u32>,
    diffuse: Vec<wgpu::TextureView>,
    normal: Vec<wgpu::TextureView>,
    mask: Vec<wgpu::TextureView>,
    bind_group: Option<wgpu::BindGroup>,
    dirty: bool,
    overflow_warned: bool,
}

/// Cached inputs of the last terrain bake, used when LM controls change.
pub struct TerrainBakeInput<'a> {
    pub grid_w: u32,
    pub grid_h: u32,
    pub tiles: &'a [u32],
    pub atlas_rgba: &'a [u8],
    pub atlas_w: u32,
    pub atlas_h: u32,
    pub side: Option<&'a (u32, u32, Vec<u8>)>,
}

type TerrainBakeCache = (
    u32,
    u32,
    Vec<u32>,
    std::sync::Arc<(u32, u32, Vec<u8>)>,
    Option<std::sync::Arc<(u32, u32, Vec<u8>)>>,
);

#[derive(Clone, PartialEq, Eq)]
struct RenderStateKey {
    width: u32,
    height: u32,
    yaw_bits: u32,
    pitch_bits: u32,
    dist_bits: u32,
    target_bits: [u32; 3],
    fov_bits: u32,
    /// Far plane affects grid extent; include it so the frame is re-rendered.
    far_plane_bits: u32,
    lighting_mode: u32,
    point_light_count: usize,
    debug_view: u8,
    up_axis: u32,
    show_grid: bool,
    show_wire: bool,
    show_xray: bool,
    skin_debug: bool,
    skin_debug_bone_bits: u32,
    surface_wire: bool,
    wire_opacity_bits: u32,
    is_skinning_enabled: bool,
    debug_lines_len: usize,
    submesh_count: usize,
    terrain_epoch: u64,
    terrain_bits: u64,
    lightmap_bits: [u32; 8],
    /// Changes whenever `set_particles` uploads a new animation frame.
    particle_epoch: u64,
    matrix_hash: u64,
    /// Texture identity and pipeline flags of the submeshes.
    material_hash: u64,
    /// Hybrid rasterizer split threshold.
    hybrid_threshold_bits: u32,
    bounds_min_bits: [u32; 3],
    bounds_max_bits: [u32; 3],
}

#[derive(Clone)]
struct PreparedDrawCall {
    submesh_idx: usize,
    /// false selects the flat pipeline without a texture bind group.
    textured: bool,
    terrain: bool,
    /// Draw after the opaque pass in the transparent OIT pipeline, no depth write.
    blend: bool,
    /// Use the animated water shader for this call.
    water: bool,
    /// False when the part is culled; the call is skipped but kept.
    visible: bool,
    /// Slot of this draw in the instance buffer.
    instance: u32,
    /// Pipeline kind: 0 terrain, 1 textured mesh, 2 flat.
    group_kind: u8,
    /// Legacy material grouping key; currently always 0 (materials are per-instance `material_slot`s).
    material: u64,
    /// Bindless material slot carried by this draw's instance data.
    material_slot: u32,
    /// World AABB of the instance, for the Hi-Z occlusion test.
    bounds_min: [f32; 3],
    bounds_max: [f32; 3],
    /// False for bounds that may not cover the drawn geometry (skinned).
    cullable: bool,
    /// Discard transparent texels (foliage): the resolve needs the flag.
    cutout: bool,
    /// First index in the shared batch index buffer. Indices already contain
    /// the batch vertex offset, so no `baseVertex` is passed at draw time.
    index_offset: u32,
    index_count: u32,
    wire_count: u32,
    bind_group: wgpu::BindGroup,
}

pub struct WgpuRenderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipelines: Pipelines,
    targets_manager: RenderTargetManager,
    cortao: cortao::Cortao,
    cortao_frame: Option<cortao::FrameParams>,
    ao_temporal: ao_temporal::AoTemporal,
    ao_temporal_frame: Option<ao_temporal::FrameParams>,
    ssr: ssr::Ssr,
    ssr_frame: Option<ssr::FrameParams>,
    hdri_texture: Option<wgpu::Texture>,
    hdri_view: Option<wgpu::TextureView>,
    /// Whether the bound environment texture is a 6-layer cubemap.
    env_is_cube: bool,
    #[allow(dead_code)] // point cube-shadow dispatch disabled
    point_shadow: Option<point_shadow::PointShadow>,
    last_shadow_uniform: Option<pipelines::SceneUniform>,
    last_frame_time: Instant,
    last_pixel_buffer: Option<RgbaBuffer>,

    grid_buffer: Option<(wgpu::Buffer, usize)>,
    gizmo_buffer: Option<(wgpu::Buffer, usize)>,
    /// Six billboard vertices per particle, rebuilt by `set_particles`.
    particle_buffer: Option<(wgpu::Buffer, usize)>,
    /// Number of particles, tracked separately from the six-vertex count.
    particle_count: usize,
    particle_epoch: u64,
    submesh_buffers: Vec<CachedSubmeshBuffers>,
    /// One shared vertex/index buffer pair for all submeshes of a frame.
    batch_vertex_buffer: Option<wgpu::Buffer>,
    batch_index_buffer: Option<wgpu::Buffer>,
    batch_vertex_capacity: usize,
    batch_index_capacity: usize,
    /// One 4x4 instance matrix per draw call.
    instance_buffer: Option<wgpu::Buffer>,
    instance_capacity: usize,
    /// Indirect draw arguments of the multi-draw prototype (5 u32 per draw).
    indirect_buffer: Option<wgpu::Buffer>,
    indirect_capacity: usize,
    /// Hi-Z pyramid built from the depth prepass, one view per level.
    hiz_texture: Option<wgpu::Texture>,
    hiz_views: Vec<wgpu::TextureView>,
    hiz_size: (u32, u32),
    /// World AABBs of the opaque draws, in indirect-arguments order.
    occlusion_boxes: Option<wgpu::Buffer>,
    occlusion_boxes_capacity: usize,
    /// View-projection matrix and Hi-Z dimensions of the occlusion test.
    occlusion_params: Option<wgpu::Buffer>,
    /// Dimensions uniform of the compute rasterizer.
    vb_raster_dims: Option<wgpu::Buffer>,
    /// Terrain-resolve probe buffer (32 u32); reset each frame, read back periodically.
    vb_terrain_debug: Option<wgpu::Buffer>,
    vb_terrain_debug_logged: bool,
    /// Last probe values, copied into the stats for the HUD.
    vb_probe: Option<[u32; 32]>,
    /// Frame counter of the throttled probe readback.
    vb_probe_tick: u32,
    /// Average triangle size (pixels) up to which the compute rasterizer is
    /// used; larger draws go through the hardware rasterizer.
    hybrid_threshold: f32,
    /// Expanded position stream (one vec3 per batch index) for the ID pass.
    id_position_buffer: Option<wgpu::Buffer>,
    id_position_capacity: usize,
    /// Per-pixel (instance, triangle) of the ID pass, zero when empty.
    id_texture: Option<wgpu::Texture>,
    id_view: Option<wgpu::TextureView>,
    id_size: (u32, u32),
    /// Per-instance draw table read by the resolve.
    id_draw_buffer: Option<wgpu::Buffer>,
    id_draw_capacity: usize,
    /// Sorted (first triangle, instance) for the compute rasterizer.
    id_starts_buffer: Option<wgpu::Buffer>,
    id_starts_capacity: usize,
    /// Weighted blended OIT: accumulation, revealage, and the disabled third
    /// colour attachment of the transparent pipelines.
    oit_accum: Option<wgpu::Texture>,
    oit_accum_view: Option<wgpu::TextureView>,
    oit_reveal: Option<wgpu::Texture>,
    oit_reveal_view: Option<wgpu::TextureView>,
    oit_dummy_view: Option<wgpu::TextureView>,
    oit_size: (u32, u32),
    /// Compacted indirect args: one region per pipeline kind.
    compacted_args: Option<wgpu::Buffer>,
    /// Atomic draw counters per region, zeroed every frame.
    compaction_counts: Option<wgpu::Buffer>,
    compaction_params: Option<wgpu::Buffer>,
    /// The device issues indirect draws with a GPU-side count.
    compaction: bool,
    /// The device supports multi-draw indirect with a per-draw first instance.
    multi_draw: bool,
    texture_cache: HashMap<TextureKey, CachedTextureResource>,
    /// Bindless material arrays shared by every textured mesh draw.
    bindless: BindlessTextures,
    /// GPU-baked terrain diffuse and its texture bind group.
    terrain_output: Option<wgpu::Texture>,
    terrain_bind_group: Option<wgpu::BindGroup>,
    /// On-disk lightmap uploaded from OMP field 0x25.
    terrain_lightmap_bind_group: Option<wgpu::BindGroup>,
    /// Native lightmap view used by the terrain bake's soil-mask binding.
    terrain_lightmap_view: Option<wgpu::TextureView>,
    /// Mipmapped atlas of the last terrain bake, kept so the terrain shader
    /// can sample it at screen resolution.
    terrain_atlas_view: Option<wgpu::TextureView>,
    terrain_tile_debug_buffer: Option<wgpu::Buffer>,
    /// Last bake input, kept so LM slider changes can re-bake without a reload.
    terrain_bake_cache: Option<TerrainBakeCache>,
    terrain_bake_uv: [f32; 4],
    terrain_bake_extra: [f32; 4],
    terrain_epoch: u64,
    last_render_key: Option<RenderStateKey>,
    last_direct_key: Option<RenderStateKey>,
    /// Identity of the last uploaded submesh batch and its draw calls, so a
    /// camera-only frame reuses the geometry instead of rebuilding it.
    submesh_upload_key: Option<u64>,
    draw_call_cache: Vec<PreparedDrawCall>,
    /// Cost of the last frame, read by the viewport statistics overlay.
    last_stats: RenderStats,
    view_proj: glam::Mat4,
    direct_depth: Option<wgpu::Texture>,
    direct_normal: Option<wgpu::Texture>,
    /// Mesh-only color (no grid/wire), sampled by the SSR resolve pass.
    direct_ssr_color: Option<wgpu::Texture>,
    /// Snapshot of `direct_ssr_color` for the debug view. Binding the live
    /// texture as a resource while it is a color target is a wgpu usage
    /// conflict, so the debug binding points at this copy instead.
    ssr_source_debug: Option<wgpu::Texture>,
}

mod renderer_impl;
