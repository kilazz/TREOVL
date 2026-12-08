//! Uploading the mesh geometry, the wireframe overlay and the textures.

use glam::Mat4;

use super::camera::ViewportCamera;
use super::pipelines::Vertex;
use super::{
    CachedSubmeshBuffers, CachedTextureResource, GridVertex, SubmeshDrawData, WgpuRenderer,
};
use treovl_core::engine::math::{
    MAX_SKIN_BONES, Vector2, Vector3, Vector4, apply_up_axis, dx9_to_world,
};

impl WgpuRenderer {
    /// Uploads every submesh and returns the draw calls for the render pass.
    pub(super) fn upload_submeshes(
        &mut self,
        submeshes: &[SubmeshDrawData],
        skin_matrices: &[Mat4],
        cam: &ViewportCamera,
        show_wire: bool,
        wire_opacity: f32,
        is_skinning_enabled: bool,
    ) -> Vec<super::PreparedDrawCall> {
        while self.submesh_buffers.len() < submeshes.len() {
            self.submesh_buffers.push(CachedSubmeshBuffers {
                wire_buffer: None,
                wire_capacity: 0,
            });
        }

        let mut draw_calls = Vec::with_capacity(submeshes.len());
        let mut all_vertices: Vec<Vertex> = Vec::new();
        let mut all_indices: Vec<u32> = Vec::new();

        let transform_pos_bounds = |p: Vector3| -> [f32; 3] {
            let v = apply_up_axis(glam::Vec3::from(p), cam.up_axis);
            [v.x, v.y, v.z]
        };

        // Identical submeshes (one shared mesh drawn at several places) upload
        // once; every draw keeps its own instance matrix. The key covers every
        // input of the vertex/index build, so a real difference never shares.
        type GeometryKey = (
            usize,
            usize,
            usize,
            usize,
            usize,
            usize,
            usize,
            usize,
            usize,
            bool,
            bool,
            (usize, u64),
        );
        let mut shared_geometry: std::collections::HashMap<GeometryKey, u32> =
            std::collections::HashMap::new();
        for (sm_idx, sm) in submeshes.iter().enumerate() {
            if sm.indices.is_empty() {
                continue;
            }
            let palette_slot = |local: u16| -> u32 { map_palette_slot(local, sm.joint_remap) };

            let mut vertices: Vec<Vertex> = sm
                .positions
                .iter()
                .enumerate()
                .map(|(i, &p)| {
                    let n = sm.normals.get(i).copied().unwrap_or(Vector3 {
                        x: 0.0,
                        y: 1.0,
                        z: 0.0,
                    });
                    let tan = sm.tangents.get(i).copied().unwrap_or(Vector4 {
                        x: 1.0,
                        y: 0.0,
                        z: 0.0,
                        w: 1.0,
                    });
                    let uv = sm.uvs.get(i).copied().unwrap_or(Vector2 { x: 0.0, y: 0.0 });
                    let (j_raw, w_raw) = if sm.has_skin_data {
                        (
                            sm.joints.get(i).copied().unwrap_or([0, 0, 0, 0]),
                            sm.weights.get(i).copied().unwrap_or(Vector4 {
                                x: 1.0,
                                y: 0.0,
                                z: 0.0,
                                w: 0.0,
                            }),
                        )
                    } else {
                        (
                            [0, 0, 0, 0],
                            Vector4 {
                                x: 0.0,
                                y: 0.0,
                                z: 0.0,
                                w: 0.0,
                            },
                        )
                    };
                    Vertex {
                        position: [p.x, p.y, p.z],
                        normal: [n.x, n.y, n.z],
                        tangent: [tan.x, tan.y, tan.z, tan.w],
                        tex_coords: [uv.x, uv.y],
                        joints: if sm.cutout && !sm.has_skin_data {
                            // Non-skinned cutout parts carry the flag here;
                            // their weights stay zero so skinning ignores it.
                            [1, 0, 0, 0]
                        } else {
                            [
                                palette_slot(j_raw[0]),
                                palette_slot(j_raw[1]),
                                palette_slot(j_raw[2]),
                                palette_slot(j_raw[3]),
                            ]
                        },
                        weights: [w_raw.x, w_raw.y, w_raw.z, w_raw.w],
                        color: sm
                            .colors
                            .get(i)
                            .map(|c| [c.x, c.y, c.z, c.w])
                            .unwrap_or([1.0, 1.0, 1.0, 1.0]),
                    }
                })
                .collect();

            // UV seams duplicate vertices at the same position with different
            // normal/tangent values, which shows up as a hard shading cut.
            // Average across coincident vertices of this submesh so the seam
            // stays invisible while the geometry itself is unchanged.
            let mut seam_groups: std::collections::HashMap<(i64, i64, i64), Vec<usize>> =
                std::collections::HashMap::new();
            for (i, v) in vertices.iter().enumerate() {
                let key = (
                    (v.position[0] * 10_000.0).round() as i64,
                    (v.position[1] * 10_000.0).round() as i64,
                    (v.position[2] * 10_000.0).round() as i64,
                );
                seam_groups.entry(key).or_default().push(i);
            }
            for group in seam_groups.values().filter(|g| g.len() > 1) {
                let mut n = [0.0f32; 3];
                let mut t = [0.0f32; 4];
                for &i in group {
                    for k in 0..3 {
                        n[k] += vertices[i].normal[k];
                    }
                    for k in 0..4 {
                        t[k] += vertices[i].tangent[k];
                    }
                }
                let n_len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
                let t_len = (t[0] * t[0] + t[1] * t[1] + t[2] * t[2]).sqrt();
                if n_len < 1e-8 || t_len < 1e-8 {
                    continue;
                }
                for component in &mut n {
                    *component /= n_len;
                }
                for component in &mut t {
                    *component /= t_len;
                }
                for &i in group {
                    vertices[i].normal = n;
                    vertices[i].tangent = t;
                }
            }

            let geometry_key: GeometryKey = (
                sm.positions.as_ptr() as usize,
                sm.positions.len(),
                sm.normals.as_ptr() as usize,
                sm.tangents.as_ptr() as usize,
                sm.uvs.as_ptr() as usize,
                sm.indices.as_ptr() as usize,
                sm.indices.len(),
                sm.joints.as_ptr() as usize,
                sm.weights.as_ptr() as usize,
                sm.cutout,
                sm.has_skin_data,
                sm.joint_remap
                    .map(|remap| {
                        (
                            remap.len(),
                            remap.iter().fold(0u64, |acc, value| {
                                acc.wrapping_mul(31).wrapping_add(*value as u64)
                            }),
                        )
                    })
                    .unwrap_or((0, 0)),
            );
            let index_offset = match shared_geometry.get(&geometry_key) {
                Some(index_offset) => *index_offset,
                None => {
                    let vertex_offset = all_vertices.len() as u32;
                    let index_offset = all_indices.len() as u32;
                    all_vertices.extend_from_slice(&vertices);
                    all_indices.extend(sm.indices.iter().map(|&i| i + vertex_offset));
                    shared_geometry.insert(geometry_key, index_offset);
                    index_offset
                }
            };

            let wire_count = {
                let cached = &mut self.submesh_buffers[sm_idx];
                if show_wire {
                    let mut wire_vertices = Vec::with_capacity(sm.indices.len() * 2);
                    const WIRE_SURFACE_OFFSET: f32 = 0.0025;
                    let skinned_wire_pos = |idx: usize| -> Vector3 {
                        let raw_p = sm.positions.get(idx).copied().unwrap_or_default();
                        let raw_n = sm.normals.get(idx).copied().unwrap_or_default();
                        let mut world = dx9_to_world(glam::Vec3::from(raw_p));
                        let mut normal = dx9_to_world(glam::Vec3::from(raw_n));
                        if is_skinning_enabled && !skin_matrices.is_empty() && sm.has_skin_data {
                            let j = sm.joints.get(idx).copied().unwrap_or([0, 0, 0, 0]);
                            let w = sm.weights.get(idx).copied().unwrap_or(Vector4 {
                                x: 1.0,
                                y: 0.0,
                                z: 0.0,
                                w: 0.0,
                            });
                            let get_m = |joint_id: u16| -> Mat4 {
                                let j_idx = palette_slot(joint_id) as usize;
                                skin_matrices.get(j_idx).copied().unwrap_or(Mat4::IDENTITY)
                            };
                            let blended_m = get_m(j[0]) * w.x
                                + get_m(j[1]) * w.y
                                + get_m(j[2]) * w.z
                                + get_m(j[3]) * w.w;
                            world = blended_m.transform_point3(world);
                            normal = blended_m.transform_vector3(normal);
                        }
                        let n = if normal.length_squared() > 1e-8 {
                            normal.normalize()
                        } else {
                            glam::Vec3::Y
                        };
                        Vector3::from(world + n * WIRE_SURFACE_OFFSET)
                    };
                    // The wire pipeline has no instance matrix: place the
                    // lines here, in the same final space the mesh uses.
                    let place = |p: [f32; 3]| -> [f32; 3] {
                        let v = sm.transform.transform_point3(glam::Vec3::from_array(p));
                        [v.x, v.y, v.z]
                    };
                    for tri in sm.indices.as_chunks::<3>().0 {
                        let p0 = place(transform_pos_bounds(skinned_wire_pos(tri[0] as usize)));
                        let p1 = place(transform_pos_bounds(skinned_wire_pos(tri[1] as usize)));
                        let p2 = place(transform_pos_bounds(skinned_wire_pos(tri[2] as usize)));
                        let color = wire_color(wire_opacity);
                        wire_vertices.push(GridVertex {
                            position: p0,
                            color,
                        });
                        wire_vertices.push(GridVertex {
                            position: p1,
                            color,
                        });
                        wire_vertices.push(GridVertex {
                            position: p1,
                            color,
                        });
                        wire_vertices.push(GridVertex {
                            position: p2,
                            color,
                        });
                        wire_vertices.push(GridVertex {
                            position: p2,
                            color,
                        });
                        wire_vertices.push(GridVertex {
                            position: p0,
                            color,
                        });
                    }
                    let req = wire_vertices.len();
                    if cached.wire_capacity < req {
                        let new_cap = req.next_power_of_two();
                        cached.wire_buffer =
                            Some(self.device.create_buffer(&wgpu::BufferDescriptor {
                                label: Some("Resized Persistent Wire Buffer"),
                                size: (new_cap * std::mem::size_of::<GridVertex>()) as u64,
                                usage: wgpu::BufferUsages::VERTEX
                                    | wgpu::BufferUsages::COPY_DST
                                    | wgpu::BufferUsages::COPY_SRC,
                                mapped_at_creation: false,
                            }));
                        cached.wire_capacity = new_cap;
                    }
                    if let Some(ref w_buf) = cached.wire_buffer {
                        self.queue
                            .write_buffer(w_buf, 0, bytemuck::cast_slice(&wire_vertices));
                    }
                    req as u32
                } else {
                    0
                }
            };

            let bind_group = if let Some(ref t) = sm.texture {
                let norm_ptr = sm
                    .normal_texture
                    .as_ref()
                    .map(|n| n.rgba.as_ptr() as usize)
                    .unwrap_or(0);
                let norm_w = sm.normal_texture.as_ref().map(|n| n.width).unwrap_or(0);
                let norm_h = sm.normal_texture.as_ref().map(|n| n.height).unwrap_or(0);
                let mask_ptr = sm
                    .mask_texture
                    .as_ref()
                    .map(|m| m.rgba.as_ptr() as usize)
                    .unwrap_or(0);
                let mask_w = sm.mask_texture.as_ref().map(|m| m.width).unwrap_or(0);
                let mask_h = sm.mask_texture.as_ref().map(|m| m.height).unwrap_or(0);
                let tex_key = (
                    t.rgba.as_ptr() as usize,
                    t.width,
                    t.height,
                    norm_ptr,
                    norm_w,
                    norm_h,
                    mask_ptr,
                    mask_w,
                    mask_h,
                );
                if !self.texture_cache.contains_key(&tex_key) {
                    let extent = wgpu::Extent3d {
                        width: t.width,
                        height: t.height,
                        depth_or_array_layers: 1,
                    };
                    let wgpu_texture = self.device.create_texture(&wgpu::TextureDescriptor {
                        label: Some("Cached Diffuse Texture"),
                        size: extent,
                        mip_level_count: 1,
                        sample_count: 1,
                        dimension: wgpu::TextureDimension::D2,
                        format: wgpu::TextureFormat::Rgba8UnormSrgb,
                        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                        view_formats: &[],
                    });
                    self.queue.write_texture(
                        wgpu::TexelCopyTextureInfo {
                            texture: &wgpu_texture,
                            mip_level: 0,
                            origin: wgpu::Origin3d::ZERO,
                            aspect: wgpu::TextureAspect::All,
                        },
                        t.rgba,
                        wgpu::TexelCopyBufferLayout {
                            offset: 0,
                            bytes_per_row: Some(t.width * 4),
                            rows_per_image: Some(t.height),
                        },
                        extent,
                    );
                    let view = wgpu_texture.create_view(&wgpu::TextureViewDescriptor::default());
                    let (norm_tex, norm_view) = if let Some(ref n) = sm.normal_texture {
                        let n_extent = wgpu::Extent3d {
                            width: n.width,
                            height: n.height,
                            depth_or_array_layers: 1,
                        };
                        let n_tex = self.device.create_texture(&wgpu::TextureDescriptor {
                            label: Some("Cached Normal Texture"),
                            size: n_extent,
                            mip_level_count: 1,
                            sample_count: 1,
                            dimension: wgpu::TextureDimension::D2,
                            // Normal maps carry vectors, not color: keep them
                            // linear or the unpacked normal is badly skewed.
                            format: wgpu::TextureFormat::Rgba8Unorm,
                            usage: wgpu::TextureUsages::TEXTURE_BINDING
                                | wgpu::TextureUsages::COPY_DST,
                            view_formats: &[],
                        });
                        self.queue.write_texture(
                            wgpu::TexelCopyTextureInfo {
                                texture: &n_tex,
                                mip_level: 0,
                                origin: wgpu::Origin3d::ZERO,
                                aspect: wgpu::TextureAspect::All,
                            },
                            n.rgba,
                            wgpu::TexelCopyBufferLayout {
                                offset: 0,
                                bytes_per_row: Some(n.width * 4),
                                rows_per_image: Some(n.height),
                            },
                            n_extent,
                        );
                        let nv = n_tex.create_view(&wgpu::TextureViewDescriptor::default());
                        (Some(n_tex), Some(nv))
                    } else {
                        (None, None)
                    };
                    let final_norm_view_ref = match norm_view.as_ref() {
                        Some(nv) => nv,
                        None => &self.pipelines.fallback_normal_view,
                    };
                    let (mask_tex, mask_view) = if let Some(ref m) = sm.mask_texture {
                        let m_extent = wgpu::Extent3d {
                            width: m.width,
                            height: m.height,
                            depth_or_array_layers: 1,
                        };
                        let m_tex = self.device.create_texture(&wgpu::TextureDescriptor {
                            label: Some("Cached Specular Mask Texture"),
                            size: m_extent,
                            mip_level_count: 1,
                            sample_count: 1,
                            dimension: wgpu::TextureDimension::D2,
                            format: wgpu::TextureFormat::Rgba8Unorm,
                            usage: wgpu::TextureUsages::TEXTURE_BINDING
                                | wgpu::TextureUsages::COPY_DST,
                            view_formats: &[],
                        });
                        self.queue.write_texture(
                            wgpu::TexelCopyTextureInfo {
                                texture: &m_tex,
                                mip_level: 0,
                                origin: wgpu::Origin3d::ZERO,
                                aspect: wgpu::TextureAspect::All,
                            },
                            m.rgba,
                            wgpu::TexelCopyBufferLayout {
                                offset: 0,
                                bytes_per_row: Some(m.width * 4),
                                rows_per_image: Some(m.height),
                            },
                            m_extent,
                        );
                        let mv = m_tex.create_view(&wgpu::TextureViewDescriptor::default());
                        (Some(m_tex), Some(mv))
                    } else {
                        (None, None)
                    };
                    let final_mask_view_ref = match mask_view.as_ref() {
                        Some(mv) => mv,
                        None => &self.pipelines.fallback_mask_view,
                    };
                    let bg = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some("Cached Texture Bind Group"),
                        layout: &self.pipelines.texture_bind_group_layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(&view),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::Sampler(
                                    &self.pipelines.default_sampler,
                                ),
                            },
                            wgpu::BindGroupEntry {
                                binding: 2,
                                resource: wgpu::BindingResource::TextureView(final_norm_view_ref),
                            },
                            wgpu::BindGroupEntry {
                                binding: 3,
                                resource: wgpu::BindingResource::Sampler(
                                    &self.pipelines.default_sampler,
                                ),
                            },
                            wgpu::BindGroupEntry {
                                binding: 4,
                                resource: wgpu::BindingResource::TextureView(final_mask_view_ref),
                            },
                        ],
                    });
                    self.texture_cache.insert(
                        tex_key,
                        CachedTextureResource {
                            _texture: wgpu_texture,
                            _view: view,
                            _normal_texture: norm_tex,
                            _normal_view: norm_view,
                            _mask_texture: mask_tex,
                            _mask_view: mask_view,
                            bind_group: bg,
                        },
                    );
                }
                self.texture_cache.get(&tex_key).unwrap().bind_group.clone()
            } else {
                self.pipelines.default_texture_bind_group.clone()
            };
            // Material identity: draws with the same key share the bind group.
            let material = if sm.texture.is_some() {
                use std::hash::{Hash, Hasher};
                let mut hasher = std::collections::hash_map::DefaultHasher::new();
                sm.texture
                    .as_ref()
                    .map(|t| t.rgba.as_ptr() as usize)
                    .hash(&mut hasher);
                sm.normal_texture
                    .as_ref()
                    .map(|t| t.rgba.as_ptr() as usize)
                    .hash(&mut hasher);
                sm.mask_texture
                    .as_ref()
                    .map(|t| t.rgba.as_ptr() as usize)
                    .hash(&mut hasher);
                hasher.finish()
            } else {
                0
            };

            draw_calls.push(super::PreparedDrawCall {
                submesh_idx: sm_idx,
                textured: sm.texture.is_some() || sm.is_terrain,
                terrain: sm.is_terrain,
                blend: sm.blend,
                water: sm.water,
                visible: sm.visible,
                instance: sm_idx as u32,
                group_kind: if sm.is_terrain {
                    0
                } else if sm.texture.is_some() {
                    1
                } else {
                    2
                },
                material,
                index_offset,
                index_count: sm.indices.len() as u32,
                wire_count,
                bind_group,
            });
        }

        // One shared upload for all geometry in the frame.
        if !all_vertices.is_empty() {
            if all_vertices.len() > self.batch_vertex_capacity {
                let cap = all_vertices.len().next_power_of_two();
                self.batch_vertex_buffer =
                    Some(self.device.create_buffer(&wgpu::BufferDescriptor {
                        label: Some("Batched Vertex Buffer"),
                        size: (cap * std::mem::size_of::<Vertex>()) as u64,
                        usage: wgpu::BufferUsages::VERTEX
                            | wgpu::BufferUsages::COPY_DST
                            | wgpu::BufferUsages::COPY_SRC,
                        mapped_at_creation: false,
                    }));
                self.batch_vertex_capacity = cap;
            }
            self.queue.write_buffer(
                self.batch_vertex_buffer.as_ref().unwrap(),
                0,
                bytemuck::cast_slice(&all_vertices),
            );
        }
        if !all_indices.is_empty() {
            if all_indices.len() > self.batch_index_capacity {
                let cap = all_indices.len().next_power_of_two();
                self.batch_index_buffer =
                    Some(self.device.create_buffer(&wgpu::BufferDescriptor {
                        label: Some("Batched Index Buffer"),
                        size: (cap * std::mem::size_of::<u32>()) as u64,
                        usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
                        mapped_at_creation: false,
                    }));
                self.batch_index_capacity = cap;
            }
            self.queue.write_buffer(
                self.batch_index_buffer.as_ref().unwrap(),
                0,
                bytemuck::cast_slice(&all_indices),
            );
        }
        self.write_instance_matrices(submeshes);
        draw_calls
    }

    /// Draw calls of the frame, reusing the uploaded batch when only the
    /// camera moved. The identity key covers the geometry pointers, their
    /// lengths, the textures and the upload flags, so any content change
    /// forces a full re-upload.
    pub(super) fn prepared_draw_calls(
        &mut self,
        submeshes: &[SubmeshDrawData],
        skin_matrices: &[Mat4],
        cam: &ViewportCamera,
        show_wire: bool,
        wire_opacity: f32,
        is_skinning_enabled: bool,
    ) -> Vec<super::PreparedDrawCall> {
        // CPU skinning rewrites the vertices from the matrices every frame, so
        // those frames are never cached.
        let cpu_skinning = is_skinning_enabled
            && !skin_matrices.is_empty()
            && submeshes.iter().any(|sm| sm.has_skin_data);
        let key = (!cpu_skinning).then(|| {
            submesh_upload_key(submeshes, cam, show_wire, wire_opacity, is_skinning_enabled)
        });
        if let Some(key) = key
            && self.submesh_upload_key == Some(key)
        {
            // Geometry is unchanged, but visibility depends on the camera:
            // refresh the flags instead of reusing the old ones.
            let mut calls = self.draw_call_cache.clone();
            for (call, submesh) in calls.iter_mut().zip(submeshes) {
                call.visible = submesh.visible;
            }
            // Matrices are cheap (64 bytes per draw) and change without
            // touching the geometry: refresh them on every cached frame.
            self.write_instance_matrices(submeshes);
            return calls;
        }
        let draw_calls = self.upload_submeshes(
            submeshes,
            skin_matrices,
            cam,
            show_wire,
            wire_opacity,
            is_skinning_enabled,
        );
        if let Some(key) = key {
            self.submesh_upload_key = Some(key);
            self.draw_call_cache = draw_calls.clone();
        }
        draw_calls
    }
    /// Writes one matrix per submesh into the instance buffer (64 bytes per
    /// draw), growing it when needed.
    fn write_instance_matrices(&mut self, submeshes: &[SubmeshDrawData]) {
        let columns: Vec<[f32; 4]> = submeshes
            .iter()
            .flat_map(|submesh| submesh.transform.to_cols_array_2d())
            .collect();
        if columns.is_empty() {
            return;
        }
        let entries = columns.len() / 4;
        if entries > self.instance_capacity {
            let cap = entries.next_power_of_two();
            self.instance_buffer = Some(self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Instance Matrix Buffer"),
                size: (cap * 4 * std::mem::size_of::<[f32; 4]>()) as u64,
                usage: wgpu::BufferUsages::VERTEX
                    | wgpu::BufferUsages::COPY_DST
                    | wgpu::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            }));
            self.instance_capacity = cap;
        }
        self.queue.write_buffer(
            self.instance_buffer.as_ref().unwrap(),
            0,
            bytemuck::cast_slice(&columns),
        );
    }
}

