//! Recording the render pass. Two paths share the same pass:
//! - `record_and_readback` (reference path, returns CPU pixels);
//! - `render_to_view` (direct GPU path, no readback).

use std::iter;

use super::texture::RgbaBuffer;
use anyhow::{Context, Result};

use super::frame::FrameSetup;
use super::targets::STAGING_BUFFER_COUNT;
use super::{PreparedDrawCall, WgpuRenderer};

impl WgpuRenderer {
    /// Records the complete scene pass into arbitrary color/depth views.
    #[allow(clippy::too_many_arguments)]
    fn record_pass(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        color_view: &wgpu::TextureView,
        normal_view: &wgpu::TextureView,
        depth_view: &wgpu::TextureView,
        mesh_color_view: Option<&wgpu::TextureView>,
        setup: &FrameSetup,
        draw_calls: &[PreparedDrawCall],
    ) {
        let show_wire = setup.show_wire;
        let total_line_count = setup.total_line_count;
        let grid_count = setup.grid_count;
        let skeleton_count = setup.skeleton_count;
        let gizmo_count = setup.gizmo_count;

        // 1. Key-light depth passes -> near + far cascade shadow maps.
        let mut shadow_encoder =
            self.device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("Shadow Map Encoder"),
                });
        let cascades = [
            (
                &self.pipelines.shadow_view,
                &self.pipelines.shadow_scene_bind_group,
            ),
            (
                &self.pipelines.shadow_far_view,
                &self.pipelines.shadow_far_scene_bind_group,
            ),
        ];
        for (index, (view, bind_group)) in cascades.iter().enumerate() {
            if draw_calls.is_empty() {
                continue;
            }
            let mut shadow_pass = shadow_encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some(if index == 0 {
                    "Shadow Map Near Pass"
                } else {
                    "Shadow Map Far Pass"
                }),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            shadow_pass.set_pipeline(&self.pipelines.shadow_pipeline);
            shadow_pass.set_bind_group(0, *bind_group, &[]);
            let vb = self
                .batch_vertex_buffer
                .as_ref()
                .expect("batched vertex buffer");
            let ib = self
                .batch_index_buffer
                .as_ref()
                .expect("batched index buffer");
            shadow_pass.set_vertex_buffer(0, vb.slice(..));
            shadow_pass.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint32);
            if let Some(instances) = self.instance_buffer.as_ref() {
                shadow_pass.set_vertex_buffer(1, instances.slice(..));
            }
            for dc in draw_calls.iter().filter(|dc| dc.visible && !dc.blend) {
                shadow_pass.draw_indexed(
                    dc.index_offset..(dc.index_offset + dc.index_count),
                    // Indices already carry the batch vertex offset in
                    // upload_submeshes; passing it as baseVertex too would
                    // shift every part after the first twice.
                    0,
                    dc.instance..dc.instance + 1,
                );
            }
        }
        self.queue.submit(iter::once(shadow_encoder.finish()));

        // Multi-draw prototype: sort the visible opaque draws by pipeline and
        // material and write their indirect arguments once.
        let mut opaque: Vec<&super::PreparedDrawCall> = draw_calls
            .iter()
            .filter(|dc| dc.visible && !dc.blend)
            .collect();
        opaque.sort_by_key(|dc| (dc.group_kind, dc.material, dc.instance));
        let surface_wire = setup.surface_wire;
        if self.multi_draw && !opaque.is_empty() && (!show_wire || surface_wire) {
            let args: Vec<u32> = opaque
                .iter()
                .flat_map(|dc| [dc.index_count, 1, dc.index_offset, 0, dc.instance])
                .collect();
            if args.len() > self.indirect_capacity {
                let capacity = args.len().next_power_of_two();
                self.indirect_buffer = Some(self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("Indirect Draw Args"),
                    size: (capacity * std::mem::size_of::<u32>()) as u64,
                    usage: wgpu::BufferUsages::INDIRECT | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                }));
                self.indirect_capacity = capacity;
            }
            self.queue.write_buffer(
                self.indirect_buffer.as_ref().expect("indirect args"),
                0,
                bytemuck::cast_slice(&args),
            );
        }

        let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Main Render Pass"),
            color_attachments: &[
                Some(wgpu::RenderPassColorAttachment {
                    view: color_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: setup.background[0] as f64,
                            g: setup.background[1] as f64,
                            b: setup.background[2] as f64,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                }),
                Some(wgpu::RenderPassColorAttachment {
                    view: normal_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.5,
                            g: 0.5,
                            b: 1.0,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                }),
                Some(wgpu::RenderPassColorAttachment {
                    view: mesh_color_view.unwrap_or(color_view),
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                }),
            ],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: depth_view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });

        // Sky dome of the environment preset, behind everything.
        if setup.sky_enabled {
            render_pass.set_pipeline(&self.pipelines.sky_pipeline);
            render_pass.set_bind_group(0, &self.pipelines.scene_bind_group, &[]);
            render_pass.draw(0..3, 0..1);
        }

        if (!show_wire || surface_wire) && !draw_calls.is_empty() {
            let vb = self
                .batch_vertex_buffer
                .as_ref()
                .expect("batched vertex buffer");
            let ib = self
                .batch_index_buffer
                .as_ref()
                .expect("batched index buffer");
            render_pass.set_vertex_buffer(0, vb.slice(..));
            render_pass.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint32);
            if let Some(instances) = self.instance_buffer.as_ref() {
                render_pass.set_vertex_buffer(1, instances.slice(..));
            }
            if self.multi_draw && !opaque.is_empty() {
                // One multi-draw per run of draws sharing pipeline and
                // material: the state changes once per batch.
                let mut start = 0usize;
                while start < opaque.len() {
                    let first = opaque[start];
                    let mut end = start + 1;
                    while end < opaque.len()
                        && opaque[end].group_kind == first.group_kind
                        && opaque[end].material == first.material
                    {
                        end += 1;
                    }
                    self.bind_opaque_state(&mut render_pass, first);
                    render_pass.multi_draw_indexed_indirect(
                        self.indirect_buffer.as_ref().expect("indirect args"),
                        (start * 5 * std::mem::size_of::<u32>()) as u64,
                        (end - start) as u32,
                    );
                    start = end;
                }
            } else {
                for dc in draw_calls.iter().filter(|dc| dc.visible && !dc.blend) {
                    self.bind_opaque_state(&mut render_pass, dc);
                    render_pass.draw_indexed(
                        dc.index_offset..(dc.index_offset + dc.index_count),
                        0,
                        dc.instance..dc.instance + 1,
                    );
                }
            }
        }
        // Translucent level parts (water) after the opaque geometry: blended,
        // no depth write, so they are not part of the shadow or pick passes.
        if draw_calls.iter().any(|dc| dc.blend && dc.textured) {
            let vb = self
                .batch_vertex_buffer
                .as_ref()
                .expect("batched vertex buffer");
            let ib = self
                .batch_index_buffer
                .as_ref()
                .expect("batched index buffer");
            render_pass.set_vertex_buffer(0, vb.slice(..));
            render_pass.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint32);
            if let Some(instances) = self.instance_buffer.as_ref() {
                render_pass.set_vertex_buffer(1, instances.slice(..));
            }
            for dc in draw_calls
                .iter()
                .filter(|dc| dc.visible && dc.blend && dc.textured)
            {
                if dc.water {
                    render_pass.set_pipeline(&self.pipelines.water_pipeline);
                } else {
                    render_pass.set_pipeline(&self.pipelines.mesh_blend_pipeline);
                }
                render_pass.set_bind_group(0, &self.pipelines.scene_bind_group, &[]);
                render_pass.set_bind_group(2, &self.pipelines.shadow_bind_group, &[]);
                render_pass.set_bind_group(1, &dc.bind_group, &[]);
                render_pass.draw_indexed(
                    dc.index_offset..(dc.index_offset + dc.index_count),
                    0,
                    dc.instance..dc.instance + 1,
                );
            }
        }

        if show_wire || surface_wire {
            if surface_wire {
                render_pass.set_pipeline(&self.pipelines.surface_wire_pipeline);
            } else {
                render_pass.set_pipeline(&self.pipelines.grid_pipeline);
            }
            render_pass.set_bind_group(0, &self.pipelines.scene_bind_group, &[]);
            for dc in draw_calls.iter().filter(|dc| dc.visible) {
                let buf = &self.submesh_buffers[dc.submesh_idx];
                if let Some(ref w_buf) = buf.wire_buffer {
                    render_pass.set_vertex_buffer(0, w_buf.slice(..));
                    render_pass.draw(0..dc.wire_count, 0..1);
                }
            }
        }

        if setup.show_grid {
            // Screen-space infinite grid: one fullscreen triangle, no vertex
            // buffer. The fragment shader reconstructs the y=0 plane
            // intersection from inv_view_proj and writes frag_depth so solid
            // geometry still occludes it.
            render_pass.set_bind_group(0, &self.pipelines.scene_bind_group, &[]);
            render_pass.set_pipeline(&self.pipelines.grid_fullscreen_pipeline);
            render_pass.draw(0..3, 0..1);
        }
        if total_line_count > 0
            && let Some((ref g_buf, _)) = self.grid_buffer
        {
            render_pass.set_bind_group(0, &self.pipelines.scene_bind_group, &[]);
            if skeleton_count > 0 {
                render_pass.set_vertex_buffer(0, g_buf.slice(..));
                if setup.show_xray {
                    render_pass.set_pipeline(&self.pipelines.skeleton_xray_pipeline);
                } else {
                    render_pass.set_pipeline(&self.pipelines.skeleton_depth_pipeline);
                }
                render_pass.draw(grid_count..(grid_count + skeleton_count), 0..1);
            }
        }

        if gizmo_count > 0
            && let Some((ref gz_buf, _)) = self.gizmo_buffer
        {
            render_pass.set_pipeline(&self.pipelines.gizmo_pipeline);
            render_pass.set_vertex_buffer(0, gz_buf.slice(..));
            render_pass.draw(0..gizmo_count, 0..1);
        }

        if self.particle_count > 0
            && let Some((ref particle_buf, _)) = self.particle_buffer
        {
            render_pass.set_pipeline(&self.pipelines.particle_pipeline);
            render_pass.set_bind_group(0, &self.pipelines.scene_bind_group, &[]);
            render_pass.set_vertex_buffer(0, particle_buf.slice(..));
            render_pass.draw(0..(self.particle_count as u32 * 6), 0..1);
        }
    }

    /// Records the pass, submits it and maps the resulting pixels back (reference path).
    pub(super) fn record_and_readback(
        &mut self,
        setup: &FrameSetup,
        draw_calls: &[PreparedDrawCall],
        width: u32,
        height: u32,
    ) -> Result<RgbaBuffer> {
        self.pipelines
            .resize_prev_depth(&self.device, width, height, false);
        let (
            render_texture,
            render_view,
            normal_view,
            depth_view,
            depth_texture,
            staging_buffer,
            padded_stride,
            unpadded_stride,
        ) = {
            let targets = self
                .targets_manager
                .get_or_create(&self.device, width, height);
            let idx = targets.current_staging_idx;
            targets.current_staging_idx = (idx + 1) % STAGING_BUFFER_COUNT;
            (
                targets.render_texture.clone(),
                targets.render_view.clone(),
                targets.normal_view.clone(),
                targets.depth_view.clone(),
                targets.depth_texture.clone(),
                targets.staging_buffers[idx].clone(),
                targets.padded_bytes_per_row,
                targets.unpadded_bytes_per_row,
            )
        };

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Main Render Encoder"),
            });
        self.record_pass(
            &mut encoder,
            &render_view,
            &normal_view,
            &depth_view,
            None,
            setup,
            draw_calls,
        );
        // Keep the just-rendered depth for the next frame's screen-space AO.
        encoder.copy_texture_to_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &depth_texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyTextureInfo {
                texture: &self.pipelines.prev_depth_texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::Extent3d {
                width: depth_texture.width(),
                height: depth_texture.height(),
                depth_or_array_layers: 1,
            },
        );
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &render_texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &staging_buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded_stride),
                    rows_per_image: Some(height),
                },
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );

        self.dispatch_cortao(&depth_view, &normal_view);
        let submission_index = self.queue.submit(iter::once(encoder.finish()));
        let active_buffer = &staging_buffer;
        let buffer_slice = active_buffer.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        buffer_slice.map_async(wgpu::MapMode::Read, move |res| {
            let _ = tx.send(res);
        });
        self.device
            .poll(wgpu::PollType::Wait {
                submission_index: Some(submission_index),
                timeout: None,
            })
            .context("WGPU device poll failed during frame rendering")?;
        rx.recv()
            .context("WGPU map channel closed unexpectedly")?
            .context("WGPU staging buffer mapping failed")?;

        let data = buffer_slice
            .get_mapped_range()
            .context("TREOVL: Failed to get mapped memory range from WGPU staging buffer")?;
        let mut pixel_buffer = RgbaBuffer::new(width, height);
        let dst = pixel_buffer.data.as_mut_slice();
        let padded_stride = padded_stride as usize;
        let unpadded_stride = unpadded_stride as usize;
        for y in 0..height as usize {
            let src_start = y * padded_stride;
            let dst_start = y * unpadded_stride;
            dst[dst_start..dst_start + unpadded_stride]
                .copy_from_slice(&data[src_start..src_start + unpadded_stride]);
        }
        drop(data);
        active_buffer.unmap();
        Ok(pixel_buffer)
    }

    /// Renders straight into a caller-owned texture view. No staging buffer,
    /// no `map_async`, no `device.poll` — this is the fast GUI viewport path.
    /// Binds the pipeline and bind groups of one opaque draw.
    fn bind_opaque_state(&self, pass: &mut wgpu::RenderPass<'_>, dc: &super::PreparedDrawCall) {
        pass.set_bind_group(0, &self.pipelines.scene_bind_group, &[]);
        if dc.terrain && dc.textured {
            pass.set_pipeline(&self.pipelines.terrain_pipeline);
            pass.set_bind_group(2, &self.pipelines.shadow_bind_group, &[]);
            pass.set_bind_group(
                3,
                self.terrain_lightmap_bind_group
                    .as_ref()
                    .unwrap_or(&self.pipelines.default_terrain_lightmap_bind_group),
                &[],
            );
            pass.set_bind_group(
                1,
                self.terrain_bind_group.as_ref().unwrap_or(&dc.bind_group),
                &[],
            );
        } else if dc.textured {
            pass.set_pipeline(&self.pipelines.mesh_pipeline);
            pass.set_bind_group(2, &self.pipelines.shadow_bind_group, &[]);
            pass.set_bind_group(1, &dc.bind_group, &[]);
        } else {
            // Flat pipeline declares only group(0); no neutral 1x1 textures
            // are bound for untextured level parts.
            pass.set_pipeline(&self.pipelines.mesh_flat_pipeline);
        }
    }

    pub(super) fn record_to_view(
        &mut self,
        setup: &FrameSetup,
        draw_calls: &[PreparedDrawCall],
        width: u32,
        height: u32,
        target_view: &wgpu::TextureView,
    ) {
        self.pipelines
            .resize_prev_depth(&self.device, width, height, false);
        let needs_depth = self
            .direct_depth
            .as_ref()
            .is_none_or(|t| t.width() != width || t.height() != height);
        if needs_depth {
            self.direct_depth = Some(self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("Direct Path Depth"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Depth32Float,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            }));
            self.direct_normal = Some(self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("Direct Path Normal"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            }));
            self.direct_ssr_color = Some(self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("Direct Path SSR Color"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            }));
            self.ssr_source_debug = Some(self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("SSR Source Debug Copy"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            }));
        }
        let mesh_color_view = self
            .direct_ssr_color
            .as_ref()
            .expect("direct SSR color texture")
            .create_view(&Default::default());
        let normal_view = self
            .direct_normal
            .as_ref()
            .expect("direct normal texture")
            .create_view(&Default::default());
        let depth_view = self
            .direct_depth
            .as_ref()
            .expect("direct depth texture")
            .create_view(&Default::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Direct Render Encoder"),
            });
        self.record_pass(
            &mut encoder,
            target_view,
            &normal_view,
            &depth_view,
            Some(&mesh_color_view),
            setup,
            draw_calls,
        );
        // Point cube-shadow dispatch is temporarily disabled: rendering the
        // shadow cube after the main render pass but before submitting it
        // conflicts with the scene bind group sampling the same texture
        // (`Point Light Cube Shadow` used as RESOURCE + DEPTH_STENCIL_WRITE).
        // Point lights still work; cube shadows are skipped to keep the frame
        // submission valid.
        // Snapshot the mesh-only SSR source for the debug binding. The live
        // texture cannot be bound as a resource while it is a color target.
        encoder.copy_texture_to_texture(
            wgpu::TexelCopyTextureInfo {
                texture: self.direct_ssr_color.as_ref().expect("direct SSR color"),
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyTextureInfo {
                texture: self.ssr_source_debug.as_ref().expect("SSR source debug"),
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        // Keep the just-rendered depth for the next frame's screen-space AO.
        encoder.copy_texture_to_texture(
            wgpu::TexelCopyTextureInfo {
                texture: self.direct_depth.as_ref().expect("direct depth texture"),
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyTextureInfo {
                texture: &self.pipelines.prev_depth_texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::Extent3d {
                width: self
                    .direct_depth
                    .as_ref()
                    .expect("direct depth texture")
                    .width(),
                height: self
                    .direct_depth
                    .as_ref()
                    .expect("direct depth texture")
                    .height(),
                depth_or_array_layers: 1,
            },
        );
        self.dispatch_cortao(&depth_view, &normal_view);
        self.queue.submit(iter::once(encoder.finish()));

        // FFX SSSR consumes the just-rendered color/depth/normal and produces
        // a reflection texture sampled by the mesh shader on the next frame.
        if let Some(frame) = self.ssr_frame.clone() {
            self.ssr.dispatch(
                &self.device,
                &self.queue,
                &depth_view,
                &normal_view,
                &mesh_color_view,
                &frame,
            );
            if let Some(view) = self.ssr.reflection_view().cloned() {
                self.pipelines.set_reflection_view(&self.device, view);
            }
            let debug_view = self
                .ssr_source_debug
                .as_ref()
                .expect("SSR source debug")
                .create_view(&Default::default());
            self.pipelines.set_ssr_source_view(&self.device, debug_view);
        }
    }

    /// Run the three CORTAO compute passes using the frame we just rendered.
    /// Its result is consumed by the mesh shader on the next frame.
    fn dispatch_cortao(&mut self, depth_view: &wgpu::TextureView, normal_view: &wgpu::TextureView) {
        let Some(frame) = self.cortao_frame.clone() else {
            return;
        };
        self.cortao
            .dispatch(&self.device, &self.queue, depth_view, normal_view, &frame);
        // `ao_view()` is None until CORTAO allocates its targets on the first
        // dispatch, so binding it only in WgpuRenderer::new() leaves the mesh
        // shader sampling the black placeholder forever.
        let Some(current) = self.cortao.ao_view() else {
            return;
        };
        if let Some(tframe) = self.ao_temporal_frame.clone() {
            self.ao_temporal
                .dispatch(&self.device, &self.queue, &current, depth_view, &tframe);
        }
        if let Some(view) = self.ao_temporal.ao_view().cloned() {
            self.pipelines.set_ao_view(&self.device, view);
        }
    }
}
