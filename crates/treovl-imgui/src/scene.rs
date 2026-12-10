//! 3D scene viewport - adapter around `treovl-render::WgpuRenderer`.
//! Keeps the ImGui-facing API (load_mesh, orbit, gizmo projection, color_view)
//! while delegating real GPU rendering to the renderer pipeline.
mod render_helpers;
use render_helpers::remap_bones;
mod animation;
mod level;
mod render;
mod skinning;

#[allow(unused_imports)]
pub(crate) use animation::parse_face_clip;
#[allow(unused_imports)]
pub(crate) use level::actor_world_matrices;

use crate::state::NlaTrack;
use anyhow::Result;

use std::path::Path;
use std::sync::Arc;
use treovl_core::engine::assets::animation::{
    AnimationClip, ObjectBone, compute_skinning_matrices,
};

use treovl_core::engine::assets::collision::{OrientedBoundingBox, parse_collision_boxes};
use treovl_core::engine::assets::geometry::{
    Animation as GeometryAnimation, DanglingReference, GeometryLoader, Mesh as GeometryMesh, Pack,
    Skeleton as GeometrySkeleton, bind as bind_geometry, pose_skeleton, skin_palette,
};
use treovl_core::engine::assets::mesh::ParsedMeshData;
use treovl_core::engine::math::GridVertex;
use treovl_core::engine::math::Vector3;
use treovl_core::engine::project::resolve_smart_textures_for_mesh;
use treovl_core::engine::project::types::{RenderSubmesh, ResolvedTexture};
use treovl_render::{RenderOptions, SubmeshDrawData, ViewportCamera, WgpuRenderer};

/// Emitter parameters recovered from a real VFX graph.
#[derive(Clone, Copy, Debug)]
pub struct VfxEmitterData {
    pub center: [f32; 3],
    pub color: [f32; 4],
    pub size: f32,
    pub speed: f32,
    pub lifetime: f32,
}

/// A point light of a level entity: position, colour, range.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LevelLight {
    pub position: [f32; 3],
    pub color: [f32; 3],
    pub radius: f32,
    pub intensity: f32,
}

/// Water colour, opacity and highlight of a level environment preset.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LevelWaterLook {
    pub color: [f32; 4],
    pub specular_color: [f32; 3],
    pub specular_power: f32,
}

/// The environment preset of a loaded level, applied to the viewport.
#[derive(Debug, Clone, Default)]
pub struct LevelEnvironment {
    /// Directional lights, ambient, fog, sky and clear colour.
    pub lighting: treovl_render::SceneLighting,
    pub water: Option<LevelWaterLook>,
    /// Range Start / Range End of the preset, the fallback of a zone.
    pub range: [f32; 2],
    /// Stored water surface of the map (field 36), for the underwater fog.
    pub water_level: Option<f32>,
    /// Avatar light of the preset: colour and radius, placed at the player.
    pub avatar_light: Option<([f32; 3], f32)>,
}

/// An environment influencer zone placed on a map.
#[derive(Debug, Clone, Default)]
pub struct LevelZone {
    pub position: [f32; 3],
    pub range_start: f32,
    pub range_end: f32,
    /// Environment preset the zone switches to, when it resolves.
    pub environment: Option<LevelEnvironment>,
}

