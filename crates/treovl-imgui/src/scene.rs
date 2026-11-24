//! 3D scene viewport â€” adapter around the original `treovl-render` WgpuRenderer.
//! Keeps the ImGui-facing API (load_mesh, orbit, gizmo projection, color_view)
//! while delegating real GPU rendering to the original renderer pipeline.
use anyhow::Result;

use treovl_core::engine::assets::animation::{
    AnimationClip, ObjectBone, kinematics::compute_skinning_matrices, map_rigs_by_name,
};
use treovl_core::engine::assets::mesh::ParsedMeshData;
use treovl_core::engine::math::Vector3;
use treovl_core::engine::project::types::RenderSubmesh;
use treovl_render::{RenderOptions, SubmeshDrawData, ViewportCamera, WgpuRenderer};

/// Frame state kept on the ImGui side (the original renderer owns camera/opts).
pub struct SceneRenderer {
    renderer: WgpuRenderer,
    camera: ViewportCamera,
    mesh: Option<ParsedMeshData>,
    /// Character assembled from multiple chunks ("Composite Full").
    composite: Option<Vec<RenderSubmesh>>,
    /// Currently loaded animation and the bones used to evaluate it.
    clip: Option<AnimationClip>,
    rig_bones: Vec<ObjectBone>,
    rig_name: String,
    /// Bones in the mesh's own palette order (the space of vertex joint indices).
    mesh_palette: Vec<ObjectBone>,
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
    skinning: bool,
    surface_wire: bool,
    skin_debug: bool,
    skin_debug_bone: Option<u32>,
    show_mesh: bool,
    show_bones: bool,
    show_skeleton: bool,
    brightness: f32,
    light_set: u8,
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
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let texture_view = texture.create_view(&Default::default());
        Self {
            renderer,
            camera: ViewportCamera::default(),
            mesh: None,
            composite: None,
            clip: None,
            rig_bones: Vec::new(),
            rig_name: String::new(),
            mesh_palette: Vec::new(),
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
            skinning: true,
            surface_wire: false,
            skin_debug: false,
            skin_debug_bone: None,
            show_mesh: true,
            show_bones: true,
            show_skeleton: true,
            brightness: 0.7,
            light_set: 0,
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
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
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
        }
    }

    /// Apply Object Editor display options to the GPU uniform block.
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
        show_skeleton: bool,
        show_mesh: bool,
    ) {
        if self.skinning != skinning
            || self.surface_wire != surface_wire
            || self.skin_debug != skin_debug
            || self.skin_debug_bone != skin_debug_bone
            || self.show_bones != show_bones
            || self.root_motion != root_motion
            || self.show_skeleton != show_skeleton
            || self.show_mesh != show_mesh
        {
            self.dirty = true;
        }
        self.skinning = skinning;
        self.surface_wire = surface_wire;
        self.skin_debug = skin_debug;
        self.skin_debug_bone = skin_debug_bone;
        self.show_bones = show_bones;
        self.root_motion = root_motion;
        self.show_skeleton = show_skeleton;
        self.show_mesh = show_mesh;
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
    /// Assemble several character chunks into a single preview.
    pub fn set_composite(&mut self, parts: Vec<RenderSubmesh>) {
        self.mesh_palette = parts.first().map(|p| p.bones.clone()).unwrap_or_default();
        self.composite = Some(parts);
        self.dirty = true;
    }

    pub fn clear_composite(&mut self) {
        self.composite = None;
        self.dirty = true;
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
        // Approximate projection using the same camera math as the original.
        let (yaw, pitch, dist) = (self.camera.yaw, self.camera.pitch, self.camera.distance);
        let eye = [
            yaw.sin() * pitch.cos() * dist,
            pitch.sin() * dist,
            yaw.cos() * pitch.cos() * dist,
        ];
        let el = (eye[0] * eye[0] + eye[1] * eye[1] + eye[2] * eye[2])
            .sqrt()
            .max(1e-6);
        let f = [-eye[0] / el, -eye[1] / el, -eye[2] / el];
        let len = (f[0] * f[0] + f[1] * f[1] + f[2] * f[2]).sqrt().max(1e-6);
        let f = [f[0] / len, f[1] / len, f[2] / len];
        let r = [f[2], 0.0, -f[0]];
        let rl = (r[0] * r[0] + r[2] * r[2]).sqrt().max(1e-6);
        let r = [r[0] / rl, 0.0, r[2] / rl];
        let u = [
            r[1] * f[2] - r[2] * f[1],
            r[2] * f[0] - r[0] * f[2],
            r[0] * f[1] - r[1] * f[0],
        ];
        let d = [p[0] - eye[0], p[1] - eye[1], p[2] - eye[2]];
        let cx = d[0] * r[0] + d[1] * r[1] + d[2] * r[2];
        let cy = d[0] * u[0] + d[1] * u[1] + d[2] * u[2];
        let cz = d[0] * f[0] + d[1] * f[1] + d[2] * f[2];
        let aspect = self.width as f32 / self.height.max(1) as f32;
        let tf = 1.0 / (self.camera.fov_degrees.to_radians() / 2.0).tan();
        [cx * tf / aspect / cz.max(0.001), cy * tf / cz.max(0.001)]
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
    ) -> Result<usize> {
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
        self.mesh_palette = mesh.bones.clone();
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
        self.clip = Some(clip.clone());
        self.frame_rate = clip.frame_rate.max(1.0);
        self.duration = clip.duration_seconds.max(0.1);
        self.time = 0.0;
        self.playing = true;
        self.dirty = true;
        Ok(name)
    }
    pub fn toggle_play(&mut self) {
        self.playing = !self.playing;
        self.dirty = true;
    }
    pub fn is_playing(&self) -> bool {
        self.playing
    }
    pub fn timeline(&self) -> (f32, f32, f32) {
        (self.time, self.duration, self.frame_rate)
    }
    pub fn set_time(&mut self, t: f32) {
        self.time = t.clamp(0.0, self.duration);
        self.dirty = true;
    }

    pub fn render(&mut self, _device: &wgpu::Device, queue: &wgpu::Queue, delta: f32) {
        if self.playing {
            self.time = (self.time + delta) % self.duration;
            // Animations now drive real skin matrices, so playing frames are dirty.
            self.dirty = true;
        }
        // The original renderer reads every frame back to CPU (RgbaBuffer).
        // Idle frames reuse the previous GPU texture instead of paying that cost.
        if !self.dirty {
            return;
        }
        self.dirty = false;
        let (w, h) = (self.width, self.height);
        // Ensure the ImGui-facing texture matches the render target size.
        if self.texture.width() != w || self.texture.height() != h {
            self.texture = self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("scene-framebuffer-render"),
                size: wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            self.texture_view = self.texture.create_view(&Default::default());
        }

        // Bone index space used by the mesh palette (for joint remapping).
        let bone_source = if self.mesh_palette.is_empty() {
            &self.rig_bones
        } else {
            &self.mesh_palette
        };
        let make_remap = |bones: &[ObjectBone]| -> Option<Vec<u16>> {
            if bone_source.is_empty() || bones.is_empty() {
                return None;
            }
            let mapping = map_rigs_by_name(bone_source, bones);
            Some(
                mapping
                    .target_to_source
                    .iter()
                    .map(|&src| {
                        if src == usize::MAX {
                            u16::MAX
                        } else {
                            src as u16
                        }
                    })
                    .collect(),
            )
        };

        // Remap buffers must outlive the `SubmeshDrawData` slice that borrows them.
        let composite_remaps: Vec<Option<Vec<u16>>> = self
            .composite
            .as_ref()
            .map(|parts| parts.iter().map(|m| make_remap(&m.bones)).collect())
            .unwrap_or_default();
        let single_remap: Option<Vec<u16>> = self.mesh.as_ref().and_then(|m| make_remap(&m.bones));

        // Build SubmeshDrawData from the composite parts or the single mesh.
        let sub: Vec<SubmeshDrawData> = if !self.show_mesh {
            Vec::new()
        } else if let Some(parts) = &self.composite {
            let remaps = &composite_remaps;
            parts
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
                    joint_remap: remaps[idx].as_deref(),
                    texture: m.texture.as_ref().map(|t| treovl_render::TextureData {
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
                texture: None,
                normal_texture: None,
            }]
        } else {
            Vec::new()
        };

        // Evaluate the loaded clip. Matrices are indexed in the MESH palette
        // space; a separately selected master rig is the one that gets animated.
        let skin_output = if self.skinning {
            if let Some(clip) = &self.clip {
                let mesh_bones = if self.mesh_palette.is_empty() {
                    &self.rig_bones
                } else {
                    &self.mesh_palette
                };
                let anim_bones = if self.rig_bones.is_empty() {
                    mesh_bones
                } else {
                    &self.rig_bones
                };
                if mesh_bones.is_empty() || anim_bones.is_empty() {
                    None
                } else {
                    Some(compute_skinning_matrices(
                        mesh_bones,
                        anim_bones,
                        clip,
                        self.time,
                        self.root_motion,
                    ))
                }
            } else {
                None
            }
        } else {
            None
        };

        // Grid and gizmo are built internally by the original renderer.
        // Additional lines draw the (optionally animated) bone hierarchy.
        let lines: Vec<treovl_core::engine::math::GridVertex> = if self.show_bones && self.show_skeleton {
            let empty: &[ObjectBone] = &[];
            let bones = if !self.rig_bones.is_empty() {
                &self.rig_bones
            } else if !self.mesh_palette.is_empty() {
                &self.mesh_palette
            } else {
                empty
            };
            // Skeleton chunks are ALREADY Y-up. Applying the mesh's Z-up->Y-up
            // conversion here lays the character face-down and detaches it.
            let to_array = |v: &glam::Vec3| -> [f32; 3] { [v.x, v.y, v.z] };
            let mut out = Vec::with_capacity(bones.len() * 8);
            for (i, b) in bones.iter().enumerate() {
                if i >= bones.len() {
                    break;
                }
                let child = if let Some(eval) = &skin_output
                    && eval.bone_positions.len() > i
                {
                    to_array(&eval.bone_positions[i])
                } else {
                    [b.matrix[12], b.matrix[13], b.matrix[14]]
                };
                let parent_idx = b.parent_index;
                if parent_idx >= 0 && (parent_idx as usize) < bones.len() {
                    let parent = if let Some(eval) = &skin_output
                        && eval.bone_positions.len() > parent_idx as usize
                    {
                        to_array(&eval.bone_positions[parent_idx as usize])
                    } else {
                        let pb = &bones[parent_idx as usize];
                        [pb.matrix[12], pb.matrix[13], pb.matrix[14]]
                    };
                    out.push(treovl_core::engine::math::GridVertex {
                        position: parent,
                        color: [1.0, 0.0, 1.0, 0.9],
                    });
                    out.push(treovl_core::engine::math::GridVertex {
                        position: child,
                        color: [0.0, 1.0, 1.0, 0.9],
                    });
                }
                // Small three-axis cross at each joint (as in the original).
                const D: f32 = 0.025;
                for axis in 0..3 {
                    let mut a = child;
                    let mut c = child;
                    a[axis] -= D;
                    c[axis] += D;
                    out.push(treovl_core::engine::math::GridVertex {
                        position: a,
                        color: [1.0, 0.8, 0.2, 1.0],
                    });
                    out.push(treovl_core::engine::math::GridVertex {
                        position: c,
                        color: [1.0, 0.8, 0.2, 1.0],
                    });
                }
            }
            out
        } else {
            Vec::new()
        };
        let opts = RenderOptions {
            is_skinning_enabled: skin_output.is_some()
                || (self.skinning && self.mesh.as_ref().map(|m| m.is_skinned).unwrap_or(false)),
            show_grid: self.show_grid,
            show_axes: self.show_axes,
            show_wire: self.wireframe,
            show_xray: self.xray,
            skin_debug: self.skin_debug,
            skin_debug_bone: self.skin_debug_bone,
            surface_wire: self.surface_wire,
            wire_opacity: 1.0,
            brightness: self.brightness,
            light_set: self.light_set,
            size: (w, h),
            bounds_min: self.bounds_min,
            bounds_max: self.bounds_max,
        };
        let skin_matrices: Vec<glam::Mat4> = skin_output
            .as_ref()
            .map(|o| o.matrices.clone())
            .unwrap_or_default();
        match self
            .renderer
            .render(&sub, &lines, &skin_matrices, opts, &self.camera)
        {
            Ok(pixels) => {
                let needed = (w * h * 4) as usize;
                if pixels.data.len() < needed {
                    eprintln!(
                        "[scene] framebuffer {} < expected {}",
                        pixels.data.len(),
                        needed
                    );
                    return;
                }
                queue.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: &self.texture,
                        mip_level: 0,
                        origin: wgpu::Origin3d::ZERO,
                        aspect: wgpu::TextureAspect::All,
                    },
                    &pixels.data,
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(w * 4),
                        rows_per_image: Some(h),
                    },
                    wgpu::Extent3d {
                        width: w,
                        height: h,
                        depth_or_array_layers: 1,
                    },
                );
            }
            Err(e) => eprintln!("[scene] render error: {e}"),
        }
    }

    pub fn color_view(&self) -> wgpu::TextureView {
        self.texture_view.clone()
    }
}
