//! 3D scene viewport â€” adapter around the original `treovl-render` WgpuRenderer.
//! Keeps the ImGui-facing API (load_mesh, orbit, gizmo projection, color_view)
//! while delegating real GPU rendering to the original renderer pipeline.
use anyhow::Result;

use treovl_core::engine::assets::mesh::ParsedMeshData;
use treovl_core::engine::math::Vector3;
use treovl_render::{RenderOptions, SubmeshDrawData, ViewportCamera, WgpuRenderer};

/// Frame state kept on the ImGui side (the original renderer owns camera/opts).
pub struct SceneRenderer {
    renderer: WgpuRenderer,
    camera: ViewportCamera,
    mesh: Option<ParsedMeshData>,
    // GPU texture that receives the CPU framebuffer for ImGui display.
    device: wgpu::Device,
    texture: wgpu::Texture,
    texture_view: wgpu::TextureView,
    width: u32,
    height: u32,
    // Viewport options
    show_grid: bool,
    wireframe: bool,
    xray: bool,
    shading: u8,
    selected: bool,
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
            device: device.clone(),
            texture,
            texture_view,
            width: width.max(1),
            height: height.max(1),
            show_grid: true,
            wireframe: false,
            xray: false,
            shading: 0,
            selected: false,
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
    }

    pub fn set_view_flags(
        &mut self,
        show_grid: bool,
        _show_axes: bool,
        wireframe: bool,
        xray: bool,
        shading: u8,
    ) {
        self.show_grid = show_grid;
        self.wireframe = wireframe;
        self.xray = xray;
        self.shading = shading;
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
    }
    pub fn orbit(&mut self, dx: f32, dy: f32) {
        self.camera.yaw += dx * 0.01;
        self.camera.pitch = (self.camera.pitch + dy * 0.01).clamp(-1.5, 1.5);
    }
    pub fn zoom(&mut self, delta: f32) {
        self.camera.zoom(1.0 + delta * 0.01);
    }

    pub fn object_position(&self) -> [f32; 3] {
        self.obj_position
    }
    pub fn set_selected(&mut self, s: bool) {
        self.selected = s;
    }
    pub fn reset_object(&mut self) {
        self.obj_position = [0.0; 3];
        self.obj_rotation = 0.0;
        self.obj_scale = 1.0;
    }
    pub fn drag_object(&mut self, axis: usize, delta: f32, tool: u8) {
        match tool {
            2 => self.obj_position[axis] += delta,
            3 => self.obj_rotation += delta * 2.0,
            4 => self.obj_scale = (self.obj_scale + delta).clamp(0.1, 10.0),
            _ => {}
        }
    }

    /// 8 corners of the selected object's bounds in NDC (for ImGui outline).
    pub fn cube_corners_ndc(&self) -> [[f32; 2]; 8] {
        let mut out = [[0.0f32; 2]; 8];
        for (i, c) in [
            [self.bounds_min[0], self.bounds_min[1], self.bounds_min[2]],
            [self.bounds_max[0], self.bounds_min[1], self.bounds_min[2]],
            [self.bounds_max[0], self.bounds_max[1], self.bounds_min[2]],
            [self.bounds_min[0], self.bounds_max[1], self.bounds_min[2]],
            [self.bounds_min[0], self.bounds_min[1], self.bounds_max[2]],
            [self.bounds_max[0], self.bounds_min[1], self.bounds_max[2]],
            [self.bounds_max[0], self.bounds_max[1], self.bounds_max[2]],
            [self.bounds_min[0], self.bounds_max[1], self.bounds_max[2]],
        ]
        .iter()
        .enumerate()
        {
            let p = [
                c[0] * self.obj_scale + self.obj_position[0],
                c[1] * self.obj_scale + self.obj_position[1],
                c[2] * self.obj_scale + self.obj_position[2],
            ];
            out[i] = self.world_to_ndc(p);
        }
        out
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

    pub fn load_default_cube(&mut self, _device: &wgpu::Device, _queue: &wgpu::Queue) {
        self.mesh = None;
        self.has_custom_mesh = false;
        self.bounds_min = [-1.0; 3];
        self.bounds_max = [1.0; 3];
        self.reset_object();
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
        self.mesh = Some(mesh);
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
        self.frame_rate = clip.frame_rate.max(1.0);
        self.duration = clip.duration_seconds.max(0.1);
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

    pub fn render(&mut self, _device: &wgpu::Device, queue: &wgpu::Queue, delta: f32) {
        if self.playing {
            self.time = (self.time + delta) % self.duration;
        }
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

        // Build SubmeshDrawData from the loaded ParsedMeshData (or a cube fallback).
        let sub: Vec<SubmeshDrawData> = match &self.mesh {
            Some(m) => vec![SubmeshDrawData {
                positions: &m.positions,
                indices: &m.indices,
                normals: &m.normals,
                tangents: &m.tangents,
                uvs: &m.uvs,
                joints: &m.joints,
                weights: &m.weights,
                has_skin_data: m.is_skinned,
                joint_remap: None,
                texture: None,
                normal_texture: None,
            }],
            None => Vec::new(),
        };

        // Grid and gizmo are built internally by the original renderer.
        let lines: Vec<treovl_core::engine::math::GridVertex> = Vec::new();
        let opts = RenderOptions {
            is_skinning_enabled: self.mesh.as_ref().map(|m| m.is_skinned).unwrap_or(false),
            show_grid: self.show_grid,
            show_wire: self.wireframe,
            show_xray: self.xray,
            skin_debug: false,
            skin_debug_bone: None,
            surface_wire: false,
            wire_opacity: 1.0,
            size: (w, h),
            bounds_min: self.bounds_min,
            bounds_max: self.bounds_max,
        };
        let skin_matrices: Vec<glam::Mat4> = Vec::new();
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
