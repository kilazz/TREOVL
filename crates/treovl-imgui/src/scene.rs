//! 3D scene viewport â€” adapter around the original `treovl-render` WgpuRenderer.
//! Keeps the ImGui-facing API (load_mesh, orbit, gizmo projection, color_view)
//! while delegating real GPU rendering to the original renderer pipeline.
mod render_helpers;
use render_helpers::remap_bones;
mod skinning;

use crate::state::NlaTrack;
use anyhow::Result;

use treovl_core::engine::assets::animation::{
    AnimationClip, ObjectBone, compute_skinning_matrices,
};
use treovl_core::engine::assets::collision::{OrientedBoundingBox, parse_collision_boxes};
use treovl_core::engine::assets::mesh::ParsedMeshData;
use treovl_core::engine::math::GridVertex;
use treovl_core::engine::math::Vector3;
use treovl_core::engine::project::resolve_smart_textures_for_mesh;
use treovl_core::engine::project::types::{RenderSubmesh, ResolvedTexture};
use treovl_render::{RenderOptions, SubmeshDrawData, ViewportCamera, WgpuRenderer};

/// A placed level instance with its geometry already baked into world space.
#[allow(dead_code)] // name/material_id feed the future material table
pub struct LevelPart {
    pub name: String,
    pub mesh: RenderSubmesh,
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
}

