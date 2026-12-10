//! Frame orchestration: the cache check, the uniform setup and the frame assembly.

use std::time::{Duration, Instant};

use super::texture::RgbaBuffer;
use anyhow::Result;
use glam::{Mat4, Vec3};

use super::camera::{ViewportCamera, look_at_rh, perspective_rh_zo};
use super::cortao;
use super::gizmo::build_gpu_gizmo_vertices;
use super::pipelines::{BonesUniform, SceneUniform};
use super::{
    GridVertex, RenderOptions, RenderStateKey, RenderStats, SubmeshDrawData, WgpuRenderer, ssr,
};
use treovl_core::engine::math::MAX_SKIN_BONES;

/// What the render pass needs to know about the frame that was prepared.
pub(super) struct FrameSetup {
    pub grid_count: u32,
    pub skeleton_count: u32,
    pub total_line_count: u32,
    pub show_wire: bool,
    /// Opaque textured geometry goes through the visibility buffer.
    pub visibility_buffer: bool,
    pub show_grid: bool,
    pub show_xray: bool,
    pub surface_wire: bool,
    pub gizmo_count: u32,
    /// Viewport clear colour.
    pub background: [f32; 3],
    /// Camera eye in world space, for sorting transparent draws.
    pub camera_eye: [f32; 3],
    /// Draw the preset's sky dome before the geometry.
    pub sky_enabled: bool,
    /// First point light position; retained for the disabled cube shadow pass.
    #[allow(dead_code)]
    pub point_light: Option<[f32; 3]>,
}

impl WgpuRenderer {
    /// Renders one frame and returns the resulting pixels.
    pub fn render(
        &mut self,
        submeshes: &[SubmeshDrawData],
        debug_lines: &[GridVertex],
        skin_matrices: &[Mat4],
        options: RenderOptions,
        cam: &ViewportCamera,
    ) -> Result<RgbaBuffer> {
        let (width, height) = options.size;

        // 1. Nothing changed since the last frame - reuse the pixels.
        let current_key = self.render_key(submeshes, debug_lines, skin_matrices, &options, cam);
        if self.last_render_key.as_ref() == Some(&current_key)
            && let Some(ref prev) = self.last_pixel_buffer
        {
            return Ok(prev.clone());
        }

        let now = Instant::now();
        if now.duration_since(self.last_frame_time) < Duration::from_millis(15)
            && let Some(ref prev) = self.last_pixel_buffer
            && prev.width == width
            && prev.height == height
        {
            return Ok(prev.clone());
        }
        self.last_frame_time = now;

        // 2. Scene setup, uniforms, ground grid and gizmo.
        let setup = self.prepare_frame(debug_lines, skin_matrices, &options, cam);

        // 3. Upload the geometry and the textures.
        let frame_start = Instant::now();
        let draw_calls = self.prepared_draw_calls(
            submeshes,
            skin_matrices,
            cam,
            options.show_wire || options.surface_wire,
            options.wire_opacity,
            options.is_skinning_enabled,
            options.visibility_buffer,
        );
        let upload_ms = frame_start.elapsed().as_secs_f32() * 1000.0;
        self.dump_draw_calls(&draw_calls, submeshes);

        // 4. Record the render pass and read the pixels back.
        let pixels = self.record_and_readback(&setup, &draw_calls, width, height)?;
        self.last_stats = render_stats(
            submeshes,
            &draw_calls,
            upload_ms,
            frame_start.elapsed().as_secs_f32() * 1000.0,
        );

        self.last_render_key = Some(current_key);
        self.last_pixel_buffer = Some(pixels.clone());
        Ok(pixels)
    }

