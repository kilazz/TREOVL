//! Recording the render pass and reading the pixels back.

use std::iter;

use anyhow::{Context, Result};
use slint::{Rgba8Pixel, SharedPixelBuffer};

use super::frame::FrameSetup;
use super::targets::STAGING_BUFFER_COUNT;
use super::{PreparedDrawCall, WgpuRenderer};

impl WgpuRenderer {
    /// Records the render pass, submits it and maps the resulting pixels back.
    pub(super) fn record_and_readback(
        &mut self,
        setup: &FrameSetup,
        draw_calls: &[PreparedDrawCall],
        width: u32,
        height: u32,
    ) -> Result<SharedPixelBuffer<Rgba8Pixel>> {
        let show_wire = setup.show_wire;
        let total_line_count = setup.total_line_count;
        let grid_count = setup.grid_count;
        let skeleton_count = setup.skeleton_count;
        let gizmo_count = setup.gizmo_count;

        let targets = self
            .targets_manager
            .get_or_create(&self.device, width, height);
        let staging_idx = targets.current_staging_idx;
        targets.current_staging_idx = (staging_idx + 1) % STAGING_BUFFER_COUNT;

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Main Render Encoder"),
            });

        {
            let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Main Render Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &targets.render_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.11,
                            g: 0.11,
                            b: 0.13,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &targets.depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });

            // Draw the solid mesh unless the classic hollow wireframe mode is
            // active. The new "Wire Grid" mode keeps the solid surface and
            // overlays a translucent wire grid on top.
            let surface_wire = setup.surface_wire;
            if !show_wire || surface_wire {
                render_pass.set_pipeline(&self.pipelines.mesh_pipeline);
                render_pass.set_bind_group(0, &self.pipelines.scene_bind_group, &[]);

                for dc in draw_calls {
                    let buf = &self.submesh_buffers[dc.submesh_idx];
                    render_pass.set_bind_group(1, &dc.bind_group, &[]);
                    render_pass.set_vertex_buffer(0, buf.vertex_buffer.slice(..));
                    render_pass
                        .set_index_buffer(buf.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                    render_pass.draw_indexed(0..dc.index_count, 0, 0..1);
                }
            }
            if show_wire || surface_wire {
                if surface_wire {
                    render_pass.set_pipeline(&self.pipelines.surface_wire_pipeline);
                } else {
                    render_pass.set_pipeline(&self.pipelines.grid_pipeline);
                }
                render_pass.set_bind_group(0, &self.pipelines.scene_bind_group, &[]);

                for dc in draw_calls {
                    let buf = &self.submesh_buffers[dc.submesh_idx];
                    if let Some(ref w_buf) = buf.wire_buffer {
                        render_pass.set_vertex_buffer(0, w_buf.slice(..));
                        render_pass.draw(0..dc.wire_count, 0..1);
                    }
                }
            }

            if total_line_count > 0
                && let Some((ref g_buf, _)) = self.grid_buffer
            {
                render_pass.set_bind_group(0, &self.pipelines.scene_bind_group, &[]);
                render_pass.set_vertex_buffer(0, g_buf.slice(..));

                if grid_count > 0 {
                    render_pass.set_pipeline(&self.pipelines.grid_pipeline);
                    render_pass.draw(0..grid_count, 0..1);
                }

                if skeleton_count > 0 {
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
        }

        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &targets.render_texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &targets.staging_buffers[staging_idx],
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(targets.padded_bytes_per_row),
                    rows_per_image: Some(height),
                },
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );

        let submission_index = self.queue.submit(iter::once(encoder.finish()));

        let active_buffer = &targets.staging_buffers[staging_idx];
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

        let mut pixel_buffer = SharedPixelBuffer::<Rgba8Pixel>::new(width, height);
        let dst = pixel_buffer.make_mut_bytes();

        let padded_stride = targets.padded_bytes_per_row as usize;
        let unpadded_stride = targets.unpadded_bytes_per_row as usize;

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
}