fn srgb_to_linear(value: f32) -> f32 {
    let value = value.clamp(0.0, 1.0);
    if value <= 0.04045 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

/// The game multiplies preset colours into its textures at twice the stored
/// gamma value (TowerHeart `kEnvironmentLightScale`), then works in linear.
fn environment_light_colour(colour: [f32; 3]) -> [f32; 3] {
    colour.map(|channel| srgb_to_linear((channel * 2.0).min(1.0)))
}

fn direction_or(direction: [f32; 3], fallback: [f32; 3]) -> [f32; 3] {
    if direction.iter().map(|v| v * v).sum::<f32>() > 1e-6 {
        direction
    } else {
        fallback
    }
}

impl LevelEnvironment {
    /// Builds the viewport environment from a parsed preset.
    pub fn from_preset(
        preset: &treovl_core::engine::assets::world::map::EnvironmentPreset,
    ) -> Self {
        let defaults = treovl_render::SceneLighting::default();
        let mut lighting = treovl_render::SceneLighting {
            light0_dir: direction_or(preset.light0_dir, defaults.light0_dir),
            light0_color: environment_light_colour(preset.light0_colour),
            light1_dir: direction_or(preset.light1_dir, defaults.light1_dir),
            light1_color: environment_light_colour(preset.light1_colour),
            ambient: environment_light_colour(preset.ambient),
            // Fog is mixed before the sRGB encode, so it is decoded once.
            fog_color: preset.fog_colour.map(srgb_to_linear),
            fog_start: preset.fog_start,
            fog_end: preset.fog_end,
            // The clear colour goes to the frame raw (no encode happens).
            background: preset.fog_colour,
            ..defaults
        };
        // The sky grid is stored as gamma bytes; the sRGB target encodes the
        // fragment output again, so the cells are decoded once here.
        lighting.sky_enabled = preset
            .sky
            .iter()
            .any(|cell| cell.iter().any(|channel| *channel > 0.0));
        for (cell, colour) in preset.sky.iter().take(40).enumerate() {
            lighting.sky[cell] = [
                srgb_to_linear(colour[0]),
                srgb_to_linear(colour[1]),
                srgb_to_linear(colour[2]),
                1.0,
            ];
        }
        lighting.sun_color = environment_light_colour(preset.sun_colour);
        lighting.glare = preset.glare_additive.max(0.0);
        let water = preset.has_water.then(|| LevelWaterLook {
            color: {
                let [r, g, b] = environment_light_colour(preset.water_colour);
                [r, g, b, preset.water_alpha.clamp(0.0, 1.0)]
            },
            specular_color: environment_light_colour(preset.water_specular_colour),
            specular_power: preset.water_specular_power,
        });
        Self {
            lighting,
            water,
            range: [preset.range_start, preset.range_end],
            water_level: None,
            avatar_light: (preset.avatar_light_radius > 0.0
                && preset.avatar_light_colour.iter().any(|v| *v > 0.0))
            .then(|| {
                (
                    environment_light_colour(preset.avatar_light_colour),
                    preset.avatar_light_radius,
                )
            }),
        }
    }
}

/// A placed level instance with its geometry already baked into world space.
#[allow(dead_code)] // permit metadata consumed only by selected panels
pub struct LevelPart {
    pub name: String,
    /// Source category / mesh reference, shown in the Level Explorer.
    pub detail: String,
    /// Instance position in the original OMP space, for inspection.
    pub position: [f32; 3],
    /// Shared geometry: one GPU copy serves every placed instance.
    pub mesh: std::sync::Arc<RenderSubmesh>,
    pub bounds: [[f32; 3]; 2],
    pub material_id: usize,
    /// Authored body clip sampled at the master NLA time.
    pub clip: Option<AnimationClip>,
    /// FaceFX clip blended over the face bones, when one was discovered.
    pub face_clip: Option<AnimationClip>,
    /// Transform used to bake the mesh into world space.
    pub instance: glam::Mat4,
    /// World-space skin matrices regenerated every frame from the clips.
    pub world_matrices: Vec<glam::Mat4>,
    /// Object group (layer) of the entity this part came from, empty for
    /// terrain and other whole-map parts.
    pub group: String,
    /// Draw after the opaque pass with alpha blending (water).
    pub blend: bool,
    /// Draw with the animated water shader.
    pub water: bool,
    /// Entity this part was built from, for stage-driven state parts.
    pub entity_id: Option<u32>,
    /// Structure state this part shows; None is the template's default model.
    pub stage_state: Option<i32>,
    /// Matrix the editor applies to this part (move / rotate / scale).
    pub edit_transform: glam::Mat4,
    /// Bounds in the part's own space, before `edit_transform`.
    pub local_bounds: [[f32; 3]; 2],
    /// VFX emitters are animated by the renderer's particle pass.
    pub vfx: Option<VfxEmitterData>,
}

impl LevelPart {
    pub fn new(
        name: String,
        mesh: impl Into<std::sync::Arc<RenderSubmesh>>,
        bounds: [[f32; 3]; 2],
        material_id: usize,
    ) -> Self {
        Self {
            name,
            detail: String::new(),
            position: [0.0; 3],
            mesh: mesh.into(),
            bounds,
            material_id,
            clip: None,
            face_clip: None,
            instance: glam::Mat4::IDENTITY,
            world_matrices: Vec::new(),
            vfx: None,
            group: String::new(),
            blend: false,
            water: false,
            entity_id: None,
            stage_state: None,
            edit_transform: glam::Mat4::IDENTITY,
            local_bounds: bounds,
        }
    }

    /// Sets the edit transform applied to local vertices and refreshes bounds.
    pub fn set_instance_matrix(&mut self, matrix: glam::Mat4) {
        self.edit_transform = matrix;
        self.refresh_bounds();
    }

    /// Moves the part by a world delta without modifying baked mesh vertices.
    pub fn translate(&mut self, delta: [f32; 3]) {
        self.edit_transform =
            glam::Mat4::from_translation(glam::Vec3::from(delta)) * self.edit_transform;
        for axis in 0..3 {
            self.position[axis] += delta[axis];
        }
        self.refresh_bounds();
    }

    /// Turns the part around its own position: only the instance matrix
    /// changes.
    pub fn rotate(&mut self, axis: usize, angle: f32) {
        let axis = match axis {
            0 => glam::Vec3::X,
            1 => glam::Vec3::Y,
            _ => glam::Vec3::Z,
        };
        let origin = glam::Vec3::from(self.position);
        let turn = glam::Mat4::from_translation(origin)
            * glam::Mat4::from_axis_angle(axis, angle)
            * glam::Mat4::from_translation(-origin);
        self.edit_transform = turn * self.edit_transform;
        self.refresh_bounds();
    }

    /// Derives the world AABB from the local bounds and the edit matrix.
    ///
    /// `local_bounds` are the baked Z-up bounds of the part while
    /// `edit_transform` acts in the final Y-up world (the vertex shader
    /// converts with `(x, -z, y)`). The result is converted back to the baked
    /// space, which is what every consumer of `bounds` expects.
    fn refresh_bounds(&mut self) {
        let mut min = glam::Vec3::splat(f32::INFINITY);
        let mut max = glam::Vec3::splat(f32::NEG_INFINITY);
        for x in [self.local_bounds[0][0], self.local_bounds[1][0]] {
            for y in [self.local_bounds[0][1], self.local_bounds[1][1]] {
                for z in [self.local_bounds[0][2], self.local_bounds[1][2]] {
                    let corner = self
                        .edit_transform
                        .transform_point3(glam::Vec3::new(x, -z, y));
                    min = min.min(corner);
                    max = max.max(corner);
                }
            }
        }
        if min.is_finite() {
            // Inverse of the shader's (x, -z, y) for both AABB corners.
            let a = treovl_core::engine::math::world_to_dx9(min);
            let b = treovl_core::engine::math::world_to_dx9(max);
            let baked_min = a.min(b);
            let baked_max = a.max(b);
            self.bounds = [
                [baked_min.x, baked_min.y, baked_min.z],
                [baked_max.x, baked_max.y, baked_max.z],
            ];
        }
    }
}

/// One mesh part of a character assembly. `rig` is an optional per-part
/// animation-rig override; `None` uses the character's active rig.
pub struct CharacterPart {
    pub name: String,
    pub mesh_path: String,
    pub mesh: RenderSubmesh,
    pub rig: Option<Vec<ObjectBone>>,
    pub rig_name: String,
    pub enabled: bool,
}

/// A model animated by the ported geometry loader: the skeleton, one clip and
/// the raw meshes whose `skin_ids`/inverse-bind blocks build the GPU palette.
struct GeometryRig {
    skeleton: GeometrySkeleton,
    animation: GeometryAnimation,
    bind: Vec<i32>,
    meshes: Vec<Arc<GeometryMesh>>,
}

/// World-space skin matrices for one animated level actor at `time`.
/// Frame state kept on the ImGui side (the original renderer owns camera/opts).
pub struct SceneRenderer {
    renderer: WgpuRenderer,
    camera: ViewportCamera,
    mesh: Option<ParsedMeshData>,
    /// Explicit character stack (empty means the single loaded mesh).
    parts: Vec<CharacterPart>,
    /// Level instances for large-scene mode.
    level_parts: Vec<LevelPart>,
    /// NLA track stack. Index 0 is Body, index 1 is FaceFX by default.
    tracks: Vec<NlaTrack>,
    /// Set when the current character was opened from a `.prp` through the
    /// geometry loader; its palette replaces the NLA evaluation.
    geometry_rig: Option<GeometryRig>,
    rig_bones: Vec<ObjectBone>,
    rig_name: String,
    hdri_name: Option<String>,
    diffuse_tex: Option<ResolvedTexture>,
    normal_tex: Option<ResolvedTexture>,
    mask_tex: Option<ResolvedTexture>,
    /// Bones in the mesh's own palette order (the space of vertex joint indices).
    mesh_palette: Vec<ObjectBone>,
    bone_labels_world: Vec<(String, [f32; 3])>,
    root_motion: bool,
    // GPU texture that receives the CPU framebuffer for ImGui display.
    device: wgpu::Device,
    texture: wgpu::Texture,
    texture_view: wgpu::TextureView,
    width: u32,
    height: u32,
    // Viewport options
    /// Marker categories hidden by the viewport checkboxes.
    hidden_marker_categories: std::collections::BTreeSet<String>,
    /// Object groups (layers) hidden by the viewport.
    hidden_groups: std::collections::BTreeSet<String>,
    lightmap_uv: [f32; 4],
    lightmap_extra: [f32; 4],
    mask_debug: [f32; 6],
    tile_debug: [f32; 6],
    show_grid: bool,
    show_axes: bool,
    wireframe: bool,
    xray: bool,
    shading: u8,
    debug_view: u8,
    /// Level part highlighted in the 3D view from the Level Explorer list.
    selected_level_part: Option<usize>,
    skinning: bool,
    surface_wire: bool,
    skin_debug: bool,
    smooth_weights: bool,
    shadows: bool,
    ao: bool,
    skin_debug_bone: Option<u32>,
    show_mesh: bool,
    show_bones: bool,
    show_skeleton: bool,
    brightness: f32,
    ssr_strength: f32,
    light_set: u8,
    /// 0 = mesh palette, 1 = active rig, 2 = both.
    skeleton_target: usize,
    /// Collision / proxy boxes parsed from a `.clb` chunk.
    collision_boxes: Vec<OrientedBoundingBox>,
    /// Level waypoints parsed from the loaded `.omp`.
    level_waypoints: Vec<[f32; 3]>,
    /// LightMarker positions from the loaded `.omp`.
    level_lights: Vec<LevelLight>,
    /// Environment preset of the loaded `.omp`, when one resolves.
    level_environment: Option<LevelEnvironment>,
    /// Environment influencer zones of the loaded `.omp`.
    level_zones: Vec<LevelZone>,
    /// True when the terrain has an authored 0x25 mask bound as its lightmap.
    has_terrain_mask: bool,
    /// Size of the loaded terrain grid, for the per-cell shader lookups.
    terrain_grid: Option<(u32, u32)>,
    /// Cutscene cameras as (position, forward) for the viewport markers.
    level_cameras: Vec<([f32; 3], [f32; 3])>,
    /// Seconds accumulated while the viewport redrew, for animated water.
    water_time: f32,
    /// Stage state per entity id, switched live from the Map panel.
    stage_pieces: std::collections::HashMap<u32, i32>,
    /// Frustum-cull level parts (off shows every part, for diagnosing).
    cull_level: bool,
    /// Opaque textured geometry through the visibility buffer path.
    visibility_buffer: bool,
    /// (entity, state) pairs a loaded state part exists for.
    stage_available: std::collections::HashSet<(u32, i32)>,
    show_collision: bool,
    selected: bool,
    /// True when GPU framebuffer must be regenerated (the renderer does a
    /// costly CPU readback, so idle frames reuse the existing texture).
    dirty: bool,
    // Object transform (gizmo drag)
    obj_position: [f32; 3],
    obj_rotation: f32,
    obj_scale: f32,
    bounds_min: [f32; 3],
    bounds_max: [f32; 3],
    /// Shared camera far plane, independent of mesh vs level.
    far_plane: f32,
    /// Free Camera movement speed.
    fly_speed: f32,
    has_custom_mesh: bool,
    // Animation state (kept for API compatibility)
    time: f32,
    playing: bool,
    duration: f32,
    frame_rate: f32,
}

impl SceneRenderer {
    pub fn new(
        device: &wgpu::Device,
        queue: wgpu::Queue,
        _format: wgpu::TextureFormat,
        width: u32,
        height: u32,
    ) -> Self {
        let renderer = WgpuRenderer::new_with_device(device.clone(), queue.clone())
            .expect("treovl-render WgpuRenderer");
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("scene-framebuffer"),
            size: wgpu::Extent3d {
                width: width.max(1),
                height: height.max(1),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_DST
                | wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let texture_view = texture.create_view(&Default::default());
        Self {
            renderer,
            camera: ViewportCamera::default(),
            mesh: None,
            parts: Vec::new(),
            level_parts: Vec::new(),
            tracks: vec![
                NlaTrack::new(0, "Body", [0.30, 0.65, 1.0, 1.0]),
                NlaTrack::new(1, "FaceFX", [1.0, 0.70, 0.25, 1.0]),
            ],
            geometry_rig: None,
            rig_bones: Vec::new(),
            rig_name: String::new(),
            hdri_name: None,
            diffuse_tex: None,
            normal_tex: None,
            mask_tex: None,
            mesh_palette: Vec::new(),
            bone_labels_world: Vec::new(),
            root_motion: false,
            device: device.clone(),
            texture,
            texture_view,
            width: width.max(1),
            height: height.max(1),
            hidden_marker_categories: std::collections::BTreeSet::new(),
            hidden_groups: std::collections::BTreeSet::new(),
            lightmap_uv: [0.5, 1.0, 0.25, 0.0],
            lightmap_extra: [0.0, 0.0, 0.55, 0.0],
            mask_debug: [0.5, 1.0, 0.25, 0.0, 0.0, 0.0],
            tile_debug: [1.0, 1.0, 1.0, 0.0, 0.0, 0.0],
            show_grid: true,
            show_axes: true,
            wireframe: false,
            xray: false,
            shading: 0,
            debug_view: 0,
            selected_level_part: None,
            skinning: true,
            surface_wire: false,
            skin_debug: false,
            smooth_weights: true,
            shadows: true,
            ao: true,
            skin_debug_bone: None,
            show_mesh: true,
            show_bones: true,
            show_skeleton: true,
            brightness: 0.7,
            ssr_strength: 0.7,
            light_set: 0,
            skeleton_target: 2,
            collision_boxes: Vec::new(),
            level_waypoints: Vec::new(),
            level_lights: Vec::new(),
            level_environment: None,
            level_zones: Vec::new(),
            has_terrain_mask: false,
            terrain_grid: None,
            level_cameras: Vec::new(),
            water_time: 0.0,
            stage_pieces: std::collections::HashMap::new(),
            cull_level: true,
            visibility_buffer: false,
            stage_available: std::collections::HashSet::new(),
            show_collision: false,
            selected: false,
            dirty: true,
            obj_position: [0.0; 3],
            obj_rotation: 0.0,
            obj_scale: 1.0,
            bounds_min: [-1.0; 3],
            bounds_max: [1.0; 3],
            far_plane: 20_000.0,
            fly_speed: 2.5,
            has_custom_mesh: false,
            time: 0.0,
            playing: false,
            duration: 1.0,
            frame_rate: 15.0,
        }
    }

    pub fn resize(&mut self, _device: &wgpu::Device, _format: wgpu::TextureFormat, w: u32, h: u32) {
        if self.width == w.max(1) && self.height == h.max(1) {
            return;
        }
        self.width = w.max(1);
        self.height = h.max(1);
        self.texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("scene-framebuffer-resized"),
            size: wgpu::Extent3d {
                width: self.width,
                height: self.height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_DST
                | wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        self.texture_view = self.texture.create_view(&Default::default());
        self.dirty = true;
    }

    pub fn set_hidden_marker_categories(
        &mut self,
        categories: &std::collections::BTreeSet<String>,
    ) {
        if &self.hidden_marker_categories != categories {
            self.hidden_marker_categories = categories.clone();
            self.dirty = true;
        }
    }

    /// Hides every level part of the given object groups (layers).
    pub fn set_hidden_groups(&mut self, groups: &std::collections::BTreeSet<String>) {
        if &self.hidden_groups != groups {
            self.hidden_groups = groups.clone();
            self.dirty = true;
        }
    }

    pub fn set_lightmap_params(&mut self, uv: [f32; 4], extra: [f32; 4]) {
        if self.lightmap_uv == uv && self.lightmap_extra == extra {
            return;
        }
        self.lightmap_uv = uv;
        self.lightmap_extra = extra;
        self.renderer.set_terrain_bake_params(uv, extra);
    }

    pub fn set_debug_params(&mut self, mask: [f32; 6], tile: [f32; 6]) {
        if self.mask_debug == mask && self.tile_debug == tile {
            return;
        }
        self.mask_debug = mask;
        self.tile_debug = tile;
        self.dirty = true;
    }

    pub fn set_view_flags(
        &mut self,
        show_grid: bool,
        show_axes: bool,
        wireframe: bool,
        xray: bool,
        shading: u8,
    ) {
        let changed = self.show_grid != show_grid
            || self.show_axes != show_axes
            || self.wireframe != wireframe
            || self.xray != xray
            || self.shading != shading;
        self.show_grid = show_grid;
        self.show_axes = show_axes;
        self.wireframe = wireframe;
        self.xray = xray;
        self.shading = shading;
        // Shading presets map onto the original renderer's lighting modes:
        // Studio -> Lit, MatCap -> Bright Fill, Flat -> Unlit, Scene -> Lit.
        self.camera.lighting_mode = shading.min(3) as u32;
        if changed {
            self.dirty = true;
            self.renderer.invalidate_temporal();
        }
    }

    /// Highlight one level part in the 3D view (Level Explorer selection).
    pub fn set_selected_level_part(&mut self, index: Option<usize>) {
        if self.selected_level_part != index {
            self.selected_level_part = index;
            self.dirty = true;
        }
    }

    /// Select an intermediate buffer to display instead of the shaded result.
    pub fn set_debug_view(&mut self, view: u8) {
        if self.debug_view != view {
            self.debug_view = view;
            self.dirty = true;
            self.renderer.invalidate_temporal();
        }
    }

    /// Apply Object Editor display options to the GPU uniform block.
    pub fn set_ssr_strength(&mut self, strength: f32) {
        let strength = strength.clamp(0.0, 1.0);
        if self.ssr_strength != strength {
            self.renderer.invalidate_temporal();
        }
        self.ssr_strength = strength;
        self.dirty = true;
    }

    pub fn set_display_options(&mut self, brightness: f32, light_set: u8) {
        let brightness = brightness.clamp(0.05, 2.0);
        let light_set = light_set.min(3);
        if self.brightness != brightness || self.light_set != light_set {
            self.dirty = true;
        }
        self.brightness = brightness;
        self.light_set = light_set;
    }

    /// Wire the Object Editor toggles that the original renderer supports.
    #[allow(clippy::too_many_arguments)]
    pub fn set_object_toggles(
        &mut self,
        skinning: bool,
        surface_wire: bool,
        skin_debug: bool,
        skin_debug_bone: Option<u32>,
        show_bones: bool,
        root_motion: bool,
        smooth_weights: bool,
        show_skeleton: bool,
        show_mesh: bool,
        shadows: bool,
        ao: bool,
    ) {
        if self.skinning != skinning
            || self.surface_wire != surface_wire
            || self.skin_debug != skin_debug
            || self.skin_debug_bone != skin_debug_bone
            || self.show_bones != show_bones
            || self.root_motion != root_motion
            || self.smooth_weights != smooth_weights
            || self.show_skeleton != show_skeleton
            || self.show_mesh != show_mesh
            || self.shadows != shadows
            || self.ao != ao
        {
            self.dirty = true;
            self.renderer.invalidate_temporal();
        }
        self.skinning = skinning;
        self.surface_wire = surface_wire;
        self.skin_debug = skin_debug;
        self.skin_debug_bone = skin_debug_bone;
        self.show_bones = show_bones;
        self.root_motion = root_motion;
        self.smooth_weights = smooth_weights;
        self.show_skeleton = show_skeleton;
        self.show_mesh = show_mesh;
        self.shadows = shadows;
        self.ao = ao;
    }

    pub fn set_fov(&mut self, fov: f32) {
        let fov = fov.clamp(10.0, 150.0);
        if self.camera.fov_degrees != fov {
            self.dirty = true;
        }
        self.camera.fov_degrees = fov;
    }

    pub fn set_named_view(&mut self, view: u8) {
        match view {
            0 => {
                self.camera.yaw = 0.785;
                self.camera.pitch = 0.35;
                self.camera.distance = 3.5;
            }
            1 => {
                self.camera.yaw = 0.0;
                self.camera.pitch = 0.0;
                self.camera.distance = 3.5;
            }
            2 => {
                self.camera.yaw = 0.0;
                self.camera.pitch = 1.5;
                self.camera.distance = 3.5;
            }
            3 => {
                self.camera.yaw = std::f32::consts::FRAC_PI_2;
                self.camera.pitch = 0.0;
                self.camera.distance = 3.5;
            }
            _ => {}
        }
        self.dirty = true;
    }
    pub fn camera_target(&self) -> [f32; 3] {
        [
            self.camera.target.x,
            self.camera.target.y,
            self.camera.target.z,
        ]
    }

    pub fn camera_distance(&self) -> f32 {
        self.camera.distance
    }

    pub fn set_fly_speed(&mut self, value: f32) {
        let value = value.clamp(0.05, 50.0);
        if (self.fly_speed - value).abs() > 0.001 {
            self.fly_speed = value;
            crate::logs::append("treovl_app.log", &format!("CAMERA_SPEED {value}"));
        }
    }

    pub fn set_far_plane(&mut self, value: f32) {
        let value = value.clamp(100.0, 500_000.0);
        if (self.far_plane - value).abs() > 0.1 {
            self.far_plane = value;
            self.dirty = true;
            crate::logs::append("treovl_app.log", &format!("CAMERA_FAR {value}"));
        }
    }

    pub fn orbit(&mut self, dx: f32, dy: f32) {
        self.camera.yaw += dx * 0.01;
        self.camera.pitch = (self.camera.pitch + dy * 0.01).clamp(-1.5, 1.5);
        self.dirty = true;
    }
    pub fn zoom(&mut self, delta: f32) {
        self.camera.zoom(1.0 + delta * 0.01);
        self.dirty = true;
    }

    /// Free-camera fly: move along the full camera basis including pitch.
    pub fn fly(&mut self, right: f32, forward: f32, up: f32) {
        let yaw = self.camera.yaw;
        let pitch = self.camera.pitch;
        let eye = glam::Vec3::new(
            yaw.sin() * pitch.cos(),
            pitch.sin(),
            yaw.cos() * pitch.cos(),
        );
        let fwd = -eye.normalize_or_zero();
        let right_vec = fwd.cross(glam::Vec3::Y).normalize_or_zero();
        let up_vec = right_vec.cross(fwd).normalize_or_zero();
        // Free camera speed is constant; the orbit arm is a unit vector in
        // this mode, so movement does not scale with level bounds.
        let step = self.fly_speed;
        let delta = (right_vec * right + fwd * forward + up_vec * up) * step;
        self.camera.target.x += delta.x;
        self.camera.target.y += delta.y;
        self.camera.target.z += delta.z;
        self.dirty = true;
    }

    /// Pan the camera target in its own right/forward/up basis (WASD/QE).
    pub fn pan(&mut self, right: f32, forward: f32, up: f32) {
        let yaw = self.camera.yaw;
        let step = self.camera.distance.max(1.0) * 0.05;
        let r = glam::Vec3::new(yaw.cos(), 0.0, -yaw.sin());
        let f = glam::Vec3::new(yaw.sin(), 0.0, yaw.cos());
        let delta = (r * right + f * forward + glam::Vec3::Y * up) * step;
        self.camera.target.x += delta.x;
        self.camera.target.y += delta.y;
        self.camera.target.z += delta.z;
        self.dirty = true;
    }

    pub fn set_selected(&mut self, s: bool) {
        if self.selected != s {
            self.dirty = true;
        }
        self.selected = s;
    }
    /// Replace the whole character stack.
    pub fn set_parts(&mut self, parts: Vec<CharacterPart>) {
        self.geometry_rig = None;
        self.mesh_palette = parts
            .iter()
            .find(|p| p.enabled)
            .map(|p| p.mesh.bones.clone())
            .unwrap_or_default();
        self.parts = parts;
        self.dirty = true;
        // The camera target follows mesh bounds; stale reprojection history
        // would overlay the previous mesh on top of the new one.
        self.renderer.invalidate_temporal();
    }

    pub fn clear_parts(&mut self) {
        self.geometry_rig = None;
        self.parts.clear();
        self.dirty = true;
        self.renderer.invalidate_temporal();
    }

    pub fn character_parts(&self) -> &[CharacterPart] {
        &self.parts
    }

    pub fn add_part(&mut self, part: CharacterPart) {
        if self.parts.is_empty() {
            self.mesh_palette = part.mesh.bones.clone();
        }
        self.parts.push(part);
        self.dirty = true;
    }

    pub fn remove_part(&mut self, index: usize) {
        if index < self.parts.len() {
            self.parts.remove(index);
            self.mesh_palette = self
                .parts
                .first()
                .map(|p| p.mesh.bones.clone())
                .unwrap_or_default();
            self.dirty = true;
        }
    }

    pub fn move_part(&mut self, index: usize, up: bool) {
        let other = if up {
            index.checked_sub(1)
        } else if index + 1 < self.parts.len() {
            Some(index + 1)
        } else {
            None
        };
        if let Some(other) = other
            && index < self.parts.len()
        {
            self.parts.swap(index, other);
            self.dirty = true;
        }
    }

    pub fn set_part_enabled(&mut self, index: usize, enabled: bool) {
        if let Some(part) = self.parts.get_mut(index) {
            part.enabled = enabled;
            self.dirty = true;
        }
    }

    pub fn set_part_rig(&mut self, index: usize, rig: Option<Vec<ObjectBone>>, rig_name: String) {
        if let Some(part) = self.parts.get_mut(index) {
            part.rig = rig;
            part.rig_name = rig_name;
            self.dirty = true;
        }
    }

    pub fn set_skeleton_target(&mut self, target: usize) {
        self.dirty = true;
        self.skeleton_target = target;
    }

    /// Set the skeleton used for skinning/skeleton overlay (only on change).
    pub fn set_active_rig(&mut self, bones: &[ObjectBone], name: &str) {
        if self.rig_name == name {
            return;
        }
        self.rig_name = name.to_string();
        self.rig_bones = bones.to_vec();
        self.dirty = true;
    }

    pub fn reset_object(&mut self) {
        self.obj_position = [0.0; 3];
        self.obj_rotation = 0.0;
        self.obj_scale = 1.0;
    }
    pub fn world_to_ndc(&self, p: [f32; 3]) -> [f32; 2] {
        // Reconstruct the EXACT same view-proj as `treovl-render::frame.rs`.
        let (yaw, pitch, dist) = (self.camera.yaw, self.camera.pitch, self.camera.distance);
        // The camera orbits its target, which is the space the renderer uses.
        let center = glam::Vec3::new(
            self.camera.target.x,
            self.camera.target.y,
            self.camera.target.z,
        );
        let eye = center
            + glam::Vec3::new(
                yaw.sin() * pitch.cos() * dist,
                pitch.sin() * dist,
                yaw.cos() * pitch.cos() * dist,
            );
        let aspect = self.width as f32 / self.height.max(1) as f32;
        let proj = treovl_render::perspective_rh_zo(
            self.camera.fov_degrees.to_radians().clamp(0.4, 2.0),
            aspect,
            0.1,
            2000.0,
        );
        let view = treovl_render::look_at_rh(eye, center, glam::Vec3::Y);
        let clip = (proj * view) * glam::Vec4::new(p[0], p[1], p[2], 1.0);
        if clip.w.abs() < 1e-6 {
            return [f32::MAX, f32::MAX];
        }
        [clip.x / clip.w, clip.y / clip.w]
    }
    /// Exact ray/triangle pick against the loaded mesh in screen NDC space.
    /// Vertices use the same Z-up -> Y-up mapping as `shader.wgsl`.
    pub fn pick_mesh(&self, ndc: [f32; 2]) -> bool {
        let Some(mesh) = self.mesh.as_ref() else {
            return false;
        };
        let target = [
            self.camera.target.x,
            self.camera.target.y,
            self.camera.target.z,
        ];
        let yaw = self.camera.yaw;
        let pitch = self.camera.pitch;
        let dist = self.camera.distance;
        let eye = [
            target[0] + yaw.sin() * pitch.cos() * dist,
            target[1] + pitch.sin() * dist,
            target[2] + yaw.cos() * pitch.cos() * dist,
        ];
        let sub =
            |a: [f32; 3], b: [f32; 3]| -> [f32; 3] { [a[0] - b[0], a[1] - b[1], a[2] - b[2]] };
        let dot = |a: [f32; 3], b: [f32; 3]| -> f32 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] };
        let cross = |a: [f32; 3], b: [f32; 3]| -> [f32; 3] {
            [
                a[1] * b[2] - a[2] * b[1],
                a[2] * b[0] - a[0] * b[2],
                a[0] * b[1] - a[1] * b[0],
            ]
        };
        let norm = |a: [f32; 3]| -> [f32; 3] {
            let l = dot(a, a).sqrt().max(1e-8);
            [a[0] / l, a[1] / l, a[2] / l]
        };
        let forward = norm(sub(target, eye));
        let mut right = cross(forward, [0.0, 1.0, 0.0]);
        if dot(right, right) < 1e-8 {
            right = [1.0, 0.0, 0.0];
        }
        let right = norm(right);
        let up = cross(right, forward);
        let tf = (self.camera.fov_degrees.to_radians() / 2.0).tan();
        let aspect = self.width as f32 / self.height.max(1) as f32;
        let rx = right.map(|v| v * ndc[0] * tf * aspect);
        let uy = up.map(|v| v * ndc[1] * tf);
        let dir = norm([
            forward[0] + rx[0] + uy[0],
            forward[1] + rx[1] + uy[1],
            forward[2] + rx[2] + uy[2],
        ]);

        let world = |p: &treovl_core::engine::math::Vector3| -> [f32; 3] { [p.x, -p.z, p.y] };
        for tri in mesh.indices.as_chunks::<3>().0 {
            let (Some(&ia), Some(&ib), Some(&ic)) = (tri.first(), tri.get(1), tri.get(2)) else {
                continue;
            };
            let (Some(pa), Some(pb), Some(pc)) = (
                mesh.positions.get(ia as usize),
                mesh.positions.get(ib as usize),
                mesh.positions.get(ic as usize),
            ) else {
                continue;
            };
            let a = world(pa);
            let b = world(pb);
            let c = world(pc);
            let e1 = sub(b, a);
            let e2 = sub(c, a);
            let pvec = cross(dir, e2);
            let det = dot(e1, pvec);
            if det.abs() < 1e-8 {
                continue;
            }
            let inv = 1.0 / det;
            let tvec = sub(eye, a);
            let u = dot(tvec, pvec) * inv;
            if !(0.0..=1.0).contains(&u) {
                continue;
            }
            let qvec = cross(tvec, e1);
            let v = dot(dir, qvec) * inv;
            if v < 0.0 || u + v > 1.0 {
                continue;
            }
            if dot(e2, qvec) * inv > 0.0 {
                return true;
            }
        }
        false
    }

    /// Projected bone-name labels for the Names overlay.
    pub fn bone_labels(&self) -> Vec<(String, [f32; 2])> {
        self.bone_labels_world
            .iter()
            .filter_map(|(name, pos)| {
                let ndc = self.world_to_ndc(*pos);
                if ndc[0].is_finite()
                    && ndc[1].is_finite()
                    && ndc[0] >= -1.0
                    && ndc[0] <= 1.0
                    && ndc[1] >= -1.0
                    && ndc[1] <= 1.0
                {
                    Some((name.clone(), ndc))
                } else {
                    None
                }
            })
            .collect()
    }

    /// Joint indices for the VL (vertex/label) overlay.
    pub fn joint_labels(&self) -> Vec<(String, [f32; 2])> {
        self.bone_labels_world
            .iter()
            .enumerate()
            .filter_map(|(i, (_, pos))| {
                let ndc = self.world_to_ndc(*pos);
                if ndc[0].is_finite()
                    && ndc[1].is_finite()
                    && ndc[0] >= -1.0
                    && ndc[0] <= 1.0
                    && ndc[1] >= -1.0
                    && ndc[1] <= 1.0
                {
                    Some((format!("{i}"), ndc))
                } else {
                    None
                }
            })
            .collect()
    }

    /// Screen-space AABB of the loaded mesh, used for viewport picking.
    /// Returns NDC min/max; `None` when only the default cube is shown.
    pub fn screen_bounds(&self) -> Option<([f32; 2], [f32; 2])> {
        if !self.has_custom_mesh {
            return None;
        }
        let mut min = [f32::INFINITY; 2];
        let mut max = [f32::NEG_INFINITY; 2];
        for x in [self.bounds_min[0], self.bounds_max[0]] {
            for y in [self.bounds_min[1], self.bounds_max[1]] {
                for z in [self.bounds_min[2], self.bounds_max[2]] {
                    let ndc = self.world_to_ndc([x, y, z]);
                    if !ndc[0].is_finite() || !ndc[1].is_finite() {
                        continue;
                    }
                    for k in 0..2 {
                        min[k] = min[k].min(ndc[k]);
                        max[k] = max[k].max(ndc[k]);
                    }
                }
            }
        }
        (min[0] <= max[0] && min[1] <= max[1]).then_some((min, max))
    }

    pub fn load_default_cube(&mut self, _device: &wgpu::Device, _queue: &wgpu::Queue) {
        self.geometry_rig = None;
        self.mesh = None;
        self.has_custom_mesh = false;
        self.bounds_min = [-1.0; 3];
        self.bounds_max = [1.0; 3];
        self.reset_object();
        self.dirty = true;
    }

    pub fn load_mesh(
        &mut self,
        _device: &wgpu::Device,
        _queue: &wgpu::Queue,
        chunk: &[u8],
        chunk_path: Option<&std::path::Path>,
    ) -> Result<usize> {
        // Resolve Overlord smart textures for this exact mesh.
        self.diffuse_tex = None;
        self.normal_tex = None;
        if let Some(path) = chunk_path {
            let project = path
                .ancestors()
                .find(|d| d.join("edit").exists() && d.join("data").exists());
            let stem = path
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            let (diffuse, normal, mask) =
                resolve_smart_textures_for_mesh(project, &stem, Some(chunk));
            self.diffuse_tex = diffuse;
            self.normal_tex = normal;
            self.mask_tex = mask;
        }
        let mesh = treovl_core::engine::assets::mesh::extract_mesh_geometry(chunk)?;
        self.geometry_rig = None;
        if mesh.positions.is_empty() || mesh.indices.is_empty() {
            anyhow::bail!("empty mesh");
        }
        // Bounds for outline/grid (kept in local space; original renderer handles Z-up).
        let mut bmin = [f32::INFINITY; 3];
        let mut bmax = [f32::NEG_INFINITY; 3];
        for p in &mesh.positions {
            let a = [p.x, p.y, p.z];
            for k in 0..3 {
                bmin[k] = bmin[k].min(a[k]);
                bmax[k] = bmax[k].max(a[k]);
            }
        }
        self.bounds_min = bmin;
        self.bounds_max = bmax;
        self.renderer.invalidate_temporal();
        self.has_custom_mesh = true;
        self.selected = true;
        self.reset_object();
        // Center the camera on the model using the original camera target.
        self.camera.target = Vector3 {
            x: (bmin[0] + bmax[0]) * 0.5,
            y: (bmin[1] + bmax[1]) * 0.5,
            z: (bmin[2] + bmax[2]) * 0.5,
        };
        let verts = mesh.positions.len();
        // Loading a single mesh drops any previous character assembly and
        // binds the skeleton to that mesh's own palette. Otherwise the old
        // master rig keeps drawing limbs far away from the model.
        self.parts.clear();
        self.mesh_palette = mesh.bones.clone();
        self.rig_bones = mesh.bones.clone();
        self.rig_name = format!("Embedded Mesh Rig ({} bones)", mesh.bones.len());
        self.mesh = Some(mesh);
        self.dirty = true;
        Ok(verts)
    }

    /// Open a shipped `.prp` and load its first model through the ported
    /// geometry loader. The model's meshes become character parts and its
    /// skeleton/clip drive the GPU palette instead of the NLA tracks.
    pub fn load_geometry_pack(&mut self, pack_path: &Path) -> Result<(usize, String)> {
        use anyhow::Context;
        let resources = pack_path
            .parent()
            .context("pack path has no Resources folder")?;
        let mut packs = vec![Pack::open_prp(pack_path).context("open primary pack")?];
        if let Ok(entries) = std::fs::read_dir(resources) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path == pack_path
                    || !path
                        .extension()
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("prp"))
                {
                    continue;
                }
                if let Ok(pack) = Pack::open_prp(&path) {
                    packs.push(pack);
                }
            }
        }
        let loader = GeometryLoader::from_installation(packs, DanglingReference::MatchByName);
        let mut chosen = None;
        for loc in loader.models() {
            let Some(record) = loader.record(&loc) else {
                continue;
            };
            let chunk = record.chunk.clone();
            let Ok(model) = loader.load_model(&chunk) else {
                continue;
            };
            if model.skeleton.is_none()
                || !model.meshes.iter().any(|slot| {
                    slot.mesh
                        .as_ref()
                        .is_some_and(|mesh| !mesh.vertices.is_empty() && !mesh.indices.is_empty())
                })
            {
                continue;
            }
            chosen = Some((chunk, model));
            break;
        }
        let (model_chunk, model) = chosen.context("no skinned model in the pack")?;
        let skeleton = model.skeleton.clone().context("model has no skeleton")?;

        let mut animation = GeometryAnimation::default();
        let mut bind = Vec::new();
        for animation_chunk in &model.animations {
            let Ok(candidate) = loader.load_animation(animation_chunk) else {
                continue;
            };
            let candidate_bind = bind_geometry(&candidate, &skeleton);
            if candidate_bind.iter().any(|index| *index >= 0) {
                animation = candidate;
                bind = candidate_bind;
                break;
            }
        }

        let project = pack_path
            .ancestors()
            .find(|dir| dir.join("edit").is_dir() && dir.join("data").is_dir());
        let mut parts = Vec::new();
        let mut raw_meshes = Vec::new();
        let mut bmin = [f32::INFINITY; 3];
        let mut bmax = [f32::NEG_INFINITY; 3];
        let mut vertex_count = 0usize;
        for slot in &model.meshes {
            let Some(mesh) = slot.mesh.clone() else {
                continue;
            };
            if mesh.vertices.is_empty() || mesh.indices.is_empty() {
                continue;
            }
            let chunk_bytes = loader
                .locate(&mesh.chunk)
                .and_then(|loc| loader.record(&loc))
                .and_then(|record| record.bytes().ok());
            let (texture, normal_texture, mask_texture) =
                resolve_smart_textures_for_mesh(project, &mesh.chunk, chunk_bytes.as_deref());
            let mut positions = Vec::with_capacity(mesh.vertices.len());
            let mut normals = Vec::with_capacity(mesh.vertices.len());
            let mut tangents = Vec::with_capacity(mesh.vertices.len());
            let mut uvs = Vec::with_capacity(mesh.vertices.len());
            let mut joints = Vec::with_capacity(mesh.vertices.len());
            let mut weights = Vec::with_capacity(mesh.vertices.len());
            for vertex in &mesh.vertices {
                positions.push(vertex.position);
                normals.push(vertex.normal);
                tangents.push(vertex.tangent);
                uvs.push(vertex.uv);
                joints.push(vertex.bone_index.map(u16::from));
                weights.push(treovl_core::engine::math::Vector4 {
                    x: vertex.bone_weight[0],
                    y: vertex.bone_weight[1],
                    z: vertex.bone_weight[2],
                    w: vertex.bone_weight[3],
                });
                for (axis, value) in [vertex.position.x, vertex.position.y, vertex.position.z]
                    .into_iter()
                    .enumerate()
                {
                    bmin[axis] = bmin[axis].min(value);
                    bmax[axis] = bmax[axis].max(value);
                }
            }
            vertex_count += positions.len();
            let attribute_names = mesh
                .layout
                .attributes
                .iter()
                .map(|attribute| format!("usage {} type {}", attribute.usage, attribute.ty))
                .collect();
            let alpha_mode = texture
                .as_ref()
                .map(|texture| treovl_core::engine::project::alpha_mode_of(&texture.rgba))
                .unwrap_or_default();
            parts.push(CharacterPart {
                name: slot.name.clone(),
                mesh_path: mesh.chunk.clone(),
                mesh: RenderSubmesh {
                    name: slot.name.clone(),
                    rest_positions: positions,
                    rest_normals: normals,
                    rest_tangents: tangents,
                    joints,
                    weights,
                    bones: Vec::new(),
                    indices: mesh.indices.clone(),
                    uvs,
                    texture: texture.map(|t| Arc::new((t.width, t.height, t.rgba))),
                    normal_texture: normal_texture.map(|t| Arc::new((t.width, t.height, t.rgba))),
                    mask_texture: mask_texture.map(|t| Arc::new((t.width, t.height, t.rgba))),
                    has_skin_data: mesh.skinned || !mesh.skin_ids.is_empty(),
                    is_terrain: false,
                    stride: mesh.layout.stride as usize,
                    attribute_names,
                    palette_names: Vec::new(),
                    aux_block_ids: Vec::new(),
                    auxiliary_matrix_count: mesh.inverse_bind.len(),
                    deform_centers: Vec::new(),
                    colors: Vec::new(),
                    alpha_mode,
                },
                rig: None,
                rig_name: String::new(),
                enabled: true,
            });
            raw_meshes.push(mesh);
        }
        if parts.is_empty() {
            anyhow::bail!("model {model_chunk} has no renderable meshes");
        }
        self.mesh = None;
        self.parts = parts;
        self.mesh_palette.clear();
        self.rig_bones.clear();
        self.rig_name = format!(
            "Geometry Rig ({} bones, {})",
            skeleton.bones.len(),
            model.name
        );
        self.duration = (animation.duration_us as f32 / 1_000_000.0).max(1.0 / 30.0);
        self.frame_rate = animation.fps.unwrap_or(30.0);
        self.time = 0.0;
        self.playing = !animation.tracks.is_empty();
        self.bounds_min = bmin;
        self.bounds_max = bmax;
        self.camera.target = Vector3 {
            x: (bmin[0] + bmax[0]) * 0.5,
            y: (bmin[1] + bmax[1]) * 0.5,
            z: (bmin[2] + bmax[2]) * 0.5,
        };
        self.geometry_rig = Some(GeometryRig {
            skeleton,
            animation,
            bind,
            meshes: raw_meshes,
        });
        self.has_custom_mesh = true;
        self.selected = true;
        self.reset_object();
        self.renderer.invalidate_temporal();
        self.dirty = true;
        Ok((vertex_count, format!("{} ({model_chunk})", model.name)))
    }

    /// GPU palette and per-part joint remaps from the geometry skeleton pose.
    fn geometry_palette(&self) -> Option<(Vec<glam::Mat4>, Vec<Vec<u16>>)> {
        let rig = self.geometry_rig.as_ref()?;
        let time_us = (self.time.max(0.0) * 1_000_000.0) as u64;
        let worlds = pose_skeleton(&rig.skeleton, &rig.animation, &rig.bind, time_us);
        let mut matrices = Vec::new();
        let mut remaps = Vec::with_capacity(rig.meshes.len());
        for mesh in &rig.meshes {
            let row_palette = skin_palette(mesh, &rig.skeleton, &worlds);
            let offset = matrices.len();
            remaps.push(
                (0..row_palette.len())
                    .map(|slot| (offset + slot) as u16)
                    .collect(),
            );
            matrices.extend(treovl_render::geometry_skin_palette(&row_palette));
        }
        Some((matrices, remaps))
    }

    /// Skeleton overlay for the geometry rig, in renderer Y-up space.
    fn geometry_bone_lines(&self) -> Vec<GridVertex> {
        let Some(rig) = self.geometry_rig.as_ref() else {
            return Vec::new();
        };
        let time_us = (self.time.max(0.0) * 1_000_000.0) as u64;
        let worlds = pose_skeleton(&rig.skeleton, &rig.animation, &rig.bind, time_us);
        let mut lines = Vec::new();
        for (index, bone) in rig.skeleton.bones.iter().enumerate() {
            if bone.parent < 0 || bone.parent as usize >= worlds.len() {
                continue;
            }
            let mut from = [0.0; 3];
            let mut to = [0.0; 3];
            for (slot, matrix) in [&worlds[index], &worlds[bone.parent as usize]]
                .into_iter()
                .enumerate()
            {
                let point = [matrix[3][0], matrix[3][1], matrix[3][2]];
                let yup = [point[0], -point[2], point[1]];
                if slot == 0 {
                    from = yup;
                } else {
                    to = yup;
                }
            }
            lines.push(GridVertex {
                position: from,
                color: [0.25, 0.85, 1.0, 1.0],
            });
            lines.push(GridVertex {
                position: to,
                color: [0.25, 0.85, 1.0, 1.0],
            });
        }
        lines
    }

    pub fn load_texture(
        &mut self,
        _device: &wgpu::Device,
        _queue: &wgpu::Queue,
        _chunk: &[u8],
    ) -> Result<String> {
        Ok("texture handled by original renderer".to_string())
    }
    /// Load an equirectangular Radiance HDR environment map.
    pub fn load_cubemap(&mut self, bytes: &[u8]) -> Result<String> {
        let info = self.renderer.load_cubemap(bytes)?;
        self.hdri_name = Some(info.clone());
        self.dirty = true;
        Ok(info)
    }

    pub fn load_hdri(&mut self, bytes: &[u8]) -> Result<String> {
        let info = self.renderer.load_hdri(bytes)?;
        self.hdri_name = Some(info.clone());
        self.dirty = true;
        Ok(info)
    }

    #[allow(dead_code)]
    pub fn hdri_name(&self) -> Option<&str> {
        self.hdri_name.as_deref()
    }

    pub fn clear_hdri(&mut self) {
        self.renderer.clear_hdri(&self.device);
        self.hdri_name = None;
        self.dirty = true;
        self.renderer.invalidate_temporal();
    }
    /// Read-only view of the NLA stack.
    pub fn nla_tracks(&self) -> &[NlaTrack] {
        &self.tracks
    }

    /// Name of the rig currently driving animations (for viewport HUD).
    pub fn active_rig_name(&self) -> &str {
        &self.rig_name
    }

    pub fn load_collision(&mut self, bytes: &[u8]) -> usize {
        self.collision_boxes = parse_collision_boxes(bytes);
        self.show_collision = !self.collision_boxes.is_empty();
        self.dirty = true;
        self.collision_boxes.len()
    }

    pub fn clear_collision(&mut self) {
        self.collision_boxes.clear();
        self.show_collision = false;
        self.dirty = true;
    }

    pub fn collision_count(&self) -> usize {
        self.collision_boxes.len()
    }

    pub fn collision_visible(&self) -> bool {
        self.show_collision
    }

    pub fn set_collision_visible(&mut self, visible: bool) {
        self.show_collision = visible && !self.collision_boxes.is_empty();
        self.dirty = true;
    }

    /// Mutable view of the NLA stack. Callers should refresh the master
    /// duration afterwards via `refresh_master`.
    pub fn nla_tracks_mut(&mut self) -> &mut Vec<NlaTrack> {
        self.refresh_master();
        &mut self.tracks
    }

    /// Call after any NLA mutation from the UI.
    pub fn nla_touch(&mut self) {
        self.refresh_master();
        self.dirty = true;
    }
}