    /// Renders directly into a caller-owned texture view. Fast GUI path:
    /// no full-frame readback; visibility-buffer frames periodically read back
    /// a small diagnostic probe.
    pub fn render_to_view(
        &mut self,
        submeshes: &[SubmeshDrawData],
        debug_lines: &[GridVertex],
        skin_matrices: &[Mat4],
        options: RenderOptions,
        cam: &ViewportCamera,
        target_view: &wgpu::TextureView,
    ) {
        let (width, height) = options.size;
        let key = self.render_key(submeshes, debug_lines, skin_matrices, &options, cam);
        if self.last_direct_key.as_ref() == Some(&key) {
            return;
        }
        self.last_direct_key = Some(key);

        let setup = self.prepare_frame(debug_lines, skin_matrices, &options, cam);
        let frame_start = Instant::now();
        let draw_calls = self.prepared_draw_calls(
            submeshes,
            skin_matrices,
            cam,
            options.show_wire || options.surface_wire,
            options.wire_opacity,
            options.is_skinning_enabled,
            options.visibility_buffer,
        );
        let upload_ms = frame_start.elapsed().as_secs_f32() * 1000.0;
        self.dump_draw_calls(&draw_calls, submeshes);
        self.record_to_view(&setup, &draw_calls, width, height, target_view);
        if setup.visibility_buffer {
            // Readback stalls the GPU; probe only every 20th frame.
            self.vb_probe_tick = self.vb_probe_tick.wrapping_add(1);
            if self.vb_probe_tick.is_multiple_of(20) {
                self.log_vb_terrain_debug();
            }
        }
        self.last_stats = render_stats(
            submeshes,
            &draw_calls,
            upload_ms,
            frame_start.elapsed().as_secs_f32() * 1000.0,
        );
        if let Some(probe) = self.vb_probe {
            self.last_stats.vb_probe = probe;
            self.last_stats.vb_probe_valid = probe[22] != 0;
        }
    }