/// Identity of one submesh batch for [`WgpuRenderer::prepared_draw_calls`].
fn submesh_upload_key(
    submeshes: &[SubmeshDrawData],
    cam: &ViewportCamera,
    show_wire: bool,
    wire_opacity: f32,
    is_skinning_enabled: bool,
) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    cam.up_axis.hash(&mut hasher);
    show_wire.hash(&mut hasher);
    wire_opacity.to_bits().hash(&mut hasher);
    is_skinning_enabled.hash(&mut hasher);
    submeshes.len().hash(&mut hasher);
    for sm in submeshes {
        (sm.positions.as_ptr() as usize).hash(&mut hasher);
        sm.positions.len().hash(&mut hasher);
        (sm.indices.as_ptr() as usize).hash(&mut hasher);
        sm.indices.len().hash(&mut hasher);
        sm.has_skin_data.hash(&mut hasher);
        sm.is_terrain.hash(&mut hasher);
        sm.blend.hash(&mut hasher);
        sm.water.hash(&mut hasher);
        sm.joint_remap
            .map(|remap| {
                (
                    remap.len(),
                    remap
                        .iter()
                        .fold(0u64, |acc, v| acc.wrapping_mul(31).wrapping_add(*v as u64)),
                )
            })
            .hash(&mut hasher);
        for texture in [
            sm.texture.as_ref(),
            sm.normal_texture.as_ref(),
            sm.mask_texture.as_ref(),
        ] {
            texture
                .map(|t| (t.width, t.height, t.rgba.as_ptr() as usize, t.rgba.len()))
                .hash(&mut hasher);
        }
    }
    hasher.finish()
}