#[cfg(test)]
mod tests {
    use super::parse_face_clip;
    use treovl_core::engine::assets::animation::AnimationClip;

    #[test]
    fn level_actor_matrices_follow_clip_time_and_conjugation() {
        use treovl_core::engine::assets::animation::{
            AnimationClip, BoneTrack, KeyframeRotation, ObjectBone,
        };
        use treovl_core::engine::math::{BoneRotation, Vector3, Vector4};
        use treovl_core::engine::project::types::RenderSubmesh;

        let bone = ObjectBone {
            name: "Root".into(),
            matrix: glam::Mat4::IDENTITY.to_cols_array(),
            rotation: Vector4 {
                x: 0.0,
                y: 0.0,
                z: 0.0,
                w: 1.0,
            },
            translation: Vector3 {
                x: 0.0,
                y: 0.0,
                z: 0.0,
            },
            bone_id: 0,
            parent_index: -1,
            next_sibling_index: -1,
            first_child_index: -1,
            aux_id: 0,
        };
        let mesh = RenderSubmesh {
            name: "test".into(),
            rest_positions: Vec::new(),
            rest_normals: Vec::new(),
            rest_tangents: Vec::new(),
            joints: vec![[0; 4]],
            weights: vec![Vector4 {
                x: 1.0,
                y: 0.0,
                z: 0.0,
                w: 0.0,
            }],
            bones: vec![bone],
            indices: Vec::new(),
            uvs: Vec::new(),
            texture: None,
            normal_texture: None,
            mask_texture: None,
            has_skin_data: true,
            is_terrain: false,
            stride: 53,
            attribute_names: Vec::new(),
            palette_names: Vec::new(),
            aux_block_ids: Vec::new(),
            auxiliary_matrix_count: 0,
            deform_centers: Vec::new(),
            colors: Vec::new(),
            alpha_mode: Default::default(),
        };
        let mut part = super::LevelPart::new("test".into(), mesh, [[0.0; 3]; 2], 0);
        part.clip = Some(AnimationClip {
            name: "idle".into(),
            target_rig: String::new(),
            frame_rate: 30.0,
            duration_seconds: 2.0,
            bone_tracks: vec![BoneTrack {
                bone_name: "Root".into(),
                translations: Vec::new(),
                rotations: vec![
                    KeyframeRotation {
                        time_seconds: 0.0,
                        rotation_euler: BoneRotation::default(),
                        rotation_quat: Vector4 {
                            x: 0.0,
                            y: 0.0,
                            z: 0.0,
                            w: 1.0,
                        },
                    },
                    KeyframeRotation {
                        time_seconds: 1.0,
                        rotation_euler: BoneRotation::default(),
                        rotation_quat: {
                            let q = glam::Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
                            Vector4 {
                                x: q.x,
                                y: q.y,
                                z: q.z,
                                w: q.w,
                            }
                        },
                    },
                ],
                offset_to_rest: false,
            }],
            offsets_to_rest_pose: false,
        });
        part.instance = glam::Mat4::from_translation(glam::Vec3::new(10.0, 0.0, 0.0));

        let start = super::actor_world_matrices(&part, 0.0);
        let later = super::actor_world_matrices(&part, 1.0);
        assert_eq!(start.len(), 1);
        assert!(
            start[0].to_cols_array() != later[0].to_cols_array(),
            "clip time did not change the pose"
        );
        // Conjugation cancels the instance translation for an identity pose:
        // the baked vertex already carries it.
        let identity = glam::Mat4::IDENTITY.to_cols_array();
        assert!(
            start[0]
                .to_cols_array()
                .iter()
                .zip(&identity)
                .all(|(a, b)| (a - b).abs() < 1e-3),
            "bind pose should not move baked vertices"
        );
    }

