//! Uploading the mesh geometry, the wireframe overlay and the textures.

use glam::Mat4;

use super::camera::ViewportCamera;
use super::pipelines::Vertex;
use super::{
    BindlessTextures, CachedSubmeshBuffers, CachedTextureResource, GridVertex, SubmeshDrawData,
    WgpuRenderer,
};
use treovl_core::engine::math::{
    MAX_SKIN_BONES, Vector2, Vector3, Vector4, apply_up_axis, dx9_to_world,
};

impl WgpuRenderer {
    /// Creates one sampled material texture with a full mip chain, compressed
    /// to BC7/BC5 when the device supports it.
    pub(super) fn material_texture(
        &self,
        label: &str,
        kind: super::compress::MaterialKind,
        width: u32,
        height: u32,
        rgba: &[u8],
    ) -> (wgpu::Texture, wgpu::TextureView) {
        use super::compress::{self, MaterialKind};
        let compressible =
            self.pipelines.texture_compression && compress::block_aligned(width, height);
        let (format, mips) = if compressible {
            let encoded = compress::compress(kind, width, height, rgba);
            let format = match kind {
                MaterialKind::Diffuse => wgpu::TextureFormat::Bc7RgbaUnormSrgb,
                MaterialKind::Normal => wgpu::TextureFormat::Bc5RgUnorm,
                MaterialKind::Mask => wgpu::TextureFormat::Bc7RgbaUnorm,
            };
            (format, encoded.mips)
        } else {
            let format = match kind {
                MaterialKind::Diffuse => wgpu::TextureFormat::Rgba8UnormSrgb,
                _ => wgpu::TextureFormat::Rgba8Unorm,
            };
            (
                format,
                vec![compress::Mip {
                    width,
                    height,
                    data: rgba.to_vec(),
                }],
            )
        };
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: mips.len() as u32,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        // BC7 and BC5 both use 16 bytes per 4x4 block (BC5 is two BC4
        // halves, one per channel).
        let block_bytes = 16;
        for (level, mip) in mips.iter().enumerate() {
            let (bytes_per_row, rows) = if compressible {
                (mip.width.div_ceil(4) * block_bytes, mip.height.div_ceil(4))
            } else {
                (mip.width * 4, mip.height)
            };

            self.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level: level as u32,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &mip.data,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(bytes_per_row),
                    rows_per_image: Some(rows),
                },
                wgpu::Extent3d {
                    width: mip.width,
                    height: mip.height,
                    depth_or_array_layers: 1,
                },
            );
        }
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        (texture, view)
    }

    /// Uploads every submesh and returns the draw calls for the render pass.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn upload_submeshes(
        &mut self,
        submeshes: &[SubmeshDrawData],
        skin_matrices: &[Mat4],
        cam: &ViewportCamera,
        show_wire: bool,
        wire_opacity: f32,
        is_skinning_enabled: bool,
        visibility_buffer: bool,
    ) -> Vec<super::PreparedDrawCall> {
        while self.submesh_buffers.len() < submeshes.len() {
            self.submesh_buffers.push(CachedSubmeshBuffers {
                wire_buffer: None,
                wire_capacity: 0,
            });
        }

        let mut draw_calls = Vec::with_capacity(submeshes.len());
        let mut material_slots = vec![0u32; submeshes.len()];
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

            let mut material_slot = 0u32;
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
                    let (wgpu_texture, view) = self.material_texture(
                        "Cached Diffuse Texture",
                        super::compress::MaterialKind::Diffuse,
                        t.width,
                        t.height,
                        t.rgba,
                    );
                    let (norm_tex, norm_view) = match sm.normal_texture.as_ref() {
                        Some(n) => {
                            let (tex, view) = self.material_texture(
                                "Cached Normal Texture",
                                super::compress::MaterialKind::Normal,
                                n.width,
                                n.height,
                                n.rgba,
                            );
                            (Some(tex), Some(view))
                        }
                        None => (None, None),
                    };
                    let final_norm_view_ref = norm_view
                        .as_ref()
                        .unwrap_or(&self.pipelines.fallback_normal_view);
                    let (mask_tex, mask_view) = match sm.mask_texture.as_ref() {
                        Some(m) => {
                            let (tex, view) = self.material_texture(
                                "Cached Specular Mask Texture",
                                super::compress::MaterialKind::Mask,
                                m.width,
                                m.height,
                                m.rgba,
                            );
                            (Some(tex), Some(view))
                        }
                        None => (None, None),
                    };
                    let final_mask_view_ref = mask_view
                        .as_ref()
                        .unwrap_or(&self.pipelines.fallback_mask_view);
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
                let cached = self.texture_cache.get(&tex_key).unwrap();
                material_slot = self.bindless.slot(
                    tex_key,
                    &cached._view,
                    cached._normal_view.as_ref(),
                    cached._mask_view.as_ref(),
                    &self.pipelines.fallback_normal_view,
                    &self.pipelines.fallback_mask_view,
                );
                cached.bind_group.clone()
            } else {
                self.pipelines.default_texture_bind_group.clone()
            };
            // With bindless materials the texture is picked per instance, so
            // every textured mesh draw shares one state and batches together.
            // Skinned draws go through the visibility buffer too: the ID
            // stream and the resolve both apply the skin palette.
            let material = 0;
            material_slots[sm_idx] = material_slot;

            // World AABB for the Hi-Z test. Skinned geometry moves with the
            // animation, so its rest-pose box is not trusted.
            let (bounds_min, bounds_max, cullable) = {
                let mut local_min = glam::Vec3::splat(f32::INFINITY);
                let mut local_max = glam::Vec3::splat(f32::NEG_INFINITY);
                for p in sm.positions {
                    let v =
                        apply_up_axis(dx9_to_world(glam::Vec3::new(p.x, p.y, p.z)), cam.up_axis);
                    local_min = local_min.min(v);
                    local_max = local_max.max(v);
                }
                if local_min.is_finite() {
                    let mut world_min = glam::Vec3::splat(f32::INFINITY);
                    let mut world_max = glam::Vec3::splat(f32::NEG_INFINITY);
                    for x in [local_min.x, local_max.x] {
                        for y in [local_min.y, local_max.y] {
                            for z in [local_min.z, local_max.z] {
                                let w = sm.transform.transform_point3(glam::Vec3::new(x, y, z));
                                world_min = world_min.min(w);
                                world_max = world_max.max(w);
                            }
                        }
                    }
                    let skinned = sm.has_skin_data && is_skinning_enabled;
                    (
                        world_min.to_array(),
                        world_max.to_array(),
                        !skinned && world_min.is_finite(),
                    )
                } else {
                    ([0.0; 3], [0.0; 3], false)
                }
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
                material_slot,
                bounds_min,
                bounds_max,
                cullable,
                cutout: sm.cutout,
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
                            | wgpu::BufferUsages::STORAGE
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
                        usage: wgpu::BufferUsages::INDEX
                            | wgpu::BufferUsages::STORAGE
                            | wgpu::BufferUsages::COPY_DST
                            | wgpu::BufferUsages::COPY_SRC,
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
        if visibility_buffer && !all_indices.is_empty() {
            // Expanded position stream for the ID pass: one vec3 per index,
            // in index order, so `vertex_index / 3` is the triangle.
            let id_positions: Vec<[f32; 3]> = all_indices
                .iter()
                .map(|&index| {
                    // Fully placed vertex (Z-up -> Y-up, skinning, up axis):
                    // the ID shader only applies the instance matrix.
                    let vertex = &all_vertices[index as usize];
                    let mut world = dx9_to_world(glam::Vec3::from(vertex.position));
                    if is_skinning_enabled && !skin_matrices.is_empty() {
                        let weights = glam::Vec4::from(vertex.weights);
                        let sum = weights.element_sum();
                        if sum > 0.001 {
                            let bone = |slot: u32| -> Mat4 {
                                skin_matrices
                                    .get(slot as usize)
                                    .copied()
                                    .unwrap_or(Mat4::IDENTITY)
                            };
                            let matrix = bone(vertex.joints[0]) * weights.x
                                + bone(vertex.joints[1]) * weights.y
                                + bone(vertex.joints[2]) * weights.z
                                + bone(vertex.joints[3]) * weights.w;
                            world = matrix.transform_point3(world);
                        }
                    }
                    let world = apply_up_axis(world, cam.up_axis);
                    [world.x, world.y, world.z]
                })
                .collect();
            if id_positions.len() > self.id_position_capacity {
                let cap = id_positions.len().next_power_of_two();
                self.id_position_buffer =
                    Some(self.device.create_buffer(&wgpu::BufferDescriptor {
                        label: Some("Expanded ID Position Buffer"),
                        size: (cap * std::mem::size_of::<[f32; 3]>()) as u64,
                        usage: wgpu::BufferUsages::VERTEX
                            | wgpu::BufferUsages::STORAGE
                            | wgpu::BufferUsages::COPY_DST
                            | wgpu::BufferUsages::COPY_SRC,
                        mapped_at_creation: false,
                    }));
                self.id_position_capacity = cap;
            }
            self.queue.write_buffer(
                self.id_position_buffer
                    .as_ref()
                    .expect("ID position buffer"),
                0,
                bytemuck::cast_slice(&id_positions),
            );
        }
        // Every textured mesh draw now shares one bindless material group;
        // water keeps its classic per-material group (its shader has no
        // per-instance material slot).
        {
            let device = &self.device;
            let layout = &self.pipelines.bindless_texture_bind_group_layout;
            let sampler = &self.pipelines.default_sampler;
            let group = self.bindless.bind_group(device, layout, sampler).clone();
            for dc in &mut draw_calls {
                if dc.textured && !dc.terrain && !dc.water {
                    dc.bind_group = group.clone();
                }
            }
        }
        self.write_instance_matrices(submeshes, &material_slots);
        draw_calls
    }

    /// Draw calls of the frame, reusing the uploaded batch when only the
    /// camera moved. The identity key covers the geometry pointers, their
    /// lengths, the textures and the upload flags, so any content change
    /// forces a full re-upload.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn prepared_draw_calls(
        &mut self,
        submeshes: &[SubmeshDrawData],
        skin_matrices: &[Mat4],
        cam: &ViewportCamera,
        show_wire: bool,
        wire_opacity: f32,
        is_skinning_enabled: bool,
        visibility_buffer: bool,
    ) -> Vec<super::PreparedDrawCall> {
        // CPU skinning rewrites the vertices from the matrices every frame, so
        // those frames are never cached.
        let cpu_skinning = is_skinning_enabled
            && !skin_matrices.is_empty()
            && submeshes.iter().any(|sm| sm.has_skin_data);
        let key = (!cpu_skinning).then(|| {
            submesh_upload_key(
                submeshes,
                cam,
                show_wire,
                wire_opacity,
                is_skinning_enabled,
                visibility_buffer,
            )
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
            let mut material_slots = vec![0u32; submeshes.len()];
            for call in &calls {
                material_slots[call.instance as usize] = call.material_slot;
            }
            self.write_instance_matrices(submeshes, &material_slots);
            return calls;
        }
        let draw_calls = self.upload_submeshes(
            submeshes,
            skin_matrices,
            cam,
            show_wire,
            wire_opacity,
            is_skinning_enabled,
            visibility_buffer,
        );
        if let Some(key) = key {
            self.submesh_upload_key = Some(key);
            self.draw_call_cache = draw_calls.clone();
        }
        draw_calls
    }
    /// Writes one matrix per submesh into the instance buffer (64 bytes per
    /// draw), growing it when needed. The material slot rides in `i3.w`:
    /// the affine transform only scales the discarded clip-space w with it.
    fn write_instance_matrices(&mut self, submeshes: &[SubmeshDrawData], material_slots: &[u32]) {
        let mut columns: Vec<[f32; 4]> = Vec::with_capacity(submeshes.len() * 4);
        for (index, submesh) in submeshes.iter().enumerate() {
            let mut cols = submesh.transform.to_cols_array_2d();
            cols[3][3] = f32::from_bits(material_slots.get(index).copied().unwrap_or(0));
            columns.extend_from_slice(&cols);
        }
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
                    | wgpu::BufferUsages::STORAGE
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
    visibility_buffer: bool,
) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    cam.up_axis.hash(&mut hasher);
    show_wire.hash(&mut hasher);
    wire_opacity.to_bits().hash(&mut hasher);
    is_skinning_enabled.hash(&mut hasher);
    visibility_buffer.hash(&mut hasher);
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
                false,
                false
            ),
            submesh_upload_key(
                &[make(&remap_b, &positions, &indices)],
                &cam,
                false,
                1.0,
                false,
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

impl BindlessTextures {
    /// A registry whose slot 0 is the neutral fallback material.
    pub(super) fn new(
        capacity: u32,
        diffuse: &wgpu::TextureView,
        normal: &wgpu::TextureView,
        mask: &wgpu::TextureView,
    ) -> Self {
        Self {
            capacity,
            slot_of: std::collections::HashMap::new(),
            diffuse: vec![diffuse.clone()],
            normal: vec![normal.clone()],
            mask: vec![mask.clone()],
            bind_group: None,
            dirty: true,
            overflow_warned: false,
        }
    }

    /// Slot of a material, appending its textures on first use. Slot 0 (the
    /// fallback material) is returned when the arrays are full.
    fn slot(
        &mut self,
        key: super::TextureKey,
        diffuse: &wgpu::TextureView,
        normal: Option<&wgpu::TextureView>,
        mask: Option<&wgpu::TextureView>,
        fallback_normal: &wgpu::TextureView,
        fallback_mask: &wgpu::TextureView,
    ) -> u32 {
        if let Some(&slot) = self.slot_of.get(&key) {
            return slot;
        }
        if self.diffuse.len() as u32 >= self.capacity {
            if !self.overflow_warned {
                self.overflow_warned = true;
                crate::debug_log(
                    "textures",
                    "warn",
                    &format!(
                        "bindless material array full ({} slots), reusing the fallback material",
                        self.capacity
                    ),
                );
            }
            return 0;
        }
        let slot = self.diffuse.len() as u32;
        self.slot_of.insert(key, slot);
        self.diffuse.push(diffuse.clone());
        self.normal.push(normal.unwrap_or(fallback_normal).clone());
        self.mask.push(mask.unwrap_or(fallback_mask).clone());
        self.dirty = true;
        slot
    }

    /// The material bind group, rebuilt after new slots were appended.
    pub(super) fn bind_group(
        &mut self,
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        sampler: &wgpu::Sampler,
    ) -> &wgpu::BindGroup {
        if self.dirty || self.bind_group.is_none() {
            let diffuse: Vec<&wgpu::TextureView> = self.diffuse.iter().collect();
            let normal: Vec<&wgpu::TextureView> = self.normal.iter().collect();
            let mask: Vec<&wgpu::TextureView> = self.mask.iter().collect();
            self.bind_group = Some(device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Bindless Material Bind Group"),
                layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureViewArray(&diffuse),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::TextureViewArray(&normal),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::Sampler(sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 4,
                        resource: wgpu::BindingResource::TextureViewArray(&mask),
                    },
                ],
            }));
            self.dirty = false;
        }
        self.bind_group.as_ref().unwrap()
    }

    /// Drops every material except the fallback slot.
    pub(super) fn reset(&mut self) {
        self.slot_of.clear();
        self.diffuse.truncate(1);
        self.normal.truncate(1);
        self.mask.truncate(1);
        self.bind_group = None;
        self.dirty = true;
    }
}