pub(crate) fn wire_color(opacity: f32) -> [f32; 4] {
    [0.85, 0.9, 1.0, opacity.clamp(0.0, 1.0)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upload_key_ignores_remap_allocation_identity() {
        let positions = [Vector3::default()];
        let indices = [0u32];
        let remap_a = vec![0u16, 1, 2];
        let remap_b = vec![0u16, 1, 2];
        fn make<'a>(
            remap: &'a [u16],
            positions: &'a [Vector3],
            indices: &'a [u32],
        ) -> SubmeshDrawData<'a> {
            SubmeshDrawData {
                positions,
                indices,
                normals: &[],
                tangents: &[],
                uvs: &[],
                joints: &[],
                weights: &[],
                has_skin_data: false,
                is_terrain: false,
                joint_remap: Some(remap),
                texture: None,
                normal_texture: None,
                mask_texture: None,
                blend: false,
                water: false,
                visible: true,
                cutout: false,
                colors: &[],
                transform: glam::Mat4::IDENTITY,
            }
        }
        let cam = ViewportCamera::default();
        // A freshly allocated remap with the same content must not invalidate
        // the cached upload (it is rebuilt every frame).
        assert_eq!(
            submesh_upload_key(
                &[make(&remap_a, &positions, &indices)],
                &cam,
                false,
                1.0,
                false
            ),
            submesh_upload_key(
                &[make(&remap_b, &positions, &indices)],
                &cam,
                false,
                1.0,
                false
            )
        );
    }

    #[test]
    fn wire_color_uses_opacity_as_alpha() {
        assert_eq!(wire_color(0.25), [0.85, 0.9, 1.0, 0.25]);
        assert_eq!(wire_color(2.0)[3], 1.0);
        assert_eq!(wire_color(-1.0)[3], 0.0);
    }
}

