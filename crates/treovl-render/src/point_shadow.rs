//! Single-light cube shadow map: six depth faces rendered from an OMP point
//! light. The cube view is bound to the mesh shader for comparison sampling.

use anyhow::Result;
use glam::Vec3;

use super::pipelines::{Pipelines, SceneUniform};

const SIZE: u32 = 512;

#[allow(dead_code)]
pub(crate) struct PointShadow {
    _texture: wgpu::Texture,
    face_views: Vec<wgpu::TextureView>,
    cube_view: wgpu::TextureView,
    uniforms: Vec<wgpu::Buffer>,
    scene_groups: Vec<wgpu::BindGroup>,
}

impl PointShadow {
    pub(crate) fn new(device: &wgpu::Device, pipelines: &Pipelines) -> Result<Self> {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Point Light Cube Shadow"),
            size: wgpu::Extent3d {
                width: SIZE,
                height: SIZE,
                depth_or_array_layers: 6,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let face_views = (0..6)
            .map(|face| {
                texture.create_view(&wgpu::TextureViewDescriptor {
                    base_array_layer: face,
                    array_layer_count: Some(1),
                    dimension: Some(wgpu::TextureViewDimension::D2),
                    ..Default::default()
                })
            })
            .collect();
        let cube_view = texture.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::Cube),
            ..Default::default()
        });
        let mut uniforms = Vec::new();
        let mut scene_groups = Vec::new();
        for _ in 0..6 {
            let uniform = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Point Shadow Face Uniform"),
                size: std::mem::size_of::<SceneUniform>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Point Shadow Face Scene Bind Group"),
                layout: &pipelines.scene_bind_group_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: uniform.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: pipelines.bones_buffer.as_entire_binding(),
                    },
                ],
            });
            uniforms.push(uniform);
            scene_groups.push(group);
        }
        Ok(Self {
            _texture: texture,
            face_views,
            cube_view,
            uniforms,
            scene_groups,
        })
    }

    #[allow(dead_code)]
    pub(crate) fn cube_view(&self) -> &wgpu::TextureView {
        &self.cube_view
    }

    #[allow(clippy::too_many_arguments)]
    #[allow(dead_code)]
    pub(crate) fn dispatch(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        pipelines: &Pipelines,
        base: &SceneUniform,
        position: Vec3,
        far: f32,
        vertex: &wgpu::Buffer,
        index: &wgpu::Buffer,
        draws: &[super::PreparedDrawCall],
    ) {
        let down = Vec3::new(0.0, -1.0, 0.0);
        let dirs = [
            (Vec3::X, down),
            (Vec3::NEG_X, down),
            (Vec3::Y, Vec3::Z),
            (Vec3::NEG_Y, Vec3::Z),
            (Vec3::Z, down),
            (Vec3::NEG_Z, down),
        ];
        let proj = super::camera::perspective_rh_zo(std::f32::consts::FRAC_PI_2, 1.0, 0.1, far);
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("Point Shadow Encoder"),
        });
        for (face, (dir, up)) in dirs.iter().enumerate() {
            let view = super::camera::look_at_rh(position + *dir, position, *up);
            let mut uniform = *base;
            uniform.view_proj = (proj * view).to_cols_array();
            queue.write_buffer(&self.uniforms[face], 0, bytemuck::bytes_of(&uniform));
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Point Shadow Face Pass"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.face_views[face],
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
            pass.set_pipeline(&pipelines.shadow_pipeline);
            pass.set_bind_group(0, &self.scene_groups[face], &[]);
            pass.set_bind_group(2, &pipelines.shadow_bind_group, &[]);
            pass.set_vertex_buffer(0, vertex.slice(..));
            pass.set_index_buffer(index.slice(..), wgpu::IndexFormat::Uint32);
            for draw in draws.iter().filter(|draw| !draw.blend && draw.visible) {
                pass.draw_indexed(
                    draw.index_offset..(draw.index_offset + draw.index_count),
                    0,
                    0..1,
                );
            }
        }
        queue.submit(std::iter::once(encoder.finish()));
    }
}
