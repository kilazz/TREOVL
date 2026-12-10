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
        width: u32,
        height: u32,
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
        // Every visible opaque draw uses the same shadow pipeline, so the
        // whole cascade is one multi-draw when the device supports it.
        let shadow_draws: Vec<&super::PreparedDrawCall> = draw_calls
            .iter()
            .filter(|dc| dc.visible && !dc.blend)
            .collect();
        let shadow_indirect = if self.multi_draw && !shadow_draws.is_empty() {
            Some(self.write_indirect_args(&shadow_draws))
        } else {
            None
        };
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
            if let Some(count) = shadow_indirect {
                shadow_pass.multi_draw_indexed_indirect(
                    self.indirect_buffer.as_ref().expect("indirect args"),
                    0,
                    count,
                );
            } else {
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
            self.write_indirect_args(&opaque);
        }

        // Depth prepass of the opaque geometry: the main pass then shades
        // only the nearest fragment of every pixel (early-Z), and the Hi-Z
        // occlusion test reads this depth. The indirect args just written
        // hold the same opaque set as the shadow pass (only reordered), and
        // depth does not depend on draw order.
        let prepass_done = (!show_wire || surface_wire) && !draw_calls.is_empty();
        if prepass_done {
            let mut prepass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Depth Prepass"),
                color_attachments: &[],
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
            // vs_shadow is the same world-space transform as the mesh
            // vertex shader, depth-only, so the shadow pipeline fits.
            prepass.set_pipeline(&self.pipelines.shadow_pipeline);
            prepass.set_bind_group(0, &self.pipelines.scene_bind_group, &[]);
            let vb = self
                .batch_vertex_buffer
                .as_ref()
                .expect("batched vertex buffer");
            let ib = self
                .batch_index_buffer
                .as_ref()
                .expect("batched index buffer");
            prepass.set_vertex_buffer(0, vb.slice(..));
            prepass.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint32);
            if let Some(instances) = self.instance_buffer.as_ref() {
                prepass.set_vertex_buffer(1, instances.slice(..));
            }
            if self.multi_draw && !opaque.is_empty() {
                prepass.multi_draw_indexed_indirect(
                    self.indirect_buffer.as_ref().expect("indirect args"),
                    0,
                    opaque.len() as u32,
                );
            } else {
                for dc in draw_calls.iter().filter(|dc| dc.visible && !dc.blend) {
                    prepass.draw_indexed(
                        dc.index_offset..(dc.index_offset + dc.index_count),
                        0,
                        dc.instance..dc.instance + 1,
                    );
                }
            }
        }

        // Visibility buffer: the ID pass rasterizes (instance, triangle) over
        // the same depth, the resolve below shades it once per pixel.
        let resolve_bind = if setup.visibility_buffer {
            self.record_visibility_id(encoder, depth_view, draw_calls, width, height)
        } else {
            None
        };

        // Hi-Z occlusion: the pyramid of the prepass depth hides draws whose
        // whole AABB lies behind already rendered geometry. It rewrites the
        // same indirect args the main pass reads next.
        if self.multi_draw && prepass_done && !opaque.is_empty() {
            self.occlude_indirect(encoder, depth_view, &opaque, width, height);
        }

        // Transparent draws composite in order: back to front by the distance
        // of their bounds centre, so overlapping water/foliage layers blend
        // the way the eye expects.
        let mut blended: Vec<&PreparedDrawCall> = draw_calls
            .iter()
            .filter(|dc| dc.visible && dc.blend && dc.textured)
            .collect();
        blended.sort_by(|a, b| {
            let distance = |dc: &PreparedDrawCall| {
                let x = (dc.bounds_min[0] + dc.bounds_max[0]) * 0.5 - setup.camera_eye[0];
                let y = (dc.bounds_min[1] + dc.bounds_max[1]) * 0.5 - setup.camera_eye[1];
                let z = (dc.bounds_min[2] + dc.bounds_max[2]) * 0.5 - setup.camera_eye[2];
                x * x + y * y + z * z
            };
            distance(b).total_cmp(&distance(a))
        });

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
                    load: if prepass_done {
                        wgpu::LoadOp::Load
                    } else {
                        wgpu::LoadOp::Clear(1.0)
                    },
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

        // Material resolve of the visibility buffer: one fragment per pixel,
        // no overdraw and no helper lanes. Textured forward draws are skipped
        // below; flat and terrain still go through their own pipelines.
        if let Some((resolve, bindless)) = &resolve_bind {
            render_pass.set_pipeline(&self.pipelines.vb_resolve_pipeline);
            render_pass.set_bind_group(0, &self.pipelines.scene_bind_group, &[]);
            render_pass.set_bind_group(1, bindless, &[]);
            render_pass.set_bind_group(2, resolve, &[]);
            render_pass.set_bind_group(3, &self.pipelines.shadow_bind_group, &[]);
            render_pass.draw(0..3, 0..1);

            // Terrain has its own material bindings: resolve it in a second
            // fullscreen pass over the same ID buffer.
            if draw_calls
                .iter()
                .any(|dc| dc.terrain && dc.visible && !dc.blend)
            {
                // One-shot diagnostic of the terrain bindings the resolve
                // gets; printed on the first VB terrain frame only.
                static TERRAIN_BINDINGS_LOGGED: std::sync::atomic::AtomicBool =
                    std::sync::atomic::AtomicBool::new(false);
                if !TERRAIN_BINDINGS_LOGGED.swap(true, std::sync::atomic::Ordering::Relaxed) {
                    let line = format!(
                        "VB terrain bindings: lightmap_group={} tile_buffer={} atlas_group={}",
                        self.terrain_lightmap_bind_group.is_some(),
                        self.terrain_tile_debug_buffer.is_some(),
                        self.terrain_bind_group.is_some(),
                    );
                    crate::debug_log("terrain", "info", &line);
                    // The GUI does not capture stderr: leave it on disk too.
                    let _ =
                        std::fs::write(std::env::temp_dir().join("treovl_vb_terrain.log"), &line);
                }
                render_pass.set_pipeline(&self.pipelines.vb_terrain_pipeline);
                render_pass.set_bind_group(0, &self.pipelines.scene_bind_group, &[]);
                render_pass.set_bind_group(1, resolve, &[]);
                render_pass.set_bind_group(
                    2,
                    self.terrain_bind_group
                        .as_ref()
                        .unwrap_or(&self.pipelines.default_texture_bind_group),
                    &[],
                );
                render_pass.set_bind_group(
                    3,
                    self.terrain_lightmap_bind_group
                        .as_ref()
                        .unwrap_or(&self.pipelines.default_terrain_lightmap_bind_group),
                    &[],
                );
                render_pass.draw(0..3, 0..1);
            }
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
                if let Some(compacted) = self
                    .compacted_args
                    .as_ref()
                    .filter(|_| self.compaction && !setup.visibility_buffer)
                {
                    // One indirect-count draw per pipeline kind: the counts
                    // were written by the compaction pass on the GPU.
                    let counts = self.compaction_counts.as_ref().expect("counts");
                    let capacity = opaque.len() as u64;
                    for kind in 0..3u8 {
                        let Some(first) = opaque.iter().find(|dc| dc.group_kind == kind) else {
                            continue;
                        };
                        self.bind_opaque_state(&mut render_pass, first);
                        render_pass.multi_draw_indexed_indirect_count(
                            compacted,
                            kind as u64 * capacity * 5 * 4,
                            counts,
                            kind as u64 * 4,
                            capacity as u32,
                        );
                    }
                } else {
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
                        if setup.visibility_buffer
                            && first.material == 0
                            && (first.group_kind == 1 || first.group_kind == 0)
                        {
                            // Already shaded by the material resolves.
                            start = end;
                            continue;
                        }
                        self.bind_opaque_state(&mut render_pass, first);
                        render_pass.multi_draw_indexed_indirect(
                            self.indirect_buffer.as_ref().expect("indirect args"),
                            (start * 5 * std::mem::size_of::<u32>()) as u64,
                            (end - start) as u32,
                        );
                        start = end;
                    }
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
        drop(render_pass);

        // Weighted blended OIT: transparent geometry accumulates into its own
        // targets, then one fullscreen composite lays the result over the
        // opaque image with SrcAlpha / OneMinusSrcAlpha.
        if !blended.is_empty() {
            self.ensure_oit_targets(width, height);
            {
                let mut oit = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("Weighted OIT Pass"),
                    color_attachments: &[
                        Some(wgpu::RenderPassColorAttachment {
                            view: self.oit_accum_view.as_ref().expect("OIT accumulation"),
                            resolve_target: None,
                            ops: wgpu::Operations {
                                load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                                store: wgpu::StoreOp::Store,
                            },
                            depth_slice: None,
                        }),
                        Some(wgpu::RenderPassColorAttachment {
                            view: self.oit_reveal_view.as_ref().expect("OIT revealage"),
                            resolve_target: None,
                            ops: wgpu::Operations {
                                load: wgpu::LoadOp::Clear(wgpu::Color {
                                    r: 1.0,
                                    g: 1.0,
                                    b: 1.0,
                                    a: 1.0,
                                }),
                                store: wgpu::StoreOp::Store,
                            },
                            depth_slice: None,
                        }),
                        Some(wgpu::RenderPassColorAttachment {
                            view: self.oit_dummy_view.as_ref().expect("OIT dummy"),
                            resolve_target: None,
                            ops: wgpu::Operations {
                                load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                                store: wgpu::StoreOp::Discard,
                            },
                            depth_slice: None,
                        }),
                    ],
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
                let vb = self
                    .batch_vertex_buffer
                    .as_ref()
                    .expect("batched vertex buffer");
                let ib = self
                    .batch_index_buffer
                    .as_ref()
                    .expect("batched index buffer");
                oit.set_vertex_buffer(0, vb.slice(..));
                oit.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint32);
                if let Some(instances) = self.instance_buffer.as_ref() {
                    oit.set_vertex_buffer(1, instances.slice(..));
                }
                for dc in &blended {
                    if dc.water {
                        oit.set_pipeline(&self.pipelines.water_oit_pipeline);
                    } else {
                        oit.set_pipeline(&self.pipelines.mesh_blend_oit_pipeline);
                    }
                    oit.set_bind_group(0, &self.pipelines.scene_bind_group, &[]);
                    oit.set_bind_group(1, &dc.bind_group, &[]);
                    oit.set_bind_group(2, &self.pipelines.shadow_bind_group, &[]);
                    oit.draw_indexed(
                        dc.index_offset..(dc.index_offset + dc.index_count),
                        0,
                        dc.instance..dc.instance + 1,
                    );
                }
            }

            let composite = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("OIT Composite Bind Group"),
                layout: &self.pipelines.oit_composite_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(
                            self.oit_accum_view.as_ref().expect("OIT accumulation"),
                        ),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(
                            self.oit_reveal_view.as_ref().expect("OIT revealage"),
                        ),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::Sampler(&self.pipelines.default_sampler),
                    },
                ],
            });
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("OIT Composite Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: color_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.pipelines.oit_composite_pipeline);
            pass.set_bind_group(0, &composite, &[]);
            pass.draw(0..3, 0..1);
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
            width,
            height,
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
                submission_index,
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

    /// Writes one indirect argument per draw into the shared args buffer and
    /// returns the number of draws. Args are 5 u32: index count, instance
    /// count, first index, base vertex, first instance.
    fn write_indirect_args(&mut self, draws: &[&super::PreparedDrawCall]) -> u32 {
        let args: Vec<u32> = draws
            .iter()
            .flat_map(|dc| [dc.index_count, 1, dc.index_offset, 0, dc.instance])
            .collect();
        if args.len() > self.indirect_capacity {
            let capacity = args.len().next_power_of_two();
            self.indirect_buffer = Some(self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Indirect Draw Args"),
                size: (capacity * std::mem::size_of::<u32>()) as u64,
                usage: wgpu::BufferUsages::INDIRECT
                    | wgpu::BufferUsages::STORAGE
                    | wgpu::BufferUsages::COPY_DST
                    | wgpu::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            }));
            self.indirect_capacity = capacity;
        }
        self.queue.write_buffer(
            self.indirect_buffer.as_ref().expect("indirect args"),
            0,
            bytemuck::cast_slice(&args),
        );
        draws.len() as u32
    }

    /// Builds the Hi-Z pyramid of `depth_view` and zeroes the indirect args of
    /// the draws in `opaque` that lie fully behind it.
    fn occlude_indirect(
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
    fn record_visibility_id(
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

    /// Creates the weighted-OIT colour targets when the viewport size changes.
    fn ensure_oit_targets(&mut self, width: u32, height: u32) {
        if self.oit_size == (width, height) && self.oit_accum.is_some() {
            return;
        }
        let extent = wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };
        let accum = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("OIT Accumulation"),
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let reveal = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("OIT Revealage"),
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R16Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        // The transparent shaders still write their SSR output; this
        // attachment is declared (same extent as the others) but never
        // written.
        let dummy = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("OIT Disabled Attachment"),
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        self.oit_accum_view = Some(accum.create_view(&Default::default()));
        self.oit_reveal_view = Some(reveal.create_view(&Default::default()));
        self.oit_dummy_view = Some(dummy.create_view(&Default::default()));
        self.oit_accum = Some(accum);
        self.oit_reveal = Some(reveal);
        self.oit_size = (width, height);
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
                texture_binding_view_dimension: None,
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
                texture_binding_view_dimension: None,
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
                texture_binding_view_dimension: None,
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
                texture_binding_view_dimension: None,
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
            width,
            height,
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
