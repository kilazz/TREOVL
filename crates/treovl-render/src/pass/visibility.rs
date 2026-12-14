use super::*;

impl WgpuRenderer {
    /// Builds the Hi-Z pyramid of `depth_view` and zeroes the indirect args of
    /// the draws in `opaque` that lie fully behind it.
    pub(super) fn occlude_indirect(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        depth_view: &wgpu::TextureView,
        opaque: &[&super::PreparedDrawCall],
        width: u32,
        height: u32,
    ) {
        // Level 0 is half resolution: each texel covers 2x2 pixels.
        let base = (width.div_ceil(2).max(1), height.div_ceil(2).max(1));
        let levels = ((base.0.max(base.1) as f32).log2().floor() as u32 + 1).min(12);

        if self.hiz_size != base {
            let texture = self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("Hi-Z Pyramid"),
                size: wgpu::Extent3d {
                    width: base.0,
                    height: base.1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: levels,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::R32Float,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::STORAGE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            self.hiz_views = (0..levels)
                .map(|level| {
                    texture.create_view(&wgpu::TextureViewDescriptor {
                        base_mip_level: level,
                        mip_level_count: Some(1),
                        ..Default::default()
                    })
                })
                .collect();
            self.hiz_texture = Some(texture);
            self.hiz_size = base;
        }

        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("Hi-Z Build"),
                timestamp_writes: None,
            });
            let build0 = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Hi-Z Build Bind Group"),
                layout: &self.pipelines.hiz_build0_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(depth_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&self.hiz_views[0]),
                    },
                ],
            });
            pass.set_pipeline(&self.pipelines.hiz_build0_pipeline);
            pass.set_bind_group(0, &build0, &[]);
            pass.dispatch_workgroups(base.0.div_ceil(8), base.1.div_ceil(8), 1);
            pass.set_pipeline(&self.pipelines.hiz_downsample_pipeline);
            for level in 1..levels as usize {
                let size = ((base.0 >> level).max(1), (base.1 >> level).max(1));
                let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("Hi-Z Downsample Bind Group"),
                    layout: &self.pipelines.hiz_downsample_layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(
                                &self.hiz_views[level - 1],
                            ),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::TextureView(&self.hiz_views[level]),
                        },
                    ],
                });
                pass.set_bind_group(0, &bind, &[]);
                pass.dispatch_workgroups(size.0.div_ceil(8), size.1.div_ceil(8), 1);
            }
        }

        // One AABB per draw, in the same order as the indirect arguments.
        let boxes: Vec<[f32; 8]> = opaque
            .iter()
            .map(|dc| {
                [
                    dc.bounds_min[0],
                    dc.bounds_min[1],
                    dc.bounds_min[2],
                    if dc.cullable { 1.0 } else { 0.0 },
                    dc.bounds_max[0],
                    dc.bounds_max[1],
                    dc.bounds_max[2],
                    // Pipeline kind, read back by the compaction pass.
                    f32::from_bits(u32::from(dc.group_kind)),
                ]
            })
            .collect();
        let draws = boxes.len();
        if self.occlusion_boxes_capacity < draws {
            let capacity = draws.next_power_of_two();
            self.occlusion_boxes = Some(self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Occlusion AABB Buffer"),
                size: (capacity * 8 * std::mem::size_of::<f32>()) as u64,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
            self.occlusion_boxes_capacity = capacity;
        }
        self.queue.write_buffer(
            self.occlusion_boxes.as_ref().expect("occlusion boxes"),
            0,
            bytemuck::cast_slice(&boxes),
        );

        // 64 bytes of view-projection + the Hi-Z metadata.
        let mut params = [0u8; 80];
        params[..64].copy_from_slice(bytemuck::cast_slice(&self.view_proj.to_cols_array()));
        params[64..68].copy_from_slice(&(draws as u32).to_le_bytes());
        params[68..72].copy_from_slice(&base.0.to_le_bytes());
        params[72..76].copy_from_slice(&base.1.to_le_bytes());
        params[76..80].copy_from_slice(&levels.to_le_bytes());
        if self.occlusion_params.is_none() {
            self.occlusion_params = Some(self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Occlusion Params"),
                size: 80,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
        }
        self.queue.write_buffer(
            self.occlusion_params.as_ref().expect("occlusion params"),
            0,
            &params,
        );

        // Compaction regions: one per pipeline kind, sized by this frame's
        // opaque draws. The counters are zeroed on the CPU before the
        // dispatch, so the GPU owns the final counts.
        if self.compaction {
            let capacity = draws.max(1);
            let args_size = (3 * capacity * 5 * std::mem::size_of::<u32>()) as u64;
            if self
                .compacted_args
                .as_ref()
                .is_none_or(|buffer| buffer.size() < args_size)
            {
                self.compacted_args = Some(self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("Compacted Indirect Args"),
                    size: args_size,
                    usage: wgpu::BufferUsages::INDIRECT
                        | wgpu::BufferUsages::STORAGE
                        | wgpu::BufferUsages::COPY_SRC,
                    mapped_at_creation: false,
                }));
            }
            if self.compaction_counts.is_none() {
                self.compaction_counts = Some(self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("Compaction Counts"),
                    size: 16,
                    usage: wgpu::BufferUsages::STORAGE
                        | wgpu::BufferUsages::INDIRECT
                        | wgpu::BufferUsages::COPY_DST
                        | wgpu::BufferUsages::COPY_SRC,
                    mapped_at_creation: false,
                }));
            }
            if self.compaction_params.is_none() {
                self.compaction_params = Some(self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("Compaction Params"),
                    size: 16,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                }));
            }
            self.queue.write_buffer(
                self.compaction_counts.as_ref().expect("counts"),
                0,
                &[0u8; 16],
            );
            let info = [draws as u32, capacity as u32, 0, 0];
            self.queue.write_buffer(
                self.compaction_params.as_ref().expect("compaction params"),
                0,
                bytemuck::cast_slice(&info),
            );
        }

        let full_hiz_view = self
            .hiz_texture
            .as_ref()
            .expect("Hi-Z texture")
            .create_view(&wgpu::TextureViewDescriptor::default());
        let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Occlusion Test Bind Group"),
            layout: &self.pipelines.occlusion_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self
                        .occlusion_params
                        .as_ref()
                        .expect("occlusion params")
                        .as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: self
                        .occlusion_boxes
                        .as_ref()
                        .expect("occlusion boxes")
                        .as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: self
                        .indirect_buffer
                        .as_ref()
                        .expect("indirect args")
                        .as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&full_hiz_view),
                },
            ],
        });
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("Occlusion Test"),
            timestamp_writes: None,
        });
        pass.set_pipeline(&self.pipelines.occlusion_pipeline);
        pass.set_bind_group(0, &bind, &[]);
        pass.dispatch_workgroups((draws as u32).div_ceil(64), 1, 1);
        if self.compaction {
            let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Compaction Bind Group"),
                layout: &self.pipelines.compaction_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: self
                            .compaction_params
                            .as_ref()
                            .expect("compaction params")
                            .as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: self
                            .indirect_buffer
                            .as_ref()
                            .expect("indirect args")
                            .as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: self
                            .compacted_args
                            .as_ref()
                            .expect("compacted args")
                            .as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: self
                            .compaction_counts
                            .as_ref()
                            .expect("counts")
                            .as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 4,
                        resource: self
                            .occlusion_boxes
                            .as_ref()
                            .expect("boxes")
                            .as_entire_binding(),
                    },
                ],
            });
            pass.set_pipeline(&self.pipelines.compaction_pipeline);
            pass.set_bind_group(0, &bind, &[]);
            pass.dispatch_workgroups((draws as u32).div_ceil(64), 1, 1);
        }
    }

    /// Screen area of a draw's bounds divided by its triangle count: the
    /// average triangle size in pixels, used by the hybrid rasterizer split.
    fn average_triangle_pixels(&self, dc: &PreparedDrawCall, width: u32, height: u32) -> f32 {
        let mut min = glam::Vec2::splat(f32::INFINITY);
        let mut max = glam::Vec2::splat(f32::NEG_INFINITY);
        for x in [dc.bounds_min[0], dc.bounds_max[0]] {
            for y in [dc.bounds_min[1], dc.bounds_max[1]] {
                for z in [dc.bounds_min[2], dc.bounds_max[2]] {
                    let clip = self.view_proj * glam::Vec4::new(x, y, z, 1.0);
                    if clip.w <= 1e-5 {
                        // Crossing the near plane: let the hardware clip it.
                        return f32::INFINITY;
                    }
                    let ndc = clip.truncate() / clip.w;
                    let screen = glam::Vec2::new(
                        (ndc.x * 0.5 + 0.5) * width as f32,
                        (0.5 - ndc.y * 0.5) * height as f32,
                    );
                    min = min.min(screen);
                    max = max.max(screen);
                }
            }
        }
        let extent = (max - min).max(glam::Vec2::ZERO);
        let triangles = (dc.index_count / 3).max(1) as f32;
        extent.x * extent.y / triangles
    }

    /// Rasterizes the (instance, triangle) ID buffer for the opaque draws and
    /// returns the bind groups of the resolve passes: the ID/vertex data and
    /// the bindless material arrays.
    pub(super) fn record_visibility_id(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        depth_view: &wgpu::TextureView,
        draw_calls: &[PreparedDrawCall],
        width: u32,
        height: u32,
    ) -> Option<(wgpu::BindGroup, wgpu::BindGroup)> {
        let positions = self.id_position_buffer.as_ref()?;
        let candidates: Vec<&PreparedDrawCall> = draw_calls
            .iter()
            .filter(|dc| dc.visible && !dc.blend && !dc.water && dc.textured && dc.material == 0)
            .collect();
        if candidates.is_empty() {
            return None;
        }
        if self.id_size != (width, height) {
            let texture = self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("Visibility ID Buffer"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rg32Uint,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::STORAGE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            self.id_view = Some(texture.create_view(&wgpu::TextureViewDescriptor::default()));
            self.id_texture = Some(texture);
            self.id_size = (width, height);
        }

        // Per-instance material table: x material slot, y cutout | handled<<1,
        // z terrain flag.
        let entries = draw_calls
            .iter()
            .map(|dc| dc.instance as usize)
            .max()
            .unwrap_or(0)
            + 1;
        if entries > self.id_draw_capacity {
            let capacity = entries.next_power_of_two();
            self.id_draw_buffer = Some(self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Visibility Draw Table"),
                size: (capacity * std::mem::size_of::<[u32; 4]>()) as u64,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
            self.id_draw_capacity = capacity;
        }
        // Hybrid split: large triangles rasterize faster on the hardware, tiny
        // ones avoid its 2x2 helper lanes in the compute path.
        let mut hardware: Vec<&PreparedDrawCall> = Vec::new();
        let mut table = vec![[0u32; 4]; entries];
        for dc in draw_calls {
            let handled = dc.visible && !dc.blend && !dc.water && dc.textured && dc.material == 0;
            let compute =
                handled && self.average_triangle_pixels(dc, width, height) <= self.hybrid_threshold;
            if handled && !compute {
                hardware.push(dc);
            }
            table[dc.instance as usize] = [
                dc.material_slot,
                u32::from(dc.cutout) | (u32::from(handled) << 1) | (u32::from(compute) << 2),
                u32::from(dc.terrain),
                0,
            ];
        }

        self.queue.write_buffer(
            self.id_draw_buffer.as_ref().expect("draw table"),
            0,
            bytemuck::cast_slice(&table),
        );

        // Sorted (first triangle, instance) for the rasterizer's search.
        // The compute rasterizer binary-searches this list, so the order is a
        // correctness requirement, not a nicety.
        let mut starts: Vec<[u32; 2]> = draw_calls
            .iter()
            .filter(|dc| dc.index_count > 0)
            .map(|dc| [dc.index_offset / 3, dc.instance])
            .collect();
        starts.sort_unstable_by_key(|entry| entry[0]);
        if starts.len() > self.id_starts_capacity {
            let capacity = starts.len().next_power_of_two();
            self.id_starts_buffer = Some(self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Visibility Starts"),
                size: (capacity * std::mem::size_of::<[u32; 2]>()) as u64,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
            self.id_starts_capacity = capacity;
        }
        self.queue.write_buffer(
            self.id_starts_buffer.as_ref().expect("starts"),
            0,
            bytemuck::cast_slice(&starts),
        );

        // One workgroup per triangle of the whole batch; draws that are not
        // handled here are skipped by their flag.
        let triangle_count = draw_calls
            .iter()
            .map(|dc| dc.index_offset + dc.index_count)
            .max()
            .unwrap_or(0)
            / 3;
        let dims = [width, height, triangle_count, starts.len() as u32];
        if self.vb_raster_dims.is_none() {
            self.vb_raster_dims = Some(self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Visibility Raster Dims"),
                size: 16,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
        }
        self.queue.write_buffer(
            self.vb_raster_dims.as_ref().expect("raster dims"),
            0,
            bytemuck::cast_slice(&dims),
        );

        // Clear last frame's IDs: zero means "empty", IDs are biased by one.
        {
            let _clear = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Visibility ID Clear"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: self.id_view.as_ref().expect("ID view"),
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
        }

        if !hardware.is_empty() {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Visibility ID Hardware Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: self.id_view.as_ref().expect("ID view"),
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.pipelines.id_pipeline);
            pass.set_bind_group(0, &self.pipelines.scene_bind_group, &[]);
            pass.set_vertex_buffer(0, positions.slice(..));
            if let Some(instances) = self.instance_buffer.as_ref() {
                pass.set_vertex_buffer(1, instances.slice(..));
            }
            for dc in &hardware {
                pass.draw(
                    dc.index_offset..(dc.index_offset + dc.index_count),
                    dc.instance..dc.instance + 1,
                );
            }
        }

        {
            let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Visibility Raster Bind Group"),
                layout: &self.pipelines.vb_raster_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: positions.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: self
                            .instance_buffer
                            .as_ref()
                            .expect("instance buffer")
                            .as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: self
                            .id_draw_buffer
                            .as_ref()
                            .expect("draw table")
                            .as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::TextureView(depth_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 4,
                        resource: wgpu::BindingResource::TextureView(
                            self.id_view.as_ref().expect("ID view"),
                        ),
                    },
                    wgpu::BindGroupEntry {
                        binding: 5,
                        resource: self
                            .vb_raster_dims
                            .as_ref()
                            .expect("raster dims")
                            .as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 6,
                        resource: self
                            .id_starts_buffer
                            .as_ref()
                            .expect("starts")
                            .as_entire_binding(),
                    },
                ],
            });
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("Visibility Raster"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.pipelines.vb_raster_pipeline);
            pass.set_bind_group(0, &self.pipelines.scene_bind_group, &[]);
            pass.set_bind_group(1, &bind, &[]);
            pass.dispatch_workgroups(
                triangle_count.min(65_535),
                triangle_count.div_ceil(65_535),
                1,
            );
        }

        if self.vb_terrain_debug.is_none() {
            self.vb_terrain_debug = Some(self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("VB Terrain Debug"),
                // Thirty-two u32 probe values.
                size: 128,
                usage: wgpu::BufferUsages::STORAGE
                    | wgpu::BufferUsages::COPY_SRC
                    | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
        }
        // The probe lock is reset every frame.
        self.queue.write_buffer(
            self.vb_terrain_debug.as_ref().expect("terrain debug"),
            0,
            &[0u8; 128],
        );
        let resolve = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Visibility Resolve Bind Group"),
            layout: &self.pipelines.vb_resolve_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(
                        self.id_view.as_ref().expect("ID view"),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: self
                        .batch_vertex_buffer
                        .as_ref()
                        .expect("batched vertex buffer")
                        .as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: self
                        .batch_index_buffer
                        .as_ref()
                        .expect("batched index buffer")
                        .as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: self
                        .id_draw_buffer
                        .as_ref()
                        .expect("draw table")
                        .as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: self
                        .instance_buffer
                        .as_ref()
                        .expect("instance buffer")
                        .as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: self
                        .vb_terrain_debug
                        .as_ref()
                        .expect("terrain debug")
                        .as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 6,
                    resource: positions.as_entire_binding(),
                },
            ],
        });
        let device = &self.device;
        let layout = &self.pipelines.bindless_texture_bind_group_layout;
        let sampler = &self.pipelines.default_sampler;
        let bindless = self.bindless.bind_group(device, layout, sampler).clone();
        Some((resolve, bindless))
    }
}
