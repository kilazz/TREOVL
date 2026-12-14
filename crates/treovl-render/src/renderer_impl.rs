use super::*;

impl WgpuRenderer {
    /// The wgpu device this renderer draws with. Callers that create their own
    /// targets or readback buffers (the GUI, benchmarks) need it.
    pub fn device(&self) -> &wgpu::Device {
        &self.device
    }

    /// The queue of this renderer's device.
    pub fn queue(&self) -> &wgpu::Queue {
        &self.queue
    }

    /// Average triangle size (in pixels) up to which the compute rasterizer
    /// is used; larger draws go through the hardware rasterizer.
    pub fn set_hybrid_threshold(&mut self, pixels: f32) {
        self.hybrid_threshold = pixels;
    }

    /// Bake the terrain tile atlas into a diffuse texture on the GPU.
    /// `tiles` packs main index in bits 0..3, soil blend in bits 8..11,
    /// legacy cliff index in bits 16..19, B1..B4 side index in bits 24..25,
    /// cover variant in bits 28..30 and the authored ground bit in bit 31.
    /// `side` is the optional 2x2 atlas of the four cliff diffuse textures.
    pub fn bake_terrain(&mut self, input: TerrainBakeInput<'_>) {
        let TerrainBakeInput {
            grid_w,
            grid_h,
            tiles,
            atlas_rgba,
            atlas_w,
            atlas_h,
            side,
        } = input;
        // 8 output pixels per grid cell: 512x512 grids bake to 4096x4096.
        let bake_scale = 8u32;
        let out_w = grid_w * bake_scale;
        let out_h = grid_h * bake_scale;
        // A ground atlas tile covers four world units (TowerHeart
        // kTerrainTileSpan), so one output texel covers
        // (4 / tile_texels) / bake_scale of the atlas: sample that mip.
        let tile_texels = (atlas_w / 4) as f32;
        let ground_span = 4.0f32;
        let atlas_lod = (tile_texels / (ground_span * bake_scale as f32))
            .log2()
            .max(0.0);
        // Full mip chain of the atlas, so the dense tile repeat does not alias.
        let mips = build_mip_chain(atlas_rgba, atlas_w, atlas_h);
        let atlas = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Terrain Atlas"),
            size: wgpu::Extent3d {
                width: atlas_w,
                height: atlas_h,
                depth_or_array_layers: 1,
            },
            mip_level_count: mips.len() as u32,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        for (level, (width, height, rgba)) in mips.iter().enumerate() {
            self.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &atlas,
                    mip_level: level as u32,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                rgba,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(*width * 4),
                    rows_per_image: Some(*height),
                },
                wgpu::Extent3d {
                    width: *width,
                    height: *height,
                    depth_or_array_layers: 1,
                },
            );
        }
        // Neutral 1x1 side atlas: a missing palette still renders terrain in
        // its authored atlas tiles rather than sampling uninitialised memory.
        let neutral_side = vec![128u8, 128, 128, 255];
        let (side_data, sw, sh) = match side {
            Some((w, h, rgba)) => (rgba.as_slice(), *w, *h),
            None => (neutral_side.as_slice(), 1, 1),
        };
        let side_texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Terrain Side Atlas"),
            size: wgpu::Extent3d {
                width: sw,
                height: sh,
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
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &side_texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            side_data,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(sw * 4),
                rows_per_image: Some(sh),
            },
            wgpu::Extent3d {
                width: sw,
                height: sh,
                depth_or_array_layers: 1,
            },
        );
        let side_view = side_texture.create_view(&Default::default());
        let tile_buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Terrain Tile Indices"),
            size: (tiles.len() * 4).max(4) as wgpu::BufferAddress,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        self.queue
            .write_buffer(&tile_buffer, 0, bytemuck::cast_slice(tiles));
        // Same indices exposed to the TileIndex debug view in terrain.wgsl.
        let tile_debug_buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Terrain Tile Debug Buffer"),
            size: (tiles.len() * 4).max(4) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        self.queue
            .write_buffer(&tile_debug_buffer, 0, bytemuck::cast_slice(tiles));
        self.terrain_tile_debug_buffer = Some(tile_debug_buffer);
        let lightmap_view = self
            .terrain_lightmap_view
            .as_ref()
            .unwrap_or(&self.pipelines.fallback_normal_view);
        let tile_view = self.terrain_tile_debug_buffer.as_ref().unwrap();
        let lightmap_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Terrain Lightmap Bind Group"),
            layout: &self.pipelines.terrain_lightmap_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(lightmap_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.pipelines.default_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Buffer(tile_view.as_entire_buffer_binding()),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&side_view),
                },
            ],
        });
        self.terrain_lightmap_bind_group = Some(lightmap_group);
        let param_buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Terrain Bake Params"),
            // 8 u32 + 2 vec4 + 2 u32 (use_mask, lod_bits); 80-byte uniform.
            size: 80,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut params = Vec::with_capacity(64);
        let side_w = side.map(|s| s.0).unwrap_or(1);
        let side_h = side.map(|s| s.1).unwrap_or(1);
        let has_side = u32::from(side.is_some());
        for v in [
            grid_w, grid_h, atlas_w, atlas_h, bake_scale, side_w, side_h, has_side,
        ] {
            params.extend_from_slice(&v.to_le_bytes());
        }
        for v in self.terrain_bake_uv {
            params.extend_from_slice(&v.to_le_bytes());
        }
        for v in self.terrain_bake_extra {
            params.extend_from_slice(&v.to_le_bytes());
        }
        let use_mask = u32::from(self.terrain_lightmap_view.is_some());
        params.extend_from_slice(&use_mask.to_le_bytes());
        // Mip level of the atlas that matches one output texel.
        params.extend_from_slice(&atlas_lod.to_bits().to_le_bytes());
        params.resize(80, 0);
        self.queue.write_buffer(&param_buffer, 0, &params);
        let output = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("GPU Baked Terrain Diffuse"),
            size: wgpu::Extent3d {
                width: out_w,
                height: out_h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let atlas_view = atlas.create_view(&Default::default());
        self.terrain_atlas_view = Some(atlas_view.clone());
        let output_view = output.create_view(&Default::default());
        let bake_bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Terrain Bake Bind Group"),
            layout: &self.pipelines.terrain_bake_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&atlas_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Buffer(tile_buffer.as_entire_buffer_binding()),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&output_view),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Buffer(
                        param_buffer.as_entire_buffer_binding(),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(
                        self.terrain_lightmap_view
                            .as_ref()
                            .unwrap_or(&self.pipelines.fallback_normal_view),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::Sampler(&self.pipelines.default_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 6,
                    resource: wgpu::BindingResource::TextureView(&side_view),
                },
            ],
        });
        let draw_bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Terrain Draw Bind Group"),
            layout: &self.pipelines.texture_bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&output_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.pipelines.default_sampler),
                },
                wgpu::BindGroupEntry {
                    // The terrain has no authored normal atlas. Bind the
                    // neutral 1x1 map so the shipped normal reconstruction
                    // reduces to the vertex normal instead of reading the
                    // baked diffuse as if it were a normal map.
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(
                        &self.pipelines.fallback_normal_view,
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(&self.pipelines.default_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(&atlas_view),
                },
            ],
        });
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Terrain Bake Encoder"),
            });
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("Terrain Bake Pass"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.pipelines.terrain_bake_pipeline);
            pass.set_bind_group(0, &bake_bind, &[]);
            pass.dispatch_workgroups(out_w.div_ceil(8), out_h.div_ceil(8), 1);
        }
        self.queue.submit(std::iter::once(encoder.finish()));
        self.terrain_output = Some(output);
        self.terrain_bind_group = Some(draw_bind);
        self.terrain_bake_cache = Some((
            grid_w,
            grid_h,
            tiles.to_vec(),
            std::sync::Arc::new((atlas_w, atlas_h, atlas_rgba.to_vec())),
            side.map(|(w, h, rgba)| std::sync::Arc::new((*w, *h, rgba.clone()))),
        ));
        self.terrain_epoch = self.terrain_epoch.wrapping_add(1);
    }

    /// Drops the cached GPU textures and batched draw calls: a new level or
    /// scene replaces them, and keeping them would accumulate memory.
    pub fn reset_upload_cache(&mut self) {
        self.texture_cache.clear();
        self.bindless.reset();
        self.draw_call_cache.clear();
        self.submesh_upload_key = None;
    }

    /// Drops only the geometry batch: an edit that rewrites vertices in place
    /// keeps the same pointers, so the identity key cannot see it.
    pub fn invalidate_geometry_cache(&mut self) {
        self.draw_call_cache.clear();
        self.submesh_upload_key = None;
    }

    /// Update the LM transform used by both debug and material bake, then
    /// re-run the bake so the visible soil/cliff blend follows the sliders.
    pub fn set_terrain_bake_params(&mut self, uv: [f32; 4], extra: [f32; 4]) {
        if self.terrain_bake_uv == uv && self.terrain_bake_extra == extra {
            return;
        }
        self.terrain_bake_uv = uv;
        self.terrain_bake_extra = extra;
        if let Some((grid_w, grid_h, tiles, atlas, side)) = self.terrain_bake_cache.clone() {
            self.bake_terrain(TerrainBakeInput {
                grid_w,
                grid_h,
                tiles: &tiles,
                atlas_rgba: &atlas.2,
                atlas_w: atlas.0,
                atlas_h: atlas.1,
                side: side.as_deref(),
            });
        }
    }

    /// Upload the on-disk terrain lightmap (OMP field 0x25); `rgba` holds one
    /// RGBA8 pixel per texel (`w * h * 4` bytes).
    pub fn set_terrain_lightmap(&mut self, w: u32, h: u32, rgba: &[u8]) {
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Terrain Lightmap"),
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
            texture_binding_view_dimension: None,
        });
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            rgba,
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
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        // The bake rebuilds the bind group with this view and its tile buffer.
        self.terrain_lightmap_view = Some(view);
        self.terrain_epoch = self.terrain_epoch.wrapping_add(1);
        if let Some((grid_w, grid_h, tiles, atlas, side)) = self.terrain_bake_cache.clone() {
            self.bake_terrain(TerrainBakeInput {
                grid_w,
                grid_h,
                tiles: &tiles,
                atlas_rgba: &atlas.2,
                atlas_w: atlas.0,
                atlas_h: atlas.1,
                side: side.as_deref(),
            });
        }
    }

    /// Upload one frame of animated VFX particles.
    ///
    /// Empty input clears the pass. Each particle becomes six billboard
    /// vertices; the caller supplies world positions/colours/sizes per frame.
    pub fn set_particles(&mut self, particles: &[ParticleData]) {
        self.particle_count = particles.len();
        self.particle_epoch = self.particle_epoch.wrapping_add(1);
        if particles.is_empty() {
            self.particle_buffer = None;
            return;
        }
        const CORNERS: [[f32; 2]; 6] = [
            [-1.0, -1.0],
            [1.0, -1.0],
            [1.0, 1.0],
            [-1.0, -1.0],
            [1.0, 1.0],
            [-1.0, 1.0],
        ];
        let mut vertices = Vec::with_capacity(particles.len() * 6);
        for particle in particles {
            for corner in CORNERS {
                vertices.push(ParticleVertex {
                    corner,
                    center: particle.position,
                    color: particle.color,
                    params: [particle.size, 1.0],
                });
            }
        }
        let bytes = bytemuck::cast_slice(&vertices);
        match &self.particle_buffer {
            Some((buffer, capacity)) if *capacity >= bytes.len() => {
                self.queue.write_buffer(buffer, 0, bytes);
            }
            _ => {
                let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("TREOVL Particle Buffer"),
                    size: bytes.len() as wgpu::BufferAddress,
                    usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                self.queue.write_buffer(&buffer, 0, bytes);
                self.particle_buffer = Some((buffer, bytes.len()));
            }
        }
    }

    /// Drop temporal histories after a render-mode change.
    pub fn invalidate_temporal(&mut self) {
        self.ssr.reset_history();
        self.ao_temporal.reset_history();
    }

    pub fn new() -> Result<Self> {
        pollster::block_on(Self::init_async())
    }

    /// Construct using an existing WGPU device/queue (e.g. shared with ImGui).
    pub fn new_with_device(device: wgpu::Device, queue: wgpu::Queue) -> Result<Self> {
        let pipelines = create_pipelines(&device, &queue)?;
        let cortao = cortao::Cortao::new(&device, &queue).expect("CORTAO compute pipelines");
        let ao_temporal = ao_temporal::AoTemporal::new(&device).expect("Temporal AO pipeline");
        let point_shadow =
            point_shadow::PointShadow::new(&device, &pipelines).expect("point shadow pipeline");
        let ssr = ssr::Ssr::new(&device, &queue).expect("SSSR compute pipelines");
        let bindless = BindlessTextures::new(
            pipelines.bindless_capacity,
            &pipelines.fallback_diffuse_view,
            &pipelines.fallback_normal_view,
            &pipelines.fallback_mask_view,
        );
        let multi_draw = device
            .features()
            .contains(wgpu::Features::INDIRECT_FIRST_INSTANCE);
        let compaction = device
            .features()
            .contains(wgpu::Features::MULTI_DRAW_INDIRECT_COUNT);
        Ok(Self {
            device,
            queue,
            pipelines,
            cortao,
            cortao_frame: None,
            ao_temporal,
            ao_temporal_frame: None,
            ssr,
            ssr_frame: None,
            hdri_texture: None,
            hdri_view: None,
            env_is_cube: false,
            point_shadow: Some(point_shadow),
            last_shadow_uniform: None,
            targets_manager: RenderTargetManager::new(),
            last_frame_time: Instant::now(),
            last_pixel_buffer: None,
            grid_buffer: None,
            gizmo_buffer: None,
            particle_buffer: None,
            particle_count: 0,
            particle_epoch: 0,
            submesh_buffers: Vec::new(),
            batch_vertex_buffer: None,
            batch_index_buffer: None,
            batch_vertex_capacity: 0,
            batch_index_capacity: 0,
            instance_buffer: None,
            instance_capacity: 0,
            indirect_buffer: None,
            indirect_capacity: 0,
            hiz_texture: None,
            hiz_views: Vec::new(),
            hiz_size: (0, 0),
            occlusion_boxes: None,
            occlusion_boxes_capacity: 0,
            occlusion_params: None,
            vb_raster_dims: None,
            vb_terrain_debug: None,
            vb_terrain_debug_logged: false,
            vb_probe: None,
            vb_probe_tick: 0,
            hybrid_threshold: 4.0,
            id_position_buffer: None,
            id_position_capacity: 0,
            id_texture: None,
            id_view: None,
            id_size: (0, 0),
            id_draw_buffer: None,
            id_draw_capacity: 0,
            id_starts_buffer: None,
            id_starts_capacity: 0,
            oit_accum: None,
            oit_accum_view: None,
            oit_reveal: None,
            oit_reveal_view: None,
            oit_dummy_view: None,
            oit_size: (0, 0),
            compacted_args: None,
            compaction_counts: None,
            compaction_params: None,
            compaction,
            multi_draw,
            texture_cache: HashMap::new(),
            bindless,
            terrain_output: None,
            terrain_bind_group: None,
            terrain_lightmap_bind_group: None,
            terrain_lightmap_view: None,
            terrain_atlas_view: None,
            terrain_tile_debug_buffer: None,
            terrain_bake_cache: None,
            terrain_bake_uv: [1.0, 1.0, 0.0, 0.0],
            terrain_bake_extra: [0.0, 0.0, 0.55, 0.0],
            terrain_epoch: 0,
            last_render_key: None,
            last_direct_key: None,
            submesh_upload_key: None,
            draw_call_cache: Vec::new(),
            last_stats: RenderStats::default(),
            view_proj: glam::Mat4::IDENTITY,
            direct_depth: None,
            direct_normal: None,
            direct_ssr_color: None,
            ssr_source_debug: None,
        })
    }

    /// Load an equirectangular Radiance HDR image as environment lighting.
    pub fn load_hdri(&mut self, bytes: &[u8]) -> Result<String> {
        let (w, h, pixels) = hdri::decode_hdr(bytes)?;
        self.upload_env(w, h, vec![pixels], false);
        Ok(format!("HDRI {w}x{h}"))
    }

    /// Restore the neutral environment after the user clears the loaded HDRI.
    pub fn clear_hdri(&mut self, device: &wgpu::Device) {
        self.hdri_texture = None;
        self.hdri_view = None;
        self.env_is_cube = false;
        self.pipelines
            .set_env_view(device, self.pipelines.env_placeholder_view.clone());
    }

    /// Load a cubemap from a Radiance HDR cross or an uncompressed DDS cube.
    pub fn load_cubemap(&mut self, bytes: &[u8]) -> Result<String> {
        let (side, faces) = if let Some((side, faces)) = hdri::decode_hdr_cube(bytes)? {
            (side, faces)
        } else {
            dds::decode_dds_cube(bytes)?
        };
        if faces.len() != 6 {
            bail!("cubemap needs exactly six faces");
        }
        self.upload_env(side, side, faces, true);
        Ok(format!("Cubemap {side}x{side} x6"))
    }

    /// Bind a set of faces as a 2D-array environment texture. Equirectangular
    /// maps use one layer; cubemaps use the six D3D faces `+X -X +Y -Y +Z -Z`.
    fn upload_env(&mut self, width: u32, height: u32, faces: Vec<Vec<[f32; 4]>>, is_cube: bool) {
        let layers = faces.len() as u32;
        let mut rgba16 = Vec::with_capacity(width as usize * height as usize * layers as usize * 8);
        for face in &faces {
            for p in face {
                for v in p {
                    rgba16.extend_from_slice(&half::f16::from_f32(*v).to_bits().to_le_bytes());
                }
            }
        }
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Environment Cubemap/Equirect"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: layers,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &rgba16,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width * 8),
                rows_per_image: Some(height),
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: layers,
            },
        );
        let view = texture.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        self.pipelines.set_env_view(&self.device, view.clone());
        self.hdri_texture = Some(texture);
        self.hdri_view = Some(view);
        self.env_is_cube = is_cube;
    }
    async fn init_async() -> Result<Self> {
        let instance = wgpu::Instance::default();

        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: None,
                force_fallback_adapter: false,
                apply_limit_buckets: false,
            })
            .await
            .context("TREOVL: No GPU adapter found on this system.")?;

        let bindless = wgpu::Features::TEXTURE_BINDING_ARRAY
            | wgpu::Features::SAMPLED_TEXTURE_AND_STORAGE_BUFFER_ARRAY_NON_UNIFORM_INDEXING
            | wgpu::Features::PARTIALLY_BOUND_BINDING_ARRAY;
        anyhow::ensure!(
            adapter.features().contains(bindless),
            "TREOVL: the GPU does not support texture binding arrays (needed for bindless materials)."
        );
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                required_features: wgpu::Features::TEXTURE_FORMAT_16BIT_NORM
                    | bindless
                    | (adapter.features()
                        & (wgpu::Features::INDIRECT_FIRST_INSTANCE
                            | wgpu::Features::TEXTURE_COMPRESSION_BC
                            | wgpu::Features::MULTI_DRAW_INDIRECT_COUNT)),
                required_limits: wgpu::Limits {
                    max_binding_array_elements_per_shader_stage: adapter
                        .limits()
                        .max_binding_array_elements_per_shader_stage,
                    ..wgpu::Limits::default()
                },
                ..Default::default()
            })
            .await
            .context("TREOVL: Failed to create WGPU logical device and queue.")?;

        let pipelines = create_pipelines(&device, &queue)?;
        let cortao = cortao::Cortao::new(&device, &queue).expect("CORTAO compute pipelines");
        let ao_temporal = ao_temporal::AoTemporal::new(&device).expect("Temporal AO pipeline");

        let point_shadow =
            point_shadow::PointShadow::new(&device, &pipelines).expect("point shadow pipeline");
        let ssr = ssr::Ssr::new(&device, &queue).expect("SSSR compute pipelines");
        let bindless = BindlessTextures::new(
            pipelines.bindless_capacity,
            &pipelines.fallback_diffuse_view,
            &pipelines.fallback_normal_view,
            &pipelines.fallback_mask_view,
        );
        let multi_draw = device
            .features()
            .contains(wgpu::Features::INDIRECT_FIRST_INSTANCE);
        let compaction = device
            .features()
            .contains(wgpu::Features::MULTI_DRAW_INDIRECT_COUNT);
        Ok(Self {
            device,
            queue,
            pipelines,
            cortao,
            cortao_frame: None,
            ao_temporal,
            ao_temporal_frame: None,
            ssr,
            ssr_frame: None,
            hdri_texture: None,
            hdri_view: None,
            env_is_cube: false,
            point_shadow: Some(point_shadow),
            last_shadow_uniform: None,
            targets_manager: RenderTargetManager::new(),
            last_frame_time: Instant::now(),
            last_pixel_buffer: None,
            grid_buffer: None,
            gizmo_buffer: None,
            particle_buffer: None,
            particle_count: 0,
            particle_epoch: 0,
            submesh_buffers: Vec::new(),
            batch_vertex_buffer: None,
            batch_index_buffer: None,
            batch_vertex_capacity: 0,
            batch_index_capacity: 0,
            instance_buffer: None,
            instance_capacity: 0,
            indirect_buffer: None,
            indirect_capacity: 0,
            hiz_texture: None,
            hiz_views: Vec::new(),
            hiz_size: (0, 0),
            occlusion_boxes: None,
            occlusion_boxes_capacity: 0,
            occlusion_params: None,
            vb_raster_dims: None,
            vb_terrain_debug: None,
            vb_terrain_debug_logged: false,
            vb_probe: None,
            vb_probe_tick: 0,
            hybrid_threshold: 4.0,
            id_position_buffer: None,
            id_position_capacity: 0,
            id_texture: None,
            id_view: None,
            id_size: (0, 0),
            id_draw_buffer: None,
            id_draw_capacity: 0,
            id_starts_buffer: None,
            id_starts_capacity: 0,
            oit_accum: None,
            oit_accum_view: None,
            oit_reveal: None,
            oit_reveal_view: None,
            oit_dummy_view: None,
            oit_size: (0, 0),
            compacted_args: None,
            compaction_counts: None,
            compaction_params: None,
            compaction,
            multi_draw,
            texture_cache: HashMap::new(),
            bindless,
            terrain_output: None,
            terrain_bind_group: None,
            terrain_lightmap_bind_group: None,
            terrain_lightmap_view: None,
            terrain_atlas_view: None,
            terrain_tile_debug_buffer: None,
            terrain_bake_cache: None,
            terrain_bake_uv: [1.0, 1.0, 0.0, 0.0],
            terrain_bake_extra: [0.0, 0.0, 0.55, 0.0],
            terrain_epoch: 0,
            last_render_key: None,
            last_direct_key: None,
            submesh_upload_key: None,
            draw_call_cache: Vec::new(),
            last_stats: RenderStats::default(),
            view_proj: glam::Mat4::IDENTITY,
            direct_depth: None,
            direct_normal: None,
            direct_ssr_color: None,
            ssr_source_debug: None,
        })
    }
}