    /// Throttled readback of the terrain resolve's numeric debug buffer.
    ///
    /// The probe is not one-shot: the first sample can land on a pixel with no
    /// terrain ID, and an empty result must not freeze the HUD forever.
    fn log_vb_terrain_debug(&mut self) {
        let Some(source) = self.vb_terrain_debug.clone() else {
            return;
        };
        let readback = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("VB Terrain Debug Readback"),
            size: 128,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("VB Terrain Debug Readback Encoder"),
            });
        encoder.copy_buffer_to_buffer(&source, 0, &readback, 0, 128);
        self.queue.submit(std::iter::once(encoder.finish()));
        let slice = readback.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |result| {
            let _ = tx.send(result);
        });
        self.device
            .poll(wgpu::PollType::Wait {
                submission_index: None,
                timeout: None,
            })
            .expect("poll");
        rx.recv().expect("map channel").expect("map");
        let data = slice.get_mapped_range().expect("mapped range").to_vec();
        readback.unmap();
        let word = |i: usize| u32::from_le_bytes(data[i * 4..i * 4 + 4].try_into().unwrap());
        let mut probe = [0u32; 32];
        for (slot, value) in probe.iter_mut().enumerate() {
            *value = word(slot);
        }
        self.vb_probe = Some(probe);
        // Slot 22 is the fragment's lock: zero means no terrain sample was
        // captured this frame and the HUD must keep the previous values.
        if probe[22] == 0 {
            return;
        }
        if !self.vb_terrain_debug_logged {
            self.vb_terrain_debug_logged = true;
            crate::debug_log(
                "terrain",
                "info",
                &format!(
                    "VB terrain probe: inst={} tri={} idx=({},{},{}) expanded=({:.2},{:.2},{:.2}) \n                    w=({:.3},{:.3},{:.3}) bary=({:.3},{:.3},{:.3}) total={:.3e} lam=({:.3e},{:.3e},{:.3e}) slot={}",
                    probe[0],
                    probe[1],
                    probe[2],
                    probe[3],
                    probe[4],
                    f32::from_bits(probe[5]),
                    f32::from_bits(probe[6]),
                    f32::from_bits(probe[7]),
                    f32::from_bits(probe[11]),
                    f32::from_bits(probe[12]),
                    f32::from_bits(probe[13]),
                    f32::from_bits(probe[16]),
                    f32::from_bits(probe[17]),
                    f32::from_bits(probe[18]),
                    f32::from_bits(probe[15]),
                    f32::from_bits(probe[19]),
                    f32::from_bits(probe[20]),
                    f32::from_bits(probe[21]),
                    probe[14],
                ),
            );
        }
    }

    /// One-shot per-draw diagnostic dump.
    ///
    /// Enable with `TREOVL_DEBUG=draws` (or `all`), or `TREOVL_DUMP_DRAWS=1`.
    /// The dump lists the instance/index range, material and pipeline flags,
    /// the world bounds and the texture sizes the upload actually produced.
    fn dump_draw_calls(
        &self,
        draw_calls: &[super::PreparedDrawCall],
        submeshes: &[SubmeshDrawData],
    ) {
        static DUMPED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        let forced = std::env::var_os("TREOVL_DUMP_DRAWS").is_some();
        // The dump is verbose, so it stays opt-in even when all other log
        // categories are on by default.
        let requested = std::env::var("TREOVL_DEBUG")
            .map(|spec| {
                spec.split(',').any(|part| {
                    matches!(part.trim().to_ascii_lowercase().as_str(), "draws" | "all")
                })
            })
            .unwrap_or(false);
        if !forced && !requested {
            return;
        }
        if DUMPED.swap(true, std::sync::atomic::Ordering::Relaxed) {
            return;
        }
        crate::append_debug_log(&format!(
            "[info][draws] === per-draw dump: {} calls ===",
            draw_calls.len()
        ));
        let tex_size = |tex: Option<&super::TextureData>| {
            tex.map(|t| format!("{}x{}", t.width, t.height))
                .unwrap_or_else(|| "-".to_string())
        };
        for (i, call) in draw_calls.iter().enumerate() {
            let sm = &submeshes[call.submesh_idx];
            crate::append_debug_log(&format!(
                concat!(
                    "[info][draws] #{i:04} sub={sub} inst={inst} group={group} mat={mat:#x} ",
                    "slot={slot} idx=[{first}..{last}) tris={tris} ",
                    "flags=terrain:{terrain},cutout:{cutout},blend:{blend},water:{water},",
                    "visible:{visible},cullable:{cullable} ",
                    "bounds=({bmin:?}..{bmax:?}) tex={tex} normal={normal} mask={mask}"
                ),
                i = i,
                sub = call.submesh_idx,
                inst = call.instance,
                group = call.group_kind,
                mat = call.material,
                slot = call.material_slot,
                first = call.index_offset,
                last = call.index_offset + call.index_count,
                tris = call.index_count / 3,
                terrain = call.terrain as u8,
                cutout = call.cutout as u8,
                blend = call.blend as u8,
                water = call.water as u8,
                visible = call.visible as u8,
                cullable = call.cullable as u8,
                bmin = call.bounds_min,
                bmax = call.bounds_max,
                tex = tex_size(sm.texture.as_ref()),
                normal = tex_size(sm.normal_texture.as_ref()),
                mask = tex_size(sm.mask_texture.as_ref()),
            ));
        }
    }

    /// Cost of the last rendered frame (draw calls, triangles, timings).
    pub fn stats(&self) -> RenderStats {
        self.last_stats
    }

    /// Whether the device supports multi-draw indirect with first instance,
    /// the prerequisite of the GPU-driven draw prototype.
    pub fn supports_multi_draw(&self) -> bool {
        self.multi_draw
    }

    /// Builds the cache key that decides whether the frame can be skipped.
    fn render_key(
        &self,
        submeshes: &[SubmeshDrawData],
        debug_lines: &[GridVertex],
        skin_matrices: &[Mat4],
        options: &RenderOptions,
        cam: &ViewportCamera,
    ) -> RenderStateKey {
        let (width, height) = options.size;
        let show_grid = options.show_grid;
        let show_wire = options.show_wire;
        let is_skinning_enabled = options.is_skinning_enabled;
        let skin_debug = options.skin_debug;
        let skin_debug_bone_bits = options.skin_debug_bone.unwrap_or(u32::MAX);
        let surface_wire = options.surface_wire;
        let wire_opacity_bits = options.wire_opacity.to_bits();

        let mut matrix_hash: u64 = 0xcbf29ce484222325;
        for m in skin_matrices {
            for val in m.to_cols_array() {
                matrix_hash = matrix_hash.wrapping_mul(0x100000001b3) ^ (val.to_bits() as u64);
            }
        }
        // Instance transforms change the frame without touching the geometry.
        for sm in submeshes {
            for val in sm.transform.to_cols_array() {
                matrix_hash = matrix_hash.wrapping_mul(0x100000001b3) ^ (val.to_bits() as u64);
            }
        }
        // Material identity too: the same geometry with another texture or
        // pipeline flag is a different frame, and the bindless slot lives in
        // the instance data written during the upload.
        let mut material_hash: u64 = 0xcbf29ce484222325;
        let mut mix = |value: u64| {
            material_hash = material_hash.wrapping_mul(0x100000001b3) ^ value;
        };
        for sm in submeshes {
            mix(sm.cutout as u64);
            mix(sm.blend as u64);
            mix(sm.water as u64);
            mix(sm.colors.as_ptr() as usize as u64);
            mix(sm.colors.len() as u64);
            for texture in [
                sm.texture.as_ref(),
                sm.normal_texture.as_ref(),
                sm.mask_texture.as_ref(),
            ] {
                let (ptr, len, width, height) = texture
                    .map(|t| {
                        (
                            t.rgba.as_ptr() as usize as u64,
                            t.rgba.len() as u64,
                            t.width as u64,
                            t.height as u64,
                        )
                    })
                    .unwrap_or_default();
                mix(ptr);
                mix(len);
                mix(width);
                mix(height);
            }
        }

        RenderStateKey {
            width,
            height,
            yaw_bits: cam.yaw.to_bits(),
            pitch_bits: cam.pitch.to_bits(),
            dist_bits: cam.distance.to_bits(),
            target_bits: [
                cam.target.x.to_bits(),
                cam.target.y.to_bits(),
                cam.target.z.to_bits(),
            ],
            fov_bits: cam.fov_degrees.to_bits(),
            far_plane_bits: options.far_plane.to_bits(),
            lighting_mode: cam.lighting_mode,
            point_light_count: options.point_light_count,
            debug_view: options.debug_view,
            up_axis: cam.up_axis,
            show_grid,
            show_wire,
            show_xray: options.show_xray,
            skin_debug,
            skin_debug_bone_bits,
            surface_wire,
            wire_opacity_bits,
            is_skinning_enabled,
            debug_lines_len: debug_lines.len(),
            submesh_count: submeshes.len(),
            terrain_epoch: self.terrain_epoch,
            lightmap_bits: {
                let mut bits = [0u32; 8];
                for (slot, value) in options
                    .lightmap_uv
                    .iter()
                    .chain(options.lightmap_extra.iter())
                    .enumerate()
                {
                    bits[slot] = value.to_bits();
                }
                bits
            },
            terrain_bits: submeshes
                .iter()
                .enumerate()
                .filter(|(_, sm)| sm.is_terrain)
                .fold(0u64, |acc, (i, _)| acc | (1u64 << (i.min(63)))),
            particle_epoch: self.particle_epoch,
            matrix_hash,
            material_hash,
            hybrid_threshold_bits: self.hybrid_threshold.to_bits(),
            bounds_min_bits: [
                options.bounds_min[0].to_bits(),
                options.bounds_min[1].to_bits(),
                options.bounds_min[2].to_bits(),
            ],
            bounds_max_bits: [
                options.bounds_max[0].to_bits(),
                options.bounds_max[1].to_bits(),
                options.bounds_max[2].to_bits(),
            ],
        }
    }

    /// Sets up the scene, the uniform buffers, the ground grid and the gizmo.
    fn prepare_frame(
        &mut self,
        debug_lines: &[GridVertex],
        skin_matrices: &[Mat4],
        options: &RenderOptions,
        cam: &ViewportCamera,
    ) -> FrameSetup {
        let (width, height) = options.size;
        let is_skinning_enabled = options.is_skinning_enabled;

        let min = Vec3::from_array(options.bounds_min);
        let max = Vec3::from_array(options.bounds_max);
        // The camera target is authoritative. The asset bounds were previously
        // used here, which meant WASD changed `camera.target` but the view
        // matrix never moved - the camera appeared stuck.
        let center = Vec3::new(cam.target.x, cam.target.y, cam.target.z);

        let aspect = width as f32 / height as f32;
        let fov_rad = cam.fov_degrees.to_radians().clamp(0.4, 2.0);
        let far = options.far_plane.clamp(100.0, 500_000.0);
        // Keep a sane near/far ratio: a huge far plane with a fixed 0.1 near
        // plane destroys depth precision and causes z-fighting on levels.
        // A near plane that grows with the orbit distance clips geometry when the
        // free camera flies up to it; keep it small, the 32-bit float depth
        // still resolves the level.
        let near = (cam.distance * 0.01).clamp(0.01, 0.1).min(far * 0.1);
        let proj = perspective_rh_zo(fov_rad, aspect, near, far);

        let eye = center
            + Vec3::new(
                cam.yaw.sin() * cam.pitch.cos() * cam.distance,
                cam.pitch.sin() * cam.distance,
                cam.yaw.cos() * cam.pitch.cos() * cam.distance,
            );
        let view = look_at_rh(eye, center, Vec3::Y);
        let view_proj = proj * view;
        self.view_proj = view_proj;

        // Zero strength means the effect is genuinely off: do not run any SSR
        // compute passes (and do not keep feeding temporal history).
        self.ssr_frame = (options.ssr_strength > 0.001).then_some(ssr::FrameParams {
            inv_view_proj: view_proj.inverse(),
            view_proj,
            camera_pos: eye,
            width,
            height,
            max_steps: 32,
            thickness: (max - min).length().max(1.0) * 0.08,
        });

        self.cortao_frame = Some(cortao::FrameParams {
            width,
            height,
            proj,
            near: 0.1,
            far: 2000.0,
            max_radius: (max - min).length().max(1.0),
        });
        self.ao_temporal_frame = Some(super::ao_temporal::FrameParams {
            inv_view_proj: view_proj.inverse(),
            view_proj,
            width,
            height,
        });

        // Orthographic light camera for the key-light shadow map.
        // Mesh bounds are Z-up; world/light space is Y-up (same conversion as
        // the vertex shader). Otherwise the shadow frustum misses the model.
        let wmin = Vec3::new(min.x, -min.z, min.y);
        let wmax = Vec3::new(max.x, -max.z, max.y);
        let light_center = (wmin + wmax) * 0.5;
        let radius = ((wmax - wmin).length() * 0.5).max(1.0);
        let light_dir = Vec3::new(0.5, 0.85, 0.65).normalize();
        let light_eye = light_center + light_dir * radius * 3.0;
        let light_view = look_at_rh(light_eye, light_center, Vec3::Y);

        // Fit the ortho frustum tightly around the model in LIGHT space.
        // A radius-based square wasted most of the 2048² map on empty space.
        let mut lmin = Vec3::splat(f32::INFINITY);
        let mut lmax = Vec3::splat(f32::NEG_INFINITY);
        for x in [wmin.x, wmax.x] {
            for y in [wmin.y, wmax.y] {
                for z in [wmin.z, wmax.z] {
                    let p = light_view.transform_point3(Vec3::new(x, y, z));
                    lmin = lmin.min(p);
                    lmax = lmax.max(p);
                }
            }
        }
        let pad = 0.15 * (lmax - lmin).max_element().max(0.1);
        lmin -= Vec3::splat(pad);
        lmax += Vec3::splat(pad);
        let (left, right, bottom, top) = (lmin.x, lmax.x, lmin.y, lmax.y);
        let near = (-lmax.z).max(0.1);
        let far = (-lmin.z).max(near + 0.1);
        let sx = 2.0 / (right - left);
        let sy = 2.0 / (top - bottom);
        // WebGPU NDC depth is [0, 1], not OpenGL's [-1, 1].
        let sz = -1.0 / (far - near);
        let light_proj = Mat4::from_cols_array(&[
            sx,
            0.0,
            0.0,
            0.0,
            0.0,
            sy,
            0.0,
            0.0,
            0.0,
            0.0,
            sz,
            0.0,
            -(right + left) / (right - left),
            -(top + bottom) / (top - bottom),
            -near / (far - near),
            1.0,
        ]);
        let shadow_texel_world = (right - left).max(top - bottom) / 2048.0;

        // Far cascade: same light direction, wider frustum for distant geometry.
        let lcenter = (lmin + lmax) * 0.5;
        let spread = 2.2f32;
        let flmin = lcenter + (lmin - lcenter) * spread;
        let flmax = lcenter + (lmax - lcenter) * spread;
        let near_far = (-flmax.z).max(0.1);
        let far_far = (-flmin.z).max(near_far + 0.1);
        let fsx = 2.0 / (flmax.x - flmin.x);
        let fsy = 2.0 / (flmax.y - flmin.y);
        let fsz = -1.0 / (far_far - near_far);
        let far_proj = Mat4::from_cols_array(&[
            fsx,
            0.0,
            0.0,
            0.0,
            0.0,
            fsy,
            0.0,
            0.0,
            0.0,
            0.0,
            fsz,
            0.0,
            -(flmax.x + flmin.x) / (flmax.x - flmin.x),
            -(flmax.y + flmin.y) / (flmax.y - flmin.y),
            -near_far / (far_far - near_far),
            1.0,
        ]);
        let far_view_proj = far_proj * light_view;
        let cascade_split = radius * 3.0;
        let light_view_proj = light_proj * light_view;

        let scene_uniform = SceneUniform {
            view_proj: view_proj.to_cols_array(),
            inv_view_proj: view_proj.inverse().to_cols_array(),
            lightmap_uv: options.lightmap_uv,
            lightmap_extra: options.lightmap_extra,
            mask_debug0: options.mask_debug0,
            mask_debug1: options.mask_debug1,
            tile_debug0: options.tile_debug0,
            tile_debug1: options.tile_debug1,
            params: [
                // Buffer debug views need the full lit path to reach the end of
                // fs_main, so ignore the Flat/Unlit preset while debugging.
                if options.debug_view == 0 {
                    cam.lighting_mode as f32
                } else {
                    0.0
                },
                if is_skinning_enabled && !skin_matrices.is_empty() {
                    1.0
                } else {
                    0.0
                },
                cam.up_axis as f32,
                if !options.skin_debug {
                    0.0
                } else if options.smooth_weights {
                    1.0
                } else {
                    options
                        .skin_debug_bone
                        .map(|b| (b + 2) as f32)
                        .unwrap_or(2.0)
                },
            ],
            extras: [
                options.brightness,
                options.light_set as f32,
                light_dir.z,
                shadow_texel_world,
            ],
            light_view_proj: light_view_proj.to_cols_array(),
            far_light_view_proj: far_view_proj.to_cols_array(),
            flags: [
                if options.shadows { 1.0 } else { 0.0 },
                if options.ao { 1.0 } else { 0.0 },
                light_dir.x,
                light_dir.y,
            ],
            cascade: [
                cascade_split,
                2.0,
                if options.show_wire {
                    0.0
                } else {
                    options.ssr_strength
                },
                options.debug_view as f32,
            ],
            // w carries the environment mode: 0 = equirectangular, 1 = cubemap.
            camera_pos: [
                eye.x,
                eye.y,
                eye.z,
                if self.env_is_cube { 1.0 } else { 0.0 },
            ],
            point_meta: [
                options.point_light_count.min(8) as f32,
                if options.point_light_count > 0 {
                    1.0
                } else {
                    0.0
                },
                // Camera planes, used by the Buf depth view in both shaders.
                near,
                far,
            ],
            point_positions: {
                let mut values = [[0.0f32; 4]; 8];
                for (slot, light) in options
                    .point_lights
                    .iter()
                    .take(options.point_light_count.min(8))
                    .enumerate()
                {
                    values[slot] = [
                        light.position[0],
                        light.position[1],
                        light.position[2],
                        light.radius,
                    ];
                }
                values
            },
            point_colors: {
                let mut values = [[0.0f32; 4]; 8];
                for (slot, light) in options
                    .point_lights
                    .iter()
                    .take(options.point_light_count.min(8))
                    .enumerate()
                {
                    values[slot] = [
                        light.color[0],
                        light.color[1],
                        light.color[2],
                        light.intensity,
                    ];
                }
                values
            },
            light0_dir: [
                options.lighting.light0_dir[0],
                options.lighting.light0_dir[1],
                options.lighting.light0_dir[2],
                0.0,
            ],
            light0_color: [
                options.lighting.light0_color[0],
                options.lighting.light0_color[1],
                options.lighting.light0_color[2],
                0.0,
            ],
            light1_dir: [
                options.lighting.light1_dir[0],
                options.lighting.light1_dir[1],
                options.lighting.light1_dir[2],
                0.0,
            ],
            light1_color: [
                options.lighting.light1_color[0],
                options.lighting.light1_color[1],
                options.lighting.light1_color[2],
                0.0,
            ],
            ambient: [
                options.lighting.ambient[0],
                options.lighting.ambient[1],
                options.lighting.ambient[2],
                0.0,
            ],
            fog: [
                options.lighting.fog_color[0],
                options.lighting.fog_color[1],
                options.lighting.fog_color[2],
                options.lighting.fog_start,
            ],
            fog_params: [
                options.lighting.fog_end,
                if options.lighting.fog_enabled() {
                    1.0
                } else {
                    0.0
                },
                if options.lighting.sky_enabled {
                    1.0
                } else {
                    0.0
                },
                0.0,
            ],
            sky: options.lighting.sky,
            sun: [
                options.lighting.sun_color[0],
                options.lighting.sun_color[1],
                options.lighting.sun_color[2],
                options.lighting.glare,
            ],
            time: [options.time, 0.0, 0.0, 0.0],
            terrain_grid: options.terrain_grid,
        };
        self.last_shadow_uniform = Some(scene_uniform);
        let shadow_uniform = SceneUniform {
            view_proj: light_view_proj.to_cols_array(),
            ..scene_uniform
        };

        self.queue.write_buffer(
            &self.pipelines.shadow_buffer,
            0,
            bytemuck::cast_slice(&[shadow_uniform]),
        );
        let shadow_far_uniform = SceneUniform {
            view_proj: far_view_proj.to_cols_array(),
            ..scene_uniform
        };
        self.queue.write_buffer(
            &self.pipelines.shadow_far_buffer,
            0,
            bytemuck::cast_slice(&[shadow_far_uniform]),
        );

        self.queue.write_buffer(
            &self.pipelines.scene_buffer,
            0,
            bytemuck::cast_slice(&[scene_uniform]),
        );

        if is_skinning_enabled && !skin_matrices.is_empty() {
            let mut bones_data = BonesUniform {
                matrices: [Mat4::IDENTITY.to_cols_array(); MAX_SKIN_BONES],
            };
            // The last slot is reserved as the identity matrix for submesh
            // joints that have no name match in the animation rig.
            for (idx, mat) in skin_matrices.iter().take(MAX_SKIN_BONES - 1).enumerate() {
                bones_data.matrices[idx] = mat.to_cols_array();
            }
            self.queue.write_buffer(
                &self.pipelines.bones_buffer,
                0,
                bytemuck::cast_slice(&[bones_data]),
            );
        }

        // The ground grid is now a screen-space fullscreen triangle (see
        // `fs_infinite_grid`); no finite line buffer is generated here. The
        // line buffer below is used only for skeleton/debug overlays.
        let grid_vertices: Vec<GridVertex> = Vec::new();
        let grid_count = 0u32;
        let skeleton_count = debug_lines.len() as u32;
        let total_line_count = grid_count + skeleton_count;

        let mut all_lines = Vec::with_capacity(total_line_count as usize);
        all_lines.extend_from_slice(&grid_vertices);
        all_lines.extend_from_slice(debug_lines);

        if total_line_count > 0 {
            let need_new = match &self.grid_buffer {
                Some((_, cap)) => *cap < all_lines.len(),
                None => true,
            };
            if need_new {
                let new_cap = all_lines.len().next_power_of_two().max(512);
                let buf = self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("Persistent Grid & Lines Buffer"),
                    size: (new_cap * std::mem::size_of::<GridVertex>()) as u64,
                    usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                self.grid_buffer = Some((buf, new_cap));
            }
            if let Some((ref buf, _)) = self.grid_buffer {
                self.queue
                    .write_buffer(buf, 0, bytemuck::cast_slice(&all_lines));
            }
        }

        let gizmo_vertices = if options.show_axes {
            build_gpu_gizmo_vertices(cam, aspect)
        } else {
            Vec::new()
        };
        if !gizmo_vertices.is_empty() {
            let need_new = match &self.gizmo_buffer {
                Some((_, cap)) => *cap < gizmo_vertices.len(),
                None => true,
            };
            if need_new {
                let new_cap = gizmo_vertices.len().next_power_of_two().max(160);
                let buf = self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("Persistent Gizmo Vertex Buffer"),
                    size: (new_cap * std::mem::size_of::<GridVertex>()) as u64,
                    usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                self.gizmo_buffer = Some((buf, new_cap));
            }
            if let Some((ref buf, _)) = self.gizmo_buffer {
                self.queue
                    .write_buffer(buf, 0, bytemuck::cast_slice(&gizmo_vertices));
            }
        }

        // One-shot diagnostic of the inputs the terrain resolve reads.
        static TERRAIN_INPUTS_LOGGED: std::sync::atomic::AtomicBool =
            std::sync::atomic::AtomicBool::new(false);
        if options.visibility_buffer
            && !TERRAIN_INPUTS_LOGGED.swap(true, std::sync::atomic::Ordering::Relaxed)
        {
            super::debug_log(
                "terrain",
                "info",
                &format!(
                    "scene terrain_grid={:?} far={}",
                    options.terrain_grid, options.far_plane
                ),
            );
        }

        FrameSetup {
            grid_count,
            skeleton_count,
            total_line_count,
            show_wire: options.show_wire,
            visibility_buffer: options.visibility_buffer,
            show_grid: options.show_grid,
            show_xray: options.show_xray,
            surface_wire: options.surface_wire,
            gizmo_count: gizmo_vertices.len() as u32,
            background: options.lighting.background,
            camera_eye: eye.to_array(),
            sky_enabled: options.lighting.sky_enabled,
            point_light: if options.point_light_count > 0 {
                options.point_lights.first().map(|l| l.position)
            } else {
                None
            },
        }
    }
}