impl LevelPart {
    pub fn new(
        name: String,
        mesh: RenderSubmesh,
        bounds: [[f32; 3]; 2],
        material_id: usize,
    ) -> Self {
        Self {
            name,
            mesh,
            bounds,
            material_id,
            clip: None,
            face_clip: None,
            instance: glam::Mat4::IDENTITY,
            world_matrices: Vec::new(),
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

/// World-space skin matrices for one animated level actor at `time`.
fn actor_world_matrices(part: &LevelPart, time: f32) -> Vec<glam::Mat4> {
    let Some(clip) = part.clip.as_ref() else {
        return Vec::new();
    };
    let local =
        compute_skinning_matrices(&part.mesh.bones, &part.mesh.bones, clip, time, false).matrices;
    let face = part.face_clip.as_ref().map(|face_clip| {
        compute_skinning_matrices(&part.mesh.bones, &part.mesh.bones, face_clip, time, false)
            .matrices
    });
    let animated_face: std::collections::HashSet<String> = part
        .face_clip
        .iter()
        .flat_map(|clip| clip.bone_tracks.iter())
        .map(|track| track.bone_name.to_ascii_lowercase())
        .collect();
    let inverse = part.instance.inverse();
    local
        .iter()
        .enumerate()
        .map(|(index, matrix)| {
            let face_matrix =
                face.as_ref()
                    .and_then(|matrices| matrices.get(index))
                    .filter(|_| {
                        part.mesh.bones.get(index).is_some_and(|bone| {
                            animated_face.contains(&bone.name.to_ascii_lowercase())
                        })
                    })
                    .copied();
            part.instance * face_matrix.unwrap_or(*matrix) * inverse
        })
        .collect()
}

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
    show_grid: bool,
    show_axes: bool,
    wireframe: bool,
    xray: bool,
    shading: u8,
    debug_view: u8,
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
    level_lights: Vec<[f32; 3]>,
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
                | wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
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
            show_grid: true,
            show_axes: true,
            wireframe: false,
            xray: false,
            shading: 0,
            debug_view: 0,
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
            show_collision: false,
            selected: false,
            dirty: true,
            obj_position: [0.0; 3],
            obj_rotation: 0.0,
            obj_scale: 1.0,
            bounds_min: [-1.0; 3],
            bounds_max: [1.0; 3],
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
        });
        self.texture_view = self.texture.create_view(&Default::default());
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
        self.camera.lighting_mode = match shading {
            1 => 1,
            2 => 2,
            _ => 0,
        };
        if changed {
            self.dirty = true;
            self.renderer.invalidate_temporal();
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
    pub fn orbit(&mut self, dx: f32, dy: f32) {
        self.camera.yaw += dx * 0.01;
        self.camera.pitch = (self.camera.pitch + dy * 0.01).clamp(-1.5, 1.5);
        self.dirty = true;
    }
    pub fn zoom(&mut self, delta: f32) {
        self.camera.zoom(1.0 + delta * 0.01);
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

    pub fn set_level_waypoints(&mut self, points: Vec<[f32; 3]>) {
        self.level_waypoints = points;
        self.dirty = true;
    }

    pub fn set_level_lights(&mut self, points: Vec<[f32; 3]>) {
        self.level_lights = points;
        self.dirty = true;
    }

    pub fn set_level_parts(&mut self, parts: Vec<LevelPart>) {
        self.level_parts = parts;
        self.dirty = true;
        self.renderer.invalidate_temporal();
    }

    pub fn clear_level_parts(&mut self) {
        self.level_parts.clear();
        self.level_waypoints.clear();
        self.level_lights.clear();
        self.dirty = true;
        self.renderer.invalidate_temporal();
    }

    pub fn level_part_count(&self) -> usize {
        self.level_parts.len()
    }

    /// Refresh the world-space skin matrices of animated level actors.
    ///
    /// Level vertices are already baked into world space, so a local pose
    /// matrix is conjugated by the instance transform: `T * M * T^-1`.
    /// Applying that to a baked vertex is equivalent to skinning the original
    /// mesh and then baking it, without changing the renderer's vertex layout.
    fn refresh_actor_animations(&mut self) {
        if let Some(duration) = self
            .level_parts
            .iter()
            .filter_map(|part| part.clip.as_ref().or(part.face_clip.as_ref()))
            .map(|clip| clip.duration_seconds)
            .reduce(f32::max)
        {
            self.duration = self.duration.max(duration.max(0.1));
        }
        for part in &mut self.level_parts {
            if part.clip.is_some() {
                part.world_matrices = actor_world_matrices(part, self.time);
            }
        }
    }

    /// Conservative frustum test using the instance AABB in NDC.
    fn level_part_visible(&self, bounds: &[[f32; 3]; 2]) -> bool {
        let mut min = [f32::INFINITY; 2];
        let mut max = [f32::NEG_INFINITY; 2];
        for x in [bounds[0][0], bounds[1][0]] {
            for y in [bounds[0][1], bounds[1][1]] {
                for z in [bounds[0][2], bounds[1][2]] {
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
        // Reject only when the whole AABB is outside one frustum plane.
        !(max[0] < -1.0 || min[0] > 1.0 || max[1] < -1.0 || min[1] > 1.0)
    }

    pub fn clear_parts(&mut self) {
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
        let min = glam::Vec3::from_array(self.bounds_min);
        let max = glam::Vec3::from_array(self.bounds_max);
        let center = if min.x.is_finite() {
            (min + max) * 0.5
        } else {
            glam::Vec3::ZERO
        };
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

    #[allow(dead_code)]
    pub fn clear_hdri(&mut self) {
        self.hdri_name = None;
        self.dirty = true;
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

    /// Recompute master duration/FPS from the strip extents.
    pub fn refresh_master(&mut self) {
        let mut duration = 0.1f32;
        let mut fps = 30.0f32;
        let mut got_fps = false;
        for track in &self.tracks {
            let Some(clip) = track.clip.as_ref() else {
                continue;
            };
            duration =
                duration.max(track.offset + clip.duration_seconds / track.time_scale.max(0.01));
            if !got_fps {
                fps = clip.frame_rate.max(1.0);
                got_fps = true;
            }
        }
        self.duration = duration;
        self.frame_rate = fps;
    }

    /// Load a FaceFX clip into the FaceFX NLA track. Discovered clips are
    /// already parsed `AnimationClip`s — the chunk importer caused the old
    /// "Container header truncated" errors.
    pub fn load_face_animation(&mut self, bytes: &[u8], json: bool) -> Result<String> {
        let clip = parse_face_clip(bytes, json)?;
        let name = clip.name.clone();
        if let Some(track) = self
            .tracks
            .iter_mut()
            .find(|t| t.name.eq_ignore_ascii_case("FaceFX"))
        {
            track.clip = Some(clip.clone());
            track.offset = 0.0;
            track.time_scale = 1.0;
            track.muted = false;
        } else {
            let mut track =
                NlaTrack::new(self.tracks.len() as u64, "FaceFX", [1.0, 0.70, 0.25, 1.0]);
            track.clip = Some(clip.clone());
            self.tracks.push(track);
        }
        self.time = 0.0;
        self.playing = true;
        self.refresh_master();
        self.dirty = true;
        Ok(name)
    }

    /// Read-only info for the inline FaceFX counter on the master strip.
    pub fn face_timeline(&self) -> Option<(f32, f32, f32)> {
        let track = self
            .tracks
            .iter()
            .find(|t| t.name.eq_ignore_ascii_case("FaceFX"))?;
        let clip = track.clip.as_ref()?;
        let scale = track.time_scale.max(0.01);
        let local = (self.time - track.offset).clamp(0.0, clip.duration_seconds / scale);
        Some((local * scale, clip.duration_seconds, clip.frame_rate))
    }

    pub fn load_animation(&mut self, bytes: &[u8], json: bool) -> Result<String> {
        use treovl_core::engine::assets::animation::{
            import_animation_from_json, parse_animation_clip,
        };
        let clip = if json {
            let raw = import_animation_from_json(std::str::from_utf8(bytes)?, &[])?;
            parse_animation_clip(&raw)?
        } else {
            parse_animation_clip(bytes)?
        };
        let name = clip.name.clone();
        if let Some(track) = self.tracks.first_mut() {
            track.clip = Some(clip.clone());
            track.offset = 0.0;
            track.time_scale = 1.0;
            track.muted = false;
        } else {
            let mut track = NlaTrack::new(0, "Body", [0.30, 0.65, 1.0, 1.0]);
            track.clip = Some(clip.clone());
            self.tracks.push(track);
        }
        self.time = 0.0;
        self.playing = true;
        self.refresh_master();
        self.dirty = true;
        Ok(name)
    }
    pub fn toggle_play(&mut self) {
        self.playing = !self.playing;
        self.dirty = true;
    }
    pub fn play(&mut self) {
        self.playing = true;
        self.dirty = true;
    }
    pub fn is_playing(&self) -> bool {
        self.playing
    }
    pub fn timeline(&self) -> (f32, f32, f32) {
        (self.time, self.duration, self.frame_rate)
    }
    /// One master playhead; every NLA strip samples its own local time.
    pub fn set_time(&mut self, t: f32) {
        self.time = t.clamp(0.0, self.duration);
        self.dirty = true;
    }

    pub fn render(&mut self, _device: &wgpu::Device, _queue: &wgpu::Queue, delta: f32) {
        if self.playing {
            self.time = (self.time + delta) % self.duration;
            self.dirty = true;
        }
        self.refresh_actor_animations();
        // The original renderer reads every frame back to CPU (RgbaBuffer).
        // Idle frames reuse the previous GPU texture instead of paying that cost.
        if !self.dirty {
            return;
        }
        self.dirty = false;
        let (w, h) = (self.width, self.height);
        self.ensure_texture();
        // Skin matrices are stored in one shared palette buffer. For composite
        // characters each part gets its own slot range, with its joints remapped
        // by name into that range (the renderer only has one BonesUniform).
        let anim_bones: &[ObjectBone] = if self.rig_bones.is_empty() {
            &self.mesh_palette
        } else {
            &self.rig_bones
        };
        let single_remap = self
            .mesh
            .as_ref()
            .and_then(|m| remap_bones(&self.mesh_palette, &m.bones, 0));

        let visible_level: Vec<&LevelPart> = self
            .level_parts
            .iter()
            .filter(|p| self.level_part_visible(&p.bounds))
            .collect();
        let has_parts = self.parts.iter().any(|p| p.enabled) || !visible_level.is_empty();
        let mut part_mats: Option<Vec<glam::Mat4>> = None;
        let mut part_remaps: Vec<Option<Vec<u16>>> = Vec::new();
        let mut part_meshes: Vec<&RenderSubmesh> = Vec::new();
        if has_parts && self.skinning && !anim_bones.is_empty() {
            let mut mats = Vec::new();
            // A part whose bones are not named by any active clip would stay
            // in bind pose while the body animates (typical for a separate
            // face mesh when no FaceFX track exists). Such parts follow the
            // matching body bone rigidly instead.
            let animated_names: std::collections::HashSet<String> = self
                .tracks
                .iter()
                .filter(|t| !t.muted)
                .flat_map(|t| t.clip.iter())
                .flat_map(|c| {
                    c.bone_tracks
                        .iter()
                        .map(|b| b.bone_name.to_ascii_lowercase())
                })
                .collect();
            let mut part_slots: Vec<(usize, usize)> = Vec::new();
            for part in self.parts.iter().filter(|p| p.enabled) {
                let offset = mats.len() as u16;
                let slot_start = mats.len();
                // Clips are authored for the active character rig, so their
                // rotations must be evaluated in that rig's bind space. The
                // earlier switch to each part's own 45/56-bone rig made attach
                // bones like Back_High_Attach swing the head away. The real
                // assembly explosion was the double vertex offset in the
                // batched draw, which is fixed separately.
                let part_anim = part.rig.as_deref().unwrap_or(anim_bones);
                let pose = skinning::sample_tracks(
                    &part.mesh.bones,
                    part_anim,
                    &self.tracks,
                    self.time,
                    self.root_motion,
                );
                let slot_end = mats.len();
                mats.extend(pose.matrices);
                part_slots.push((slot_start, slot_end));
                part_remaps.push(remap_bones(&part.mesh.bones, &part.mesh.bones, offset));
                part_meshes.push(&part.mesh);
            }
            // Parts with no clip of their own (a face mesh while only the
            // body clip is active) copy each bone matrix from the same-named
            // bone of the body part. A single rigid attach used to grab the
            // first matching bone, often Back_High_Attach instead of Head,
            // which parked the face away from the body.
            let body_mesh = self.parts.iter().find(|p| p.enabled).map(|p| &p.mesh);
            if let (Some(body), Some(&(body_start, _))) = (body_mesh, part_slots.first()) {
                for (index, part) in self.parts.iter().filter(|p| p.enabled).enumerate() {
                    let has_own_anim = part
                        .mesh
                        .bones
                        .iter()
                        .any(|b| animated_names.contains(&b.name.to_ascii_lowercase()));
                    if has_own_anim {
                        continue;
                    }
                    let (start, _) = part_slots[index];
                    for (bone_index, bone) in part.mesh.bones.iter().enumerate() {
                        let key = bone.name.to_ascii_lowercase();
                        if let Some(body_index) = body
                            .bones
                            .iter()
                            .position(|b| b.name.to_ascii_lowercase() == key)
                            && start + bone_index < mats.len()
                            && body_start + body_index < mats.len()
                        {
                            mats[start + bone_index] = mats[body_start + body_index];
                        }
                    }
                }
            }
            for part in &visible_level {
                let offset = mats.len() as u16;
                if part.world_matrices.len() == part.mesh.bones.len() {
                    mats.extend_from_slice(&part.world_matrices);
                } else {
                    mats.extend(vec![glam::Mat4::IDENTITY; part.mesh.bones.len()]);
                }
                part_remaps.push(remap_bones(&part.mesh.bones, &part.mesh.bones, offset));
                part_meshes.push(&part.mesh);
            }
            part_mats = Some(mats);
        } else if has_parts {
            for part in self.parts.iter().filter(|p| p.enabled) {
                part_remaps.push(remap_bones(&part.mesh.bones, &part.mesh.bones, 0));
                part_meshes.push(&part.mesh);
            }
            for part in &visible_level {
                part_remaps.push(remap_bones(&part.mesh.bones, &part.mesh.bones, 0));
                part_meshes.push(&part.mesh);
            }
        }
        // Build SubmeshDrawData from the character stack or the single mesh.
        let sub: Vec<SubmeshDrawData> = if !self.show_mesh {
            Vec::new()
        } else if has_parts {
            part_meshes
                .iter()
                .enumerate()
                .map(|(idx, m)| SubmeshDrawData {
                    positions: &m.rest_positions,
                    indices: &m.indices,
                    normals: &m.rest_normals,
                    tangents: &m.rest_tangents,
                    uvs: &m.uvs,
                    joints: &m.joints,
                    weights: &m.weights,
                    has_skin_data: m.has_skin_data,
                    joint_remap: part_remaps[idx].as_deref(),
                    texture: m.texture.as_ref().map(|t| treovl_render::TextureData {
                        width: t.0,
                        height: t.1,
                        rgba: &t.2,
                    }),
                    mask_texture: m.mask_texture.as_ref().map(|t| treovl_render::TextureData {
                        width: t.0,
                        height: t.1,
                        rgba: &t.2,
                    }),
                    normal_texture: m
                        .normal_texture
                        .as_ref()
                        .map(|t| treovl_render::TextureData {
                            width: t.0,
                            height: t.1,
                            rgba: &t.2,
                        }),
                })
                .collect()
        } else if let Some(m) = &self.mesh {
            vec![SubmeshDrawData {
                positions: &m.positions,
                indices: &m.indices,
                normals: &m.normals,
                tangents: &m.tangents,
                uvs: &m.uvs,
                joints: &m.joints,
                weights: &m.weights,
                has_skin_data: m.is_skinned,
                joint_remap: single_remap.as_deref(),
                texture: self
                    .diffuse_tex
                    .as_ref()
                    .map(|t| treovl_render::TextureData {
                        width: t.width,
                        height: t.height,
                        rgba: &t.rgba,
                    }),
                mask_texture: self.mask_tex.as_ref().map(|t| treovl_render::TextureData {
                    width: t.width,
                    height: t.height,
                    rgba: &t.rgba,
                }),
                normal_texture: self
                    .normal_tex
                    .as_ref()
                    .map(|t| treovl_render::TextureData {
                        width: t.width,
                        height: t.height,
                        rgba: &t.rgba,
                    }),
            }]
        } else {
            Vec::new()
        };

        // Skin evaluation and skeleton overlay are handled by a pure module.
        let frame = skinning::evaluate(
            &self.mesh_palette,
            &self.rig_bones,
            &self.tracks,
            self.time,
            self.root_motion,
            self.show_bones && self.show_skeleton,
            self.skeleton_target,
        );
        let mut lines = frame.lines;
        lines.extend(self.collision_overlay_lines());
        lines.extend(self.level_overlay_lines());
        // With Skin OFF the mesh must stay in its authored bind pose. Passing
        // the clip matrices anyway (even with a "no remap" composite) explodes
        // the parts, because their joints address a different palette.
        let skin_matrices = if self.skinning {
            part_mats.unwrap_or(frame.matrices)
        } else {
            Vec::new()
        };
        self.bone_labels_world = frame.bone_world;
        let opts = self.render_options(w, h);
        // Direct GPU path: the renderer draws straight into the offscreen
        // texture that ImGui displays. No staging buffer / CPU readback.
        let view = self.texture_view.clone();
        self.renderer
            .render_to_view(&sub, &lines, &skin_matrices, opts, &self.camera, &view);
    }

    pub fn color_view(&self) -> wgpu::TextureView {
        self.texture_view.clone()
    }
}

/// FaceFX discovery yields a ready `AnimationClip` serialized as JSON. It is
/// NOT a raw PRP chunk, so it must never go through `import_animation_from_json`.
fn parse_face_clip(bytes: &[u8], json: bool) -> anyhow::Result<AnimationClip> {
    if json {
        Ok(serde_json::from_slice::<AnimationClip>(bytes)?)
    } else {
        Ok(treovl_core::engine::assets::animation::parse_animation_clip(bytes)?)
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
            stride: 53,
            attribute_names: Vec::new(),
            palette_names: Vec::new(),
            aux_block_ids: Vec::new(),
            auxiliary_matrix_count: 0,
            deform_centers: Vec::new(),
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