    #[test]
    fn facefx_json_is_deserialized_directly() {
        let clip = AnimationClip {
            name: "d1_main@20".into(),
            target_rig: "Minion".into(),
            frame_rate: 30.0,
            duration_seconds: 1.5,
            bone_tracks: Vec::new(),
            offsets_to_rest_pose: true,
        };
        let json = serde_json::to_vec(&clip).unwrap();
        let parsed = parse_face_clip(&json, true).unwrap();
        assert_eq!(parsed.name, clip.name);
        assert!((parsed.duration_seconds - 1.5).abs() < 1e-6);
        assert!(parsed.offsets_to_rest_pose);
    }
}

#[cfg(test)]
mod bounds_tests {
    use super::LevelPart;
    use treovl_core::engine::project::types::RenderSubmesh;

    fn empty_mesh() -> RenderSubmesh {
        RenderSubmesh {
            name: "test".into(),
            rest_positions: Vec::new(),
            rest_normals: Vec::new(),
            rest_tangents: Vec::new(),
            joints: Vec::new(),
            weights: Vec::new(),
            bones: Vec::new(),
            indices: Vec::new(),
            uvs: Vec::new(),
            texture: None,
            normal_texture: None,
            mask_texture: None,
            colors: Vec::new(),
            alpha_mode: Default::default(),
            has_skin_data: false,
            is_terrain: false,
            stride: 32,
            attribute_names: Vec::new(),
            palette_names: Vec::new(),
            aux_block_ids: Vec::new(),
            auxiliary_matrix_count: 0,
            deform_centers: Vec::new(),
        }
    }