/// Counters and timings of one rendered frame.
fn render_stats(
    submeshes: &[SubmeshDrawData],
    draw_calls: &[super::PreparedDrawCall],
    upload_ms: f32,
    render_ms: f32,
) -> RenderStats {
    let drawn: Vec<&super::PreparedDrawCall> =
        draw_calls.iter().filter(|call| call.visible).collect();
    let mut keys: Vec<(u8, u64)> = drawn
        .iter()
        .filter(|call| !call.blend)
        .map(|call| (call.group_kind, call.material))
        .collect();
    keys.sort_unstable();
    keys.dedup();
    RenderStats {
        draw_calls: drawn.len() as u32,
        batches: keys.len() as u32,
        opaque_draws: drawn.iter().filter(|call| !call.blend).count() as u32,
        blended_draws: drawn.iter().filter(|call| call.blend).count() as u32,
        culled: (draw_calls.len() - drawn.len()) as u32,
        vertices: submeshes
            .iter()
            .map(|submesh| submesh.positions.len() as u32)
            .sum(),
        triangles: submeshes
            .iter()
            .map(|submesh| submesh.indices.len() as u32 / 3)
            .sum(),
        upload_ms,
        render_ms,
        vb_probe: [0; 32],
        vb_probe_valid: false,
    }
}