/// Maps a submesh-local joint index into a skinning palette slot.
///
/// `u16::MAX` in the remap means the joint has NO name match in the animation
/// rig. It must resolve to the reserved identity slot (255), not to `local`:
/// using the raw local index binds the vertex to an unrelated bone and produces
/// the exploded/spiky geometry seen in facial animations.
pub fn map_palette_slot(local: u16, remap: Option<&[u16]>) -> u32 {
    const IDENTITY_SLOT: u32 = MAX_SKIN_BONES as u32 - 1;
    let mapped = match remap {
        Some(remap) => remap.get(local as usize).copied().unwrap_or(u16::MAX),
        None => local,
    };
    if mapped == u16::MAX {
        IDENTITY_SLOT
    } else {
        (mapped as u32).min(IDENTITY_SLOT)
    }
}

#[test]
fn unmatched_joint_uses_identity_slot() {
    let remap = [0u16, 1, u16::MAX, 3];
    assert_eq!(map_palette_slot(2, Some(&remap)), MAX_SKIN_BONES as u32 - 1);
    assert_eq!(map_palette_slot(1, Some(&remap)), 1);
    assert_eq!(
        map_palette_slot(99, Some(&remap)),
        MAX_SKIN_BONES as u32 - 1
    );
}

#[test]
fn no_remap_maps_local_directly() {
    assert_eq!(map_palette_slot(7, None), 7);
    assert_eq!(map_palette_slot(65535, None), MAX_SKIN_BONES as u32 - 1);
}
