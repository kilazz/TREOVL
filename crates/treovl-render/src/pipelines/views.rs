use super::*;

impl Pipelines {
    /// Point the mesh shader's reflection binding at the SSR resolve output.
    pub fn set_reflection_view(&mut self, device: &wgpu::Device, view: wgpu::TextureView) {
        self.reflection_view = Some(view);
        let (w, h) = (
            self.prev_depth_texture.width(),
            self.prev_depth_texture.height(),
        );
        self.resize_prev_depth(device, w.max(1), h.max(1), true);
    }

    /// Bind the cube depth map produced by the point-light shadow passes.
    pub fn set_point_shadow_view(&mut self, device: &wgpu::Device, view: wgpu::TextureView) {
        self.point_shadow_view = Some(view);
        let (w, h) = (
            self.prev_depth_texture.width(),
            self.prev_depth_texture.height(),
        );
        self.resize_prev_depth(device, w.max(1), h.max(1), true);
    }

    /// Expose the mesh-only SSR source texture for raw buffer inspection.
    pub fn set_ssr_source_view(&mut self, device: &wgpu::Device, view: wgpu::TextureView) {
        self.ssr_source_view = Some(view);
        let (w, h) = (
            self.prev_depth_texture.width(),
            self.prev_depth_texture.height(),
        );
        self.resize_prev_depth(device, w.max(1), h.max(1), true);
    }

    /// Point the mesh shader's AO binding at the filtered CORTAO output.
    pub fn set_ao_view(&mut self, device: &wgpu::Device, view: wgpu::TextureView) {
        self.ao_view = Some(view);
        self.shadow_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Shadow + CORTAO AO Bind Group"),
            layout: &self.shadow_bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&self.shadow_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.shadow_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(self.ao_view.as_ref().unwrap()),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(
                        self.env_view.as_ref().unwrap_or(&self.env_placeholder_view),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::Sampler(&self.env_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::TextureView(&self.shadow_far_view),
                },
                wgpu::BindGroupEntry {
                    binding: 6,
                    resource: wgpu::BindingResource::TextureView(
                        self.reflection_view
                            .as_ref()
                            .unwrap_or(&self.reflection_placeholder_view),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 7,
                    resource: wgpu::BindingResource::TextureView(
                        self.ssr_source_view
                            .as_ref()
                            .unwrap_or(&self.reflection_placeholder_view),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 8,
                    resource: wgpu::BindingResource::TextureView(
                        self.point_shadow_view
                            .as_ref()
                            .unwrap_or(&self.point_shadow_placeholder_view),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 9,
                    resource: wgpu::BindingResource::Sampler(&self.shadow_sampler),
                },
            ],
        });
    }

    /// Replace the environment map sampled for ambient lighting.
    pub fn set_env_view(&mut self, device: &wgpu::Device, view: wgpu::TextureView) {
        self.env_view = Some(view);
        // Reuse the AO refresh path to rebuild the combined bind group.
        let (w, h) = (
            self.prev_depth_texture.width(),
            self.prev_depth_texture.height(),
        );
        self.prev_depth_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Prev Depth (rebind)"),
            size: wgpu::Extent3d {
                width: w.max(1),
                height: h.max(1),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float,
            usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        self.prev_depth_view = self.prev_depth_texture.create_view(&Default::default());
        self.shadow_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Shadow + AO + HDRI Bind Group"),
            layout: &self.shadow_bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&self.shadow_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.shadow_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(
                        self.ao_view.as_ref().unwrap_or(&self.ao_placeholder_view),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(self.env_view.as_ref().unwrap()),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::Sampler(&self.env_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::TextureView(&self.shadow_far_view),
                },
                wgpu::BindGroupEntry {
                    binding: 6,
                    resource: wgpu::BindingResource::TextureView(
                        self.reflection_view
                            .as_ref()
                            .unwrap_or(&self.reflection_placeholder_view),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 7,
                    resource: wgpu::BindingResource::TextureView(
                        self.ssr_source_view
                            .as_ref()
                            .unwrap_or(&self.reflection_placeholder_view),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 8,
                    resource: wgpu::BindingResource::TextureView(
                        self.point_shadow_view
                            .as_ref()
                            .unwrap_or(&self.point_shadow_placeholder_view),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 9,
                    resource: wgpu::BindingResource::Sampler(&self.shadow_sampler),
                },
            ],
        });
    }

    /// Resize the previous-frame depth texture used by the AO lookup and
    /// refresh the bind group that samples it.
    pub fn resize_prev_depth(
        &mut self,
        device: &wgpu::Device,
        width: u32,
        height: u32,
        force: bool,
    ) {
        if !force
            && self.prev_depth_texture.width() == width
            && self.prev_depth_texture.height() == height
        {
            return;
        }
        self.prev_depth_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Previous Frame Depth (SSAO)"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float,
            usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        self.prev_depth_view = self.prev_depth_texture.create_view(&Default::default());
        self.shadow_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Shadow + AO Bind Group"),
            layout: &self.shadow_bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&self.shadow_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.shadow_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(
                        self.ao_view.as_ref().unwrap_or(&self.ao_placeholder_view),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(
                        self.env_view.as_ref().unwrap_or(&self.env_placeholder_view),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::Sampler(&self.env_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::TextureView(&self.shadow_far_view),
                },
                wgpu::BindGroupEntry {
                    binding: 6,
                    resource: wgpu::BindingResource::TextureView(
                        self.reflection_view
                            .as_ref()
                            .unwrap_or(&self.reflection_placeholder_view),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 7,
                    resource: wgpu::BindingResource::TextureView(
                        self.ssr_source_view
                            .as_ref()
                            .unwrap_or(&self.reflection_placeholder_view),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 8,
                    resource: wgpu::BindingResource::TextureView(
                        self.point_shadow_view
                            .as_ref()
                            .unwrap_or(&self.point_shadow_placeholder_view),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 9,
                    resource: wgpu::BindingResource::Sampler(&self.shadow_sampler),
                },
            ],
        });
    }
}