    #[test]
    fn edit_transform_derives_bounds_in_final_space() {
        // Baked Z-up box: x 0..1, y 0..2, z 0..4. The shader shows it as
        // (x, -z, y), so its Y extent on screen is -4..0.
        let mut part = LevelPart::new(
            "test".into(),
            empty_mesh(),
            [[0.0, 0.0, 0.0], [1.0, 2.0, 4.0]],
            0,
        );
        assert_eq!(part.bounds, [[0.0, 0.0, 0.0], [1.0, 2.0, 4.0]]);
        part.translate([0.0, 5.0, 0.0]);
        // The box is stored in baked Z-up space. On screen it now spans
        // x 0..1, y 1..5, z 0..2, and the inverse of (x, -z, y) is (x, z, -y):
        // baked Y keeps the screen Z (0..2) and baked Z is the negated screen
        // Y (-5..-1).
        let [min, max] = part.bounds;
        assert!((min[2] + 5.0).abs() < 1e-5, "{:?}", part.bounds);
        assert!((max[2] + 1.0).abs() < 1e-5, "{:?}", part.bounds);
        assert!((min[1] - 0.0).abs() < 1e-5, "{:?}", part.bounds);
        assert!((max[1] - 2.0).abs() < 1e-5, "{:?}", part.bounds);
        assert!((min[0] - 0.0).abs() < 1e-5, "{:?}", part.bounds);
        assert!((max[0] - 1.0).abs() < 1e-5, "{:?}", part.bounds);
        assert!((part.position[1] - 5.0).abs() < 1e-5);
        // Round trip: the stored bounds converted back to world space must
        // still cover the placed box, or frustum culling rejects it.
        let a = treovl_core::engine::math::dx9_to_world(glam::Vec3::from_array(min));
        let b = treovl_core::engine::math::dx9_to_world(glam::Vec3::from_array(max));
        let world_min = a.min(b);
        let world_max = a.max(b);
        assert!(world_min.x <= 0.0 && world_min.y <= 1.0 && world_min.z <= 0.0);
        assert!(world_max.x >= 1.0 && world_max.y >= 5.0 && world_max.z >= 2.0);
    }
}
