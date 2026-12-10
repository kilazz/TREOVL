mod ao_temporal;
pub mod camera;
mod compress;
pub mod cortao;
mod dds;
mod frame;
pub mod gizmo;
pub mod grid;
pub mod hdri;
mod pass;
pub mod pipelines;
mod point_shadow;
mod ssr;
pub mod targets;
pub mod texture;
mod upload;

pub use camera::{ViewportCamera, look_at_rh, perspective_rh_zo};
pub use gizmo::build_gpu_gizmo_vertices;
pub use grid::build_gpu_grid_vertices;
pub use texture::TextureData;
pub use upload::map_palette_slot;

use anyhow::{Context, Result, bail};
use std::collections::HashMap;
use std::time::Instant;
use texture::RgbaBuffer;

/// Convert TREOVL geometry skin matrices to the renderer's `BonesUniform`.
///
/// Geometry stores row-vector matrices with the translation in the last row,
/// while the mesh shader multiplies `matrix * vec4(position, 1)` and converts
/// the Z-up chunk space to Y-up before skinning. The conversion transposes the
/// row-vector matrix and conjugates it with the Z-up -> Y-up axis swap, so the
/// result can be written into `BonesUniform.matrices` unchanged.
pub fn geometry_skin_palette(
    matrices: &[treovl_core::engine::assets::geometry::Mat4],
) -> Vec<glam::Mat4> {
    // (x, y, z) -> (x, -z, y): maps Z-up chunk space into the Y-up render space.
    let axis = glam::Mat4::from_cols_array(&[
        1.0, 0.0, 0.0, 0.0, //
        0.0, 0.0, 1.0, 0.0, //
        0.0, -1.0, 0.0, 0.0, //
        0.0, 0.0, 0.0, 1.0,
    ]);
    matrices
        .iter()
        .map(|matrix| {
            let rows = matrix.m;
            // Column 0 is the original row 0: this is the transpose that turns
            // the game's row-vector matrix into a column-vector matrix.
            let column_major = glam::Mat4::from_cols_array(&[
                rows[0][0], rows[0][1], rows[0][2], rows[0][3], rows[1][0], rows[1][1], rows[1][2],
                rows[1][3], rows[2][0], rows[2][1], rows[2][2], rows[2][3], rows[3][0], rows[3][1],
                rows[3][2], rows[3][3],
            ]);
            axis * column_major * axis.transpose()
        })
        .collect()
}

#[cfg(test)]
mod mip_chain_tests {
    use super::build_mip_chain;

    #[test]
    fn mip_chain_halves_and_averages() {
        // 4x4 checker of black and white pixels.
        let mut rgba = vec![0u8; 4 * 4 * 4];
        for y in 0..4usize {
            for x in 0..4usize {
                let v = if (x + y) % 2 == 0 { 255 } else { 0 };
                let i = (y * 4 + x) * 4;
                rgba[i..i + 3].fill(v);
                rgba[i + 3] = 255;
            }
        }
        let mips = build_mip_chain(&rgba, 4, 4);
        assert_eq!(mips.len(), 3);
        assert_eq!((mips[1].0, mips[1].1), (2, 2));
        assert_eq!((mips[2].0, mips[2].1), (1, 1));
        // two black and two white texels average to 127 in every channel
        assert!(
            mips[1]
                .2
                .chunks(4)
                .all(|texel| texel[..3].iter().all(|c| *c == 127))
        );
    }

    #[test]
    fn mip_chain_rejects_short_data() {
        assert!(build_mip_chain(&[0; 4], 4, 4).is_empty());
        assert!(build_mip_chain(&[], 0, 0).is_empty());
    }
}

#[cfg(test)]
mod geometry_palette_tests {
    use super::geometry_skin_palette;
    use treovl_core::engine::assets::geometry::Mat4 as GeometryMatrix;

    #[test]
    fn palette_applies_the_game_translation_in_y_up_space() {
        let mut matrix = GeometryMatrix::identity();
        matrix.m[3][0] = 2.0;
        matrix.m[3][1] = 3.0;
        matrix.m[3][2] = 4.0;
        let palette = geometry_skin_palette(&[matrix]);
        // Z-up (2, 3, 4) becomes Y-up (2, -4, 3).
        let point = palette[0].transform_point3(glam::Vec3::new(2.0, -4.0, 3.0));
        assert!((point - glam::Vec3::new(4.0, -8.0, 6.0)).length() < 1e-5);
    }

    #[test]
    fn palette_matches_geometry_skinning_for_a_y_up_vertex() {
        let mut rotation = GeometryMatrix::identity();
        // 90 degrees around Z in row-vector convention.
        rotation.m[0][0] = 0.0;
        rotation.m[0][1] = 1.0;
        rotation.m[1][0] = -1.0;
        rotation.m[1][1] = 0.0;
        rotation.m[3][2] = 5.0;
        let palette = geometry_skin_palette(&[rotation])[0];
        // Raw Z-up vertex (x=1, y=0, z=0) -> shader input (1, 0, 0).
        let skinned = palette.transform_point3(glam::Vec3::new(1.0, 0.0, 0.0));
        // The same matrix in TREOVL's row-vector form gives (0, 1, 5) Z-up,
        // which is (0, -5, 1) after the axis swap.
        assert!((skinned - glam::Vec3::new(0.0, -5.0, 1.0)).length() < 1e-5);
    }

    fn options(size: (u32, u32)) -> crate::RenderOptions {
        crate::RenderOptions {
            is_skinning_enabled: true,
            show_grid: false,
            show_axes: false,
            show_wire: false,
            visibility_buffer: false,
            show_xray: false,
            skin_debug: false,
            smooth_weights: false,
            shadows: false,
            ao: false,
            ssr_strength: 0.0,
            far_plane: 100.0,
            skin_debug_bone: None,
            surface_wire: false,
            wire_opacity: 1.0,
            brightness: 1.0,
            light_set: 0,
            point_lights: [crate::PointLight::default(); 8],
            point_light_count: 0,
            debug_view: 0,
            size,
            bounds_min: [-10.0; 3],
            bounds_max: [10.0; 3],
            lightmap_uv: [1.0, 1.0, 0.0, 0.0],
            lightmap_extra: [0.0, 1.0, 0.0, 0.0],
            mask_debug0: [0.0; 4],
            mask_debug1: [0.0; 4],
            tile_debug0: [0.0; 4],
            tile_debug1: [0.0; 4],
            lighting: crate::SceneLighting {
                // Exercise the sky pass in every render test: it draws before
                // the geometry with the pass's three colour attachments.
                sky_enabled: true,
                sky: {
                    let mut sky = [[0.0f32; 4]; 40];
                    sky[0] = [0.2, 0.4, 0.8, 1.0];
                    sky[39] = [0.05, 0.1, 0.3, 1.0];
                    sky
                },
                ..Default::default()
            },
            time: 0.0,
            terrain_grid: [0.0; 4],
        }
    }

    /// A device with the limits the application requests, or None when the
    /// environment has no adapter.
    fn test_device() -> Option<(wgpu::Device, wgpu::Queue)> {
        // Match the application's device limits; the CORTAO prepass needs
        // eight storage textures per compute stage.
        let instance = wgpu::Instance::default();
        let adapter =
            match pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: None,
                force_fallback_adapter: false,
                apply_limit_buckets: false,
            })) {
                Ok(adapter) => adapter,
                Err(_) => return None, // No GPU adapter in this environment.
            };
        if !adapter
            .features()
            .contains(wgpu::Features::TEXTURE_FORMAT_16BIT_NORM)
        {
            return None;
        }
        // Bindless materials need texture binding arrays; skip the GPU tests
        // on adapters without them (the app itself requires them).
        let bindless = wgpu::Features::TEXTURE_BINDING_ARRAY
            | wgpu::Features::SAMPLED_TEXTURE_AND_STORAGE_BUFFER_ARRAY_NON_UNIFORM_INDEXING
            | wgpu::Features::PARTIALLY_BOUND_BINDING_ARRAY;
        if !adapter.features().contains(bindless) {
            return None;
        }
        // Request the multi-draw prototype feature too when the adapter has
        // it, so the indirect path is exercised by the render test.
        let required_features = wgpu::Features::TEXTURE_FORMAT_16BIT_NORM
            | bindless
            | (adapter.features()
                & (wgpu::Features::INDIRECT_FIRST_INSTANCE
                    | wgpu::Features::TEXTURE_COMPRESSION_BC
                    | wgpu::Features::MULTI_DRAW_INDIRECT_COUNT));
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            required_features,
            required_limits: wgpu::Limits {
                max_storage_textures_per_shader_stage: 8,
                max_binding_array_elements_per_shader_stage:
                    adapter.limits().max_binding_array_elements_per_shader_stage,
                ..wgpu::Limits::default()
            },
            ..Default::default()
        }))
        .ok()?;
        Some((device, queue))
    }

    #[test]
    fn renders_a_gpu_frame_with_a_geometry_skin_palette() {
        use treovl_core::engine::math::{Vector3, Vector4};

        let Some((device, queue)) = test_device() else {
            return;
        };
        let Ok(mut renderer) = crate::WgpuRenderer::new_with_device(device, queue) else {
            return;
        };

        let positions = [
            Vector3 {
                x: -1.0,
                y: -1.0,
                z: 0.0,
            },
            Vector3 {
                x: 1.0,
                y: -1.0,
                z: 0.0,
            },
            Vector3 {
                x: 0.0,
                y: 1.0,
                z: 0.0,
            },
        ];
        let normals = [Vector3 {
            x: 0.0,
            y: 0.0,
            z: 1.0,
        }; 3];
        let tangents = [Vector4::default(); 3];
        let uvs = [treovl_core::engine::math::Vector2::default(); 3];
        let joints = [[0u16; 4]; 3];
        let weights = [Vector4 {
            x: 1.0,
            y: 0.0,
            z: 0.0,
            w: 0.0,
        }; 3];
        let indices = [0u32, 1, 2];
        let submesh = crate::SubmeshDrawData {
            positions: &positions,
            indices: &indices,
            normals: &normals,
            tangents: &tangents,
            uvs: &uvs,
            joints: &joints,
            weights: &weights,
            has_skin_data: true,
            is_terrain: false,
            joint_remap: None,
            texture: None,
            normal_texture: None,
            mask_texture: None,
            blend: false,
            water: false,
            visible: true,
            cutout: false,
            colors: &[],
            transform: glam::Mat4::IDENTITY,
        };
        let camera = crate::ViewportCamera {
            lighting_mode: 2, // Unlit: the palette result is visible directly.
            ..Default::default()
        };
        let size = (96, 96);
        let submeshes = [submesh];
        let target = renderer.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Geometry Palette Test Target"),
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = target.create_view(&Default::default());
        let read = |renderer: &mut crate::WgpuRenderer, matrices: &[GeometryMatrix]| {
            renderer.render_to_view(
                &submeshes,
                &[],
                &crate::geometry_skin_palette(matrices),
                options(size),
                &camera,
                &view,
            );
            let stride = (size.0 * 4).div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
                * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
            let buffer = renderer.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Geometry Palette Readback"),
                size: (stride * size.1) as u64,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            let mut encoder =
                renderer
                    .device
                    .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                        label: Some("Geometry Palette Readback Encoder"),
                    });
            encoder.copy_texture_to_buffer(
                target.as_image_copy(),
                wgpu::TexelCopyBufferInfo {
                    buffer: &buffer,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(stride),
                        rows_per_image: Some(size.1),
                    },
                },
                wgpu::Extent3d {
                    width: size.0,
                    height: size.1,
                    depth_or_array_layers: 1,
                },
            );
            let submission = renderer.queue.submit(std::iter::once(encoder.finish()));
            let slice = buffer.slice(..);
            let (tx, rx) = std::sync::mpsc::channel();
            slice.map_async(wgpu::MapMode::Read, move |result| {
                let _ = tx.send(result);
            });
            renderer
                .device
                .poll(wgpu::PollType::Wait {
                    submission_index: submission,
                    timeout: None,
                })
                .expect("poll");
            rx.recv().expect("map channel").expect("map");
            let data = slice.get_mapped_range().expect("mapped range").to_vec();
            buffer.unmap();
            data
        };
        let rest = read(&mut renderer, &[GeometryMatrix::identity()]);
        let mut moved_matrix = GeometryMatrix::identity();
        moved_matrix.m[3][0] = 1.0;
        let moved = read(&mut renderer, &[moved_matrix]);
        assert_eq!(rest.len(), moved.len());
        assert!(
            rest != moved,
            "a geometry skin-matrix translation did not change the GPU frame"
        );
    }

    #[test]
    fn instanced_parts_are_drawn_at_their_matrices() {
        use treovl_core::engine::math::{Vector2, Vector3, Vector4};

        let Some((device, queue)) = test_device() else {
            return;
        };
        let Ok(mut renderer) = crate::WgpuRenderer::new_with_device(device, queue) else {
            return;
        };
        let size = (128u32, 64u32);
        let positions = [
            Vector3 {
                x: -0.8,
                y: -0.8,
                z: 0.0,
            },
            Vector3 {
                x: 0.8,
                y: -0.8,
                z: 0.0,
            },
            Vector3 {
                x: 0.0,
                y: 0.8,
                z: 0.0,
            },
        ];
        let normals = [Vector3 {
            x: 0.0,
            y: 0.0,
            z: 1.0,
        }; 3];
        let tangents = [Vector4::default(); 3];
        let uvs = [Vector2::default(); 3];
        let joints = [[0u16; 4]; 3];
        let weights = [Vector4::default(); 3];
        let indices = [0u32, 1, 2];
        // The same shared geometry drawn at two places.
        let part = |x: f32| crate::SubmeshDrawData {
            positions: &positions,
            indices: &indices,
            normals: &normals,
            tangents: &tangents,
            uvs: &uvs,
            joints: &joints,
            weights: &weights,
            has_skin_data: false,
            is_terrain: false,
            joint_remap: None,
            texture: None,
            normal_texture: None,
            mask_texture: None,
            blend: false,
            water: false,
            visible: true,
            cutout: false,
            colors: &[],
            transform: glam::Mat4::from_translation(glam::Vec3::new(x, 0.0, 0.0)),
        };
        let camera = crate::ViewportCamera {
            distance: 10.0,
            lighting_mode: 2, // Unlit
            ..Default::default()
        };
        let target = renderer.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Instancing Test Target"),
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = target.create_view(&Default::default());
        let stride = (size.0 * 4).div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
            * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let (left, right, both) = {
            let mut render = |submeshes: &[crate::SubmeshDrawData]| -> Vec<u8> {
                renderer.render_to_view(submeshes, &[], &[], options(size), &camera, &view);
                let buffer = renderer.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("Instancing Readback"),
                    size: (stride * size.1) as u64,
                    usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                    mapped_at_creation: false,
                });
                let mut encoder =
                    renderer
                        .device
                        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                            label: Some("Instancing Readback Encoder"),
                        });
                encoder.copy_texture_to_buffer(
                    target.as_image_copy(),
                    wgpu::TexelCopyBufferInfo {
                        buffer: &buffer,
                        layout: wgpu::TexelCopyBufferLayout {
                            offset: 0,
                            bytes_per_row: Some(stride),
                            rows_per_image: Some(size.1),
                        },
                    },
                    wgpu::Extent3d {
                        width: size.0,
                        height: size.1,
                        depth_or_array_layers: 1,
                    },
                );
                renderer.queue.submit(std::iter::once(encoder.finish()));
                let slice = buffer.slice(..);
                let (tx, rx) = std::sync::mpsc::channel();
                slice.map_async(wgpu::MapMode::Read, move |result| {
                    let _ = tx.send(result);
                });
                renderer
                    .device
                    .poll(wgpu::PollType::Wait {
                        submission_index: None,
                        timeout: None,
                    })
                    .expect("poll");
                rx.recv().expect("map channel").expect("map");
                let data = slice.get_mapped_range().expect("mapped range").to_vec();
                buffer.unmap();
                data
            };
            (
                render(&[part(-3.0)]),
                render(&[part(3.0)]),
                render(&[part(-3.0), part(3.0)]),
            )
        };
        // The instance translation must change the frame; the two placements
        // are the only difference between the renders.
        assert!(
            left != right,
            "the instance translation did not change the frame"
        );
        assert!(both != left, "a second instance did not change the frame");

        // The uploaded matrices carry the translations in their last column.
        {
            let source = renderer.instance_buffer.as_ref().expect("instance buffer");
            let readback = renderer.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Instance Matrix Readback"),
                size: 128,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            let mut encoder =
                renderer
                    .device
                    .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                        label: Some("Instance Matrix Readback Encoder"),
                    });
            encoder.copy_buffer_to_buffer(source, 0, &readback, 0, 128);
            renderer.queue.submit(std::iter::once(encoder.finish()));
            let slice = readback.slice(..);
            let (tx, rx) = std::sync::mpsc::channel();
            slice.map_async(wgpu::MapMode::Read, move |result| {
                let _ = tx.send(result);
            });
            renderer
                .device
                .poll(wgpu::PollType::Wait {
                    submission_index: None,
                    timeout: None,
                })
                .expect("poll");
            rx.recv().expect("map channel").expect("map");
            let data = slice.get_mapped_range().expect("mapped range").to_vec();
            readback.unmap();
            let column3 = |slot: usize| -> Vec<f32> {
                data[slot * 64 + 48..slot * 64 + 64]
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|c| f32::from_le_bytes(*c))
                    .collect()
            };
            // i3.w carries the bindless material slot; these submeshes have no
            // texture, so they use the fallback slot 0.
            assert_eq!(&column3(0)[..3], &[-3.0, 0.0, 0.0], "first instance matrix");
            assert_eq!(column3(0)[3].to_bits(), 0, "first material slot");
            assert_eq!(&column3(1)[..3], &[3.0, 0.0, 0.0], "second instance matrix");
            assert_eq!(column3(1)[3].to_bits(), 0, "second material slot");
        }
    }

    /// Two draws of the same geometry with different textures must sample
    /// different array elements: the material slot travels in the instance
    /// data, not in a per-draw bind group.
    #[test]
    fn different_materials_sample_different_textures() {
        use treovl_core::engine::math::{Vector2, Vector3, Vector4};

        let Some((device, queue)) = test_device() else {
            return;
        };
        let Ok(mut renderer) = crate::WgpuRenderer::new_with_device(device, queue) else {
            return;
        };

        let positions = [
            Vector3 {
                x: -1.0,
                y: -1.0,
                z: 0.0,
            },
            Vector3 {
                x: 1.0,
                y: -1.0,
                z: 0.0,
            },
            Vector3 {
                x: 0.0,
                y: 1.0,
                z: 0.0,
            },
        ];
        let normals = [Vector3 {
            x: 0.0,
            y: 0.0,
            z: 1.0,
        }; 3];
        let tangents = [Vector4::default(); 3];
        let uvs = [Vector2 { x: 0.5, y: 0.5 }; 3];
        let joints = [[0u16; 4]; 3];
        let weights = [Vector4 {
            x: 1.0,
            y: 0.0,
            z: 0.0,
            w: 0.0,
        }; 3];
        let indices = [0u32, 1, 2];

        static RED: [u8; 4] = [255, 0, 0, 255];
        static GREEN: [u8; 4] = [0, 255, 0, 255];
        let submesh = |rgba: &'static [u8]| crate::SubmeshDrawData {
            positions: &positions,
            indices: &indices,
            normals: &normals,
            tangents: &tangents,
            uvs: &uvs,
            joints: &joints,
            weights: &weights,
            has_skin_data: false,
            is_terrain: false,
            joint_remap: None,
            texture: Some(crate::TextureData {
                width: 1,
                height: 1,
                rgba,
            }),
            normal_texture: None,
            mask_texture: None,
            blend: false,
            water: false,
            visible: true,
            cutout: false,
            colors: &[],
            transform: glam::Mat4::IDENTITY,
        };

        let camera = crate::ViewportCamera {
            lighting_mode: 2, // Unlit: the texel reaches the target unchanged.
            ..Default::default()
        };
        let size = (64, 64);
        let target = renderer.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Bindless Material Test Target"),
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = target.create_view(&Default::default());
        let read = |renderer: &mut crate::WgpuRenderer, rgba: &'static [u8]| -> Vec<u8> {
            let submeshes = [submesh(rgba)];
            renderer.render_to_view(&submeshes, &[], &[], options(size), &camera, &view);
            let stride = (size.0 * 4).div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
                * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
            let buffer = renderer.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Bindless Material Readback"),
                size: (stride * size.1) as u64,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            let mut encoder =
                renderer
                    .device
                    .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                        label: Some("Bindless Material Readback Encoder"),
                    });
            encoder.copy_texture_to_buffer(
                target.as_image_copy(),
                wgpu::TexelCopyBufferInfo {
                    buffer: &buffer,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(stride),
                        rows_per_image: Some(size.1),
                    },
                },
                wgpu::Extent3d {
                    width: size.0,
                    height: size.1,
                    depth_or_array_layers: 1,
                },
            );
            let submission = renderer.queue.submit(std::iter::once(encoder.finish()));
            let slice = buffer.slice(..);
            let (tx, rx) = std::sync::mpsc::channel();
            slice.map_async(wgpu::MapMode::Read, move |result| {
                let _ = tx.send(result);
            });
            renderer
                .device
                .poll(wgpu::PollType::Wait {
                    submission_index: submission,
                    timeout: None,
                })
                .expect("poll");
            rx.recv().expect("map channel").expect("map");
            let data = slice.get_mapped_range().expect("mapped range").to_vec();
            buffer.unmap();
            data
        };
        let red_frame = read(&mut renderer, &RED);
        let green_frame = read(&mut renderer, &GREEN);
        // The triangle covers the centre of the target; sRGB red is
        // (255, 0, 0) and green (0, 255, 0) in the readback.
        let is_red = |p: &[u8]| p[0] > 200 && p[1] < 60 && p[2] < 60;
        let is_green = |p: &[u8]| p[1] > 200 && p[0] < 60 && p[2] < 60;
        assert!(
            red_frame.as_chunks::<4>().0.iter().any(|p| is_red(p)),
            "the red material never reached the target"
        );
        assert!(
            green_frame.as_chunks::<4>().0.iter().any(|p| is_green(p)),
            "the green material never reached the target"
        );
        assert!(
            !red_frame.as_chunks::<4>().0.iter().any(|p| is_green(p)),
            "the red draw sampled the green texture"
        );
        assert!(
            !green_frame.as_chunks::<4>().0.iter().any(|p| is_red(p)),
            "the green draw sampled the red texture"
        );
    }

    /// The visibility buffer path must rasterize IDs and resolve the texture:
    /// the same triangle that is red in forward rendering is red here too.
    #[test]
    fn visibility_buffer_resolves_textured_geometry() {
        use treovl_core::engine::math::{Vector2, Vector3, Vector4};

        let Some((device, queue)) = test_device() else {
            return;
        };
        let Ok(mut renderer) = crate::WgpuRenderer::new_with_device(device, queue) else {
            return;
        };

        let positions = [
            Vector3 {
                x: -1.0,
                y: -1.0,
                z: 0.0,
            },
            Vector3 {
                x: 1.0,
                y: -1.0,
                z: 0.0,
            },
            Vector3 {
                x: 0.0,
                y: 1.0,
                z: 0.0,
            },
        ];
        let normals = [Vector3 {
            x: 0.0,
            y: 0.0,
            z: 1.0,
        }; 3];
        let tangents = [Vector4::default(); 3];
        let uvs = [Vector2 { x: 0.5, y: 0.5 }; 3];
        let joints = [[0u16; 4]; 3];
        let weights = [Vector4 {
            x: 1.0,
            y: 0.0,
            z: 0.0,
            w: 0.0,
        }; 3];
        let indices = [0u32, 1, 2];
        // 8x8 so the texture is block aligned and goes through BC7.
        let red = [255u8, 0, 0, 255].repeat(64);
        let submeshes = [crate::SubmeshDrawData {
            positions: &positions,
            indices: &indices,
            normals: &normals,
            tangents: &tangents,
            uvs: &uvs,
            joints: &joints,
            weights: &weights,
            has_skin_data: true,
            is_terrain: false,
            joint_remap: None,
            texture: Some(crate::TextureData {
                width: 8,
                height: 8,
                rgba: &red,
            }),
            normal_texture: None,
            mask_texture: None,
            blend: false,
            water: false,
            visible: true,
            cutout: false,
            colors: &[],
            transform: glam::Mat4::IDENTITY,
        }];
        let camera = crate::ViewportCamera {
            lighting_mode: 2,
            ..Default::default()
        };
        let size = (64, 64);
        let target = renderer.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Visibility Buffer Test Target"),
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = target.create_view(&Default::default());
        let read = |renderer: &mut crate::WgpuRenderer,
                    visibility_buffer: bool,
                    matrices: &[GeometryMatrix]|
         -> Vec<u8> {
            let mut opts = options(size);
            opts.visibility_buffer = visibility_buffer;
            renderer.render_to_view(
                &submeshes,
                &[],
                &crate::geometry_skin_palette(matrices),
                opts,
                &camera,
                &view,
            );
            let stride = (size.0 * 4).div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
                * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
            let buffer = renderer.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Visibility Buffer Readback"),
                size: (stride * size.1) as u64,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            let mut encoder =
                renderer
                    .device
                    .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                        label: Some("Visibility Buffer Readback Encoder"),
                    });
            encoder.copy_texture_to_buffer(
                target.as_image_copy(),
                wgpu::TexelCopyBufferInfo {
                    buffer: &buffer,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(stride),
                        rows_per_image: Some(size.1),
                    },
                },
                wgpu::Extent3d {
                    width: size.0,
                    height: size.1,
                    depth_or_array_layers: 1,
                },
            );
            let submission = renderer.queue.submit(std::iter::once(encoder.finish()));
            let slice = buffer.slice(..);
            let (tx, rx) = std::sync::mpsc::channel();
            slice.map_async(wgpu::MapMode::Read, move |result| {
                let _ = tx.send(result);
            });
            renderer
                .device
                .poll(wgpu::PollType::Wait {
                    submission_index: submission,
                    timeout: None,
                })
                .expect("poll");
            rx.recv().expect("map channel").expect("map");
            let data = slice.get_mapped_range().expect("mapped range").to_vec();
            buffer.unmap();
            data
        };
        let is_red = |p: &[u8]| p[0] > 200 && p[1] < 60 && p[2] < 60;
        let forward = read(&mut renderer, false, &[GeometryMatrix::identity()]);
        let visibility = read(&mut renderer, true, &[GeometryMatrix::identity()]);
        assert!(
            forward.as_chunks::<4>().0.iter().any(|p| is_red(p)),
            "forward reference did not draw the triangle"
        );
        assert!(
            visibility.as_chunks::<4>().0.iter().any(|p| is_red(p)),
            "the visibility buffer path did not resolve the material"
        );
        // Skinning in the resolve: a bone translation must change the frame.
        let rest = read(&mut renderer, true, &[GeometryMatrix::identity()]);
        let mut moved_matrix = GeometryMatrix::identity();
        moved_matrix.m[3][0] = 1.0;
        let moved = read(&mut renderer, true, &[moved_matrix]);
        assert!(
            rest != moved,
            "the skin palette did not move the visibility-buffer frame"
        );
        // The hardware and compute rasterizers must agree: force each side of
        // the hybrid split and compare the shaded result of the same triangle.
        renderer.set_hybrid_threshold(0.0);
        let hardware = read(&mut renderer, true, &[GeometryMatrix::identity()]);
        renderer.set_hybrid_threshold(f32::MAX);
        let computed = read(&mut renderer, true, &[GeometryMatrix::identity()]);
        let red_count = |frame: &[u8]| {
            frame
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|p| p[0] > 200 && p[1] < 60 && p[2] < 60)
                .count()
        };
        let hardware_red = red_count(&hardware);
        let compute_red = red_count(&computed);
        assert!(hardware_red > 0, "the hardware ID pass drew nothing");
        assert!(compute_red > 0, "the compute rasterizer drew nothing");
        let difference = hardware_red.abs_diff(compute_red);
        assert!(
            difference * 10 < hardware_red,
            "the rasterizers disagree: hardware {hardware_red}, compute {compute_red}"
        );
        if renderer.pipelines.texture_compression {
            let format = renderer
                .texture_cache
                .values()
                .next()
                .expect("cached texture")
                ._texture
                .format();
            assert_eq!(
                format,
                wgpu::TextureFormat::Bc7RgbaUnormSrgb,
                "the diffuse texture was not BC7 compressed"
            );
        }
    }

    #[test]
    fn material_textures_upload_for_every_size_shape() {
        let Some((device, queue)) = test_device() else {
            return;
        };
        let Ok(renderer) = crate::WgpuRenderer::new_with_device(device, queue) else {
            return;
        };
        for (width, height) in [
            (1u32, 1u32),
            (2, 2),
            (3, 3),
            (4, 4),
            (5, 5),
            (6, 6),
            (8, 8),
            (12, 12),
            (16, 16),
            (20, 20),
            (4, 8),
            (8, 4),
            (12, 4),
            (4, 12),
            (6, 8),
            (8, 6),
            (64, 64),
            (100, 100),
        ] {
            let rgba: Vec<u8> = (0..(width * height * 4)).map(|i| (i % 251) as u8).collect();
            for kind in [
                crate::compress::MaterialKind::Diffuse,
                crate::compress::MaterialKind::Normal,
                crate::compress::MaterialKind::Mask,
            ] {
                crate::debug_log(
                    "textures",
                    "trace",
                    &format!("uploading {width}x{height} {kind:?}"),
                );
                let _ = renderer.material_texture("size test", kind, width, height, &rgba);
            }
        }
    }

    /// Copies a GPU buffer into a CPU vector (test readback).
    fn read_buffer(renderer: &crate::WgpuRenderer, buffer: &wgpu::Buffer, size: u64) -> Vec<u8> {
        let readback = renderer.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Test Buffer Readback"),
            size,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = renderer
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Test Buffer Readback Encoder"),
            });
        encoder.copy_buffer_to_buffer(buffer, 0, &readback, 0, size);
        renderer.queue.submit(std::iter::once(encoder.finish()));
        let slice = readback.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |result| {
            let _ = tx.send(result);
        });
        renderer
            .device
            .poll(wgpu::PollType::Wait {
                submission_index: None,
                timeout: None,
            })
            .expect("poll");
        rx.recv().expect("map channel").expect("map");
        let data = slice.get_mapped_range().expect("mapped range").to_vec();
        readback.unmap();
        data
    }

    /// A draw fully behind a bigger one must get a zero index count from the
    /// Hi-Z test, and the compaction pass must drop it from its region.
    #[test]
    fn hiz_occlusion_zeroes_hidden_draw_args() {
        use treovl_core::engine::math::Vector3;

        let Some((device, queue)) = test_device() else {
            return;
        };
        let Ok(mut renderer) = crate::WgpuRenderer::new_with_device(device, queue) else {
            return;
        };
        if !renderer.supports_multi_draw() {
            return;
        }

        fn make<'a>(
            positions: &'a [Vector3],
            indices: &'a [u32],
            transform: glam::Mat4,
        ) -> crate::SubmeshDrawData<'a> {
            crate::SubmeshDrawData {
                positions,
                indices,
                normals: &[],
                tangents: &[],
                uvs: &[],
                joints: &[],
                weights: &[],
                has_skin_data: false,
                is_terrain: false,
                joint_remap: None,
                texture: None,
                normal_texture: None,
                mask_texture: None,
                blend: false,
                water: false,
                visible: true,
                cutout: false,
                colors: &[],
                transform,
            }
        }

        // A huge vertical quad at z = 0 fills the view, and a small one sits
        // two units behind it: the second is entirely hidden from the camera.
        let big = [
            Vector3 {
                x: -8.0,
                y: 0.0,
                z: -8.0,
            },
            Vector3 {
                x: 8.0,
                y: 0.0,
                z: -8.0,
            },
            Vector3 {
                x: 8.0,
                y: 0.0,
                z: 8.0,
            },
            Vector3 {
                x: -8.0,
                y: 0.0,
                z: 8.0,
            },
        ];
        let small = [
            Vector3 {
                x: -0.5,
                y: 0.0,
                z: -0.5,
            },
            Vector3 {
                x: 0.5,
                y: 0.0,
                z: -0.5,
            },
            Vector3 {
                x: 0.5,
                y: 0.0,
                z: 0.5,
            },
            Vector3 {
                x: -0.5,
                y: 0.0,
                z: 0.5,
            },
        ];
        let indices = [0u32, 1, 2, 0, 2, 3];
        let submeshes = [
            make(&big, &indices, glam::Mat4::IDENTITY),
            make(
                &small,
                &indices,
                glam::Mat4::from_translation(glam::Vec3::new(0.0, 0.0, -2.0)),
            ),
        ];
        let size = (128u32, 128u32);
        let target = renderer.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Hi-Z Test Target"),
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = target.create_view(&Default::default());
        renderer.render_to_view(
            &submeshes,
            &[],
            &[],
            options(size),
            &crate::ViewportCamera::default(),
            &view,
        );

        let args = read_buffer(
            &renderer,
            renderer.indirect_buffer.as_ref().expect("indirect args"),
            40,
        );
        let word = |i: usize| u32::from_le_bytes(args[i * 4..i * 4 + 4].try_into().unwrap());
        assert!(word(0) > 0, "the occluder lost its index count");
        assert_eq!(word(5), 0, "the hidden draw was not occluded");

        if renderer.compaction {
            let counts = read_buffer(
                &renderer,
                renderer.compaction_counts.as_ref().expect("counts"),
                16,
            );
            let flat = u32::from_le_bytes(counts[8..12].try_into().unwrap());
            assert_eq!(flat, 1, "the occluded draw was not compacted away");
        }
    }

    /// Copies a rendered colour target back to the CPU.
    fn read_target(
        renderer: &crate::WgpuRenderer,
        target: &wgpu::Texture,
        size: (u32, u32),
    ) -> Vec<u8> {
        let stride = (size.0 * 4).div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
            * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let buffer = renderer.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Test Target Readback"),
            size: (stride * size.1) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = renderer
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Test Target Readback Encoder"),
            });
        encoder.copy_texture_to_buffer(
            target.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(stride),
                    rows_per_image: Some(size.1),
                },
            },
            wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
        );
        let submission = renderer.queue.submit(std::iter::once(encoder.finish()));
        let slice = buffer.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |result| {
            let _ = tx.send(result);
        });
        renderer
            .device
            .poll(wgpu::PollType::Wait {
                submission_index: submission,
                timeout: None,
            })
            .expect("poll");
        rx.recv().expect("map channel").expect("map");
        let data = slice.get_mapped_range().expect("mapped range").to_vec();
        buffer.unmap();
        data
    }

    /// Blended geometry goes through the OIT accumulation + composite and
    /// still reaches the target.
    #[test]
    fn oit_composites_blended_geometry() {
        use treovl_core::engine::math::{Vector2, Vector3, Vector4};

        let Some((device, queue)) = test_device() else {
            return;
        };
        let Ok(mut renderer) = crate::WgpuRenderer::new_with_device(device, queue) else {
            return;
        };

        let positions = [
            Vector3 {
                x: -1.0,
                y: -1.0,
                z: 0.0,
            },
            Vector3 {
                x: 1.0,
                y: -1.0,
                z: 0.0,
            },
            Vector3 {
                x: 0.0,
                y: 1.0,
                z: 0.0,
            },
        ];
        let normals = [Vector3 {
            x: 0.0,
            y: 0.0,
            z: 1.0,
        }; 3];
        let tangents = [Vector4::default(); 3];
        let uvs = [Vector2 { x: 0.5, y: 0.5 }; 3];
        let joints = [[0u16; 4]; 3];
        let weights = [Vector4::default(); 3];
        let indices = [0u32, 1, 2];
        let red = [255u8, 0, 0, 255].repeat(64);
        let submeshes = [crate::SubmeshDrawData {
            positions: &positions,
            indices: &indices,
            normals: &normals,
            tangents: &tangents,
            uvs: &uvs,
            joints: &joints,
            weights: &weights,
            has_skin_data: false,
            is_terrain: false,
            joint_remap: None,
            texture: Some(crate::TextureData {
                width: 8,
                height: 8,
                rgba: &red,
            }),
            normal_texture: None,
            mask_texture: None,
            blend: true,
            water: false,
            visible: true,
            cutout: false,
            colors: &[],
            transform: glam::Mat4::IDENTITY,
        }];
        let camera = crate::ViewportCamera {
            lighting_mode: 2,
            ..Default::default()
        };
        let size = (64, 64);
        let target = renderer.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("OIT Test Target"),
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = target.create_view(&Default::default());
        renderer.render_to_view(&submeshes, &[], &[], options(size), &camera, &view);
        let pixels = read_target(&renderer, &target, size);
        let is_red = |p: &[u8]| p[0] > 200 && p[1] < 60 && p[2] < 60;
        assert!(
            pixels.as_chunks::<4>().0.iter().any(|p| is_red(p)),
            "the OIT composite lost the blended geometry"
        );
    }

    /// The expanded ID stream must be exactly the indexed vertices the
    /// resolve fetches, or triangle IDs and material data diverge.
    #[test]
    fn expanded_id_stream_matches_the_index_buffer() {
        use treovl_core::engine::math::{Vector2, Vector3, Vector4};

        let Some((device, queue)) = test_device() else {
            return;
        };
        let Ok(mut renderer) = crate::WgpuRenderer::new_with_device(device, queue) else {
            return;
        };
        let positions = [
            Vector3 {
                x: 10.0,
                y: 20.0,
                z: 30.0,
            },
            Vector3 {
                x: 11.0,
                y: 21.0,
                z: 31.0,
            },
            Vector3 {
                x: 12.0,
                y: 22.0,
                z: 32.0,
            },
            Vector3 {
                x: 13.0,
                y: 23.0,
                z: 33.0,
            },
        ];
        let normals = [Vector3 {
            x: 0.0,
            y: 0.0,
            z: 1.0,
        }; 4];
        let tangents = [Vector4::default(); 4];
        let uvs = [Vector2::default(); 4];
        let joints = [[0u16; 4]; 4];
        let weights = [Vector4::default(); 4];
        let indices = [0u32, 1, 2, 2, 1, 3];
        let submesh = crate::SubmeshDrawData {
            positions: &positions,
            indices: &indices,
            normals: &normals,
            tangents: &tangents,
            uvs: &uvs,
            joints: &joints,
            weights: &weights,
            has_skin_data: false,
            is_terrain: false,
            joint_remap: None,
            texture: None,
            normal_texture: None,
            mask_texture: None,
            blend: false,
            water: false,
            visible: true,
            cutout: false,
            colors: &[],
            transform: glam::Mat4::IDENTITY,
        };
        let cam = crate::ViewportCamera::default();
        renderer.prepared_draw_calls(&[submesh], &[], &cam, false, 1.0, false, true);

        let expanded = read_buffer(
            &renderer,
            renderer.id_position_buffer.as_ref().expect("expanded"),
            indices.len() as u64 * 12,
        );
        let vertices = read_buffer(
            &renderer,
            renderer.batch_vertex_buffer.as_ref().expect("vertices"),
            positions.len() as u64 * 96,
        );
        let gpu_indices = read_buffer(
            &renderer,
            renderer.batch_index_buffer.as_ref().expect("indices"),
            indices.len() as u64 * 4,
        );
        let f32_at = |data: &[u8], offset: usize| {
            f32::from_le_bytes(data[offset..offset + 4].try_into().unwrap())
        };
        for entry in 0..indices.len() {
            let index =
                u32::from_le_bytes(gpu_indices[entry * 4..entry * 4 + 4].try_into().unwrap())
                    as usize;
            let base = index * 96;
            let raw = [
                f32_at(&vertices, base),
                f32_at(&vertices, base + 4),
                f32_at(&vertices, base + 8),
            ];
            // The expanded stream is stored in the Y-up camera basis.
            let expected = [raw[0], -raw[2], raw[1]];
            let got = [
                f32_at(&expanded, entry * 12),
                f32_at(&expanded, entry * 12 + 4),
                f32_at(&expanded, entry * 12 + 8),
            ];
            for axis in 0..3 {
                assert!(
                    (expected[axis] - got[axis]).abs() < 1e-4,
                    "entry {entry}: expected {expected:?}, got {got:?}"
                );
            }
        }
    }

    /// The terrain resolve must reconstruct the triangle the rasterizer
    /// actually drew: the probe's barycentrics have to stay inside [0, 1] and
    /// the expanded position must match the fetched vertex.
    #[test]
    fn terrain_resolve_reconstructs_the_rasterized_triangle() {
        use treovl_core::engine::math::{Vector2, Vector3, Vector4};

        let Some((device, queue)) = test_device() else {
            return;
        };
        let Ok(mut renderer) = crate::WgpuRenderer::new_with_device(device, queue) else {
            return;
        };

        // A flat 4x4 heightfield. Terrain vertices are stored in the mesh's
        // Z-up space and the shader turns them back into Y-up world space
        // with (x, -z, y), so store (x, z, 0) to land on the ground plane.
        let side = 4u32;
        let mut positions = Vec::new();
        for z in 0..side {
            for x in 0..side {
                positions.push(Vector3 {
                    x: x as f32 - 1.5,
                    y: z as f32 - 1.5,
                    z: 0.0,
                });
            }
        }
        let mut indices = Vec::new();
        for z in 0..side - 1 {
            for x in 0..side - 1 {
                let i = z * side + x;
                indices.extend_from_slice(&[i, i + side, i + 1, i + 1, i + side, i + side + 1]);
            }
        }
        let count = positions.len();
        let normals = vec![
            Vector3 {
                x: 0.0,
                y: 0.0,
                z: -1.0,
            };
            count
        ];
        let tangents = vec![Vector4::default(); count];
        let uvs = vec![Vector2::default(); count];
        let joints = vec![[0u16; 4]; count];
        let weights = vec![Vector4::default(); count];
        let submeshes = [crate::SubmeshDrawData {
            positions: &positions,
            indices: &indices,
            normals: &normals,
            tangents: &tangents,
            uvs: &uvs,
            joints: &joints,
            weights: &weights,
            has_skin_data: false,
            is_terrain: true,
            joint_remap: None,
            texture: None,
            normal_texture: None,
            mask_texture: None,
            blend: false,
            water: false,
            visible: true,
            cutout: false,
            colors: &[],
            transform: glam::Mat4::IDENTITY,
        }];
        // Look down on the heightfield: the default orbit is almost level
        // with the ground plane, which projects the triangle onto a line.
        let camera = crate::ViewportCamera {
            pitch: 0.9,
            distance: 6.0,
            ..Default::default()
        };
        let size = (64, 64);
        let target = renderer.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Terrain Resolve Test Target"),
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = target.create_view(&Default::default());
        let mut opts = options(size);
        opts.visibility_buffer = true;
        opts.terrain_grid = [side as f32, side as f32, 0.0, 0.0];
        renderer.render_to_view(&submeshes, &[], &[], opts, &camera, &view);

        let source = renderer
            .vb_terrain_debug
            .as_ref()
            .expect("terrain probe buffer");
        let data = read_buffer(&renderer, source, 128);
        let word = |i: usize| u32::from_le_bytes(data[i * 4..i * 4 + 4].try_into().unwrap());
        let probe: Vec<u32> = (0..32).map(word).collect();
        assert!(probe[22] != 0, "the terrain probe captured nothing");
        let f = |i: usize| f32::from_bits(probe[i]);
        // Clip w must come from a properly affine placement: a zero w here is
        // what broke the perspective correction (the instance matrix carries
        // the material slot in its fourth column's w).
        assert!(
            f(11) > 0.0 && f(12) > 0.0 && f(13) > 0.0,
            "clip w behind the camera: {probe:?}"
        );
        assert!(f(15) > 0.0, "perspective denominator: {probe:?}");
        for slot in [16, 17, 18, 19, 20, 21] {
            let value = f(slot);
            assert!(
                (-0.01..=1.01).contains(&value),
                "slot {slot} out of range: {probe:?}"
            );
        }
        // The expanded stream is the fetched vertex in the Y-up basis.
        let p = positions[probe[2] as usize];
        let expected = [p.x, -p.z, p.y];
        let got = [f(5), f(6), f(7)];
        for axis in 0..3 {
            assert!(
                (expected[axis] - got[axis]).abs() < 1e-3,
                "expanded {got:?} != fetched vertex {expected:?}"
            );
        }
        // And the resolve's screen-space reconstruction must match the same
        // projection the rasterizer used, or the barycentrics blow up.
        let fov = camera.fov_degrees.to_radians().clamp(0.4, 2.0);
        let aspect = size.0 as f32 / size.1 as f32;
        let far = opts.far_plane.clamp(100.0, 500_000.0);
        let near = (camera.distance * 0.01).clamp(0.01, 0.1).min(far * 0.1);
        let proj = crate::camera::perspective_rh_zo(fov, aspect, near, far);
        let center = glam::Vec3::new(camera.target.x, camera.target.y, camera.target.z);
        let eye = center
            + glam::Vec3::new(
                camera.yaw.sin() * camera.pitch.cos() * camera.distance,
                camera.pitch.sin() * camera.distance,
                camera.yaw.cos() * camera.pitch.cos() * camera.distance,
            );
        let view = crate::camera::look_at_rh(eye, center, glam::Vec3::Y);
        let vp = proj * view;
        let gpu_screen = [(f(24), f(25)), (f(26), f(27)), (f(28), f(29))];
        for (corner, idx) in [(0usize, probe[2]), (1, probe[3]), (2, probe[4])] {
            let p = positions[idx as usize];
            let world = glam::Vec3::new(p.x, -p.z, p.y);
            let clip = vp * world.extend(1.0);
            let ndc = clip.truncate() / clip.w;
            let expected = (
                (ndc.x * 0.5 + 0.5) * size.0 as f32,
                (0.5 - ndc.y * 0.5) * size.1 as f32,
            );
            let got = gpu_screen[corner];
            assert!(
                (expected.0 - got.0).abs() < 0.01 && (expected.1 - got.1).abs() < 0.01,
                "corner {corner}: gpu {got:?} != cpu {expected:?}"
            );
        }
    }

    #[test]
    fn cached_draw_calls_refresh_visibility() {
        use treovl_core::engine::math::{Vector2, Vector3, Vector4};

        let Some((device, queue)) = test_device() else {
            return;
        };
        let Ok(mut renderer) = crate::WgpuRenderer::new_with_device(device, queue) else {
            return;
        };

        let positions = [Vector3::default()];
        let indices = [0u32];
        let make = |visible: bool| crate::SubmeshDrawData {
            positions: &positions,
            indices: &indices,
            normals: &[],
            tangents: &[],
            uvs: &[],
            joints: &[],
            weights: &[],
            has_skin_data: false,
            is_terrain: false,
            joint_remap: None,
            texture: None,
            normal_texture: None,
            mask_texture: None,
            blend: false,
            water: false,
            visible,
            cutout: false,
            colors: &[],
            transform: glam::Mat4::IDENTITY,
        };
        let cam = crate::ViewportCamera::default();
        let first =
            renderer.prepared_draw_calls(&[make(true)], &[], &cam, false, 1.0, false, false);
        assert!(first[0].visible);
        // Same geometry, new camera result: the cached call must follow.
        let second =
            renderer.prepared_draw_calls(&[make(false)], &[], &cam, false, 1.0, false, false);
        assert!(
            !second[0].visible,
            "cached draw call kept a stale visibility flag"
        );
        let _ = (Vector2::default(), Vector4::default());
    }

    #[test]
    fn terrain_bake_runs_with_the_mipmapped_atlas() {
        let Some((device, queue)) = test_device() else {
            return;
        };
        let Ok(mut renderer) = crate::WgpuRenderer::new_with_device(device, queue) else {
            return;
        };
        // 4x4 grid, 64x64 atlas (a 4x4 sheet of 16-texel tiles), 2x2 tiles.
        let atlas = vec![128u8; 64 * 64 * 4];
        let tiles = vec![0u32, 1, 2, 3];
        let epoch = renderer.terrain_epoch;
        renderer.bake_terrain(crate::TerrainBakeInput {
            grid_w: 4,
            grid_h: 4,
            tiles: &tiles,
            atlas_rgba: &atlas,
            atlas_w: 64,
            atlas_h: 64,
            side: None,
        });
        assert_eq!(renderer.terrain_epoch, epoch.wrapping_add(1));
    }
}

use pipelines::{ParticleVertex, Pipelines, create_pipelines};
use targets::RenderTargetManager;
use treovl_core::engine::math::{GridVertex, Vector2, Vector3, Vector4};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RenderOptions {
    pub is_skinning_enabled: bool,
    pub show_grid: bool,
    /// Show the 3D coordinate axis gizmo.
    pub show_axes: bool,
    pub show_wire: bool,
    /// Opaque textured geometry goes through the visibility buffer (ID pass +
    /// fullscreen material resolve) instead of the forward mesh pipeline.
    pub visibility_buffer: bool,
    pub show_xray: bool,
    /// Color the mesh by vertex joint weights (skin-binding debug view).
    pub skin_debug: bool,
    pub smooth_weights: bool,
    pub shadows: bool,
    pub ao: bool,
    /// Strength of screen-space reflections mixed over the environment.
    pub ssr_strength: f32,
    /// Shared camera far plane (meshes and levels use the same value).
    pub far_plane: f32,
    /// Palette slot to heatmap, or None for the smooth all-bone blend.
    pub skin_debug_bone: Option<u32>,
    /// Draw a translucent wire grid ON the solid surface (not a hollow shell).
    pub surface_wire: bool,
    /// Alpha of the surface wire overlay, 0..1.
    pub wire_opacity: f32,
    /// Multiplier applied to the final shaded color.
    pub brightness: f32,
    /// Lighting preset index (0 Ground, 1 Underground, 2 Town, 3 Sky).
    pub light_set: u8,
    /// Point lights imported from the level (at most 8 are uploaded).
    pub point_lights: [PointLight; 8],
    pub point_light_count: usize,
    /// 0 = normal shading, 1.. = visualize an intermediate buffer.
    pub debug_view: u8,
    pub size: (u32, u32),
    pub bounds_min: [f32; 3],
    pub bounds_max: [f32; 3],
    /// Terrain lightmap UV: scale_u, scale_v, offset_u, offset_v.
    pub lightmap_uv: [f32; 4],
    /// rotation(rad), intensity, ambient, flip_v.
    pub lightmap_extra: [f32; 4],
    pub mask_debug0: [f32; 4],
    pub mask_debug1: [f32; 4],
    pub tile_debug0: [f32; 4],
    pub tile_debug1: [f32; 4],
    /// Directional lights, ambient, fog and background of the scene.
    pub lighting: SceneLighting,
    /// Seconds since the viewport started redrawing, for animated surfaces.
    pub time: f32,
    /// Terrain grid: x width, y height, z cell spacing (0 when no terrain).
    pub terrain_grid: [f32; 4],
}

/// One point light from a level marker.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PointLight {
    pub position: [f32; 3],
    pub color: [f32; 3],
    pub radius: f32,
    pub intensity: f32,
}

/// What the last rendered frame cost, for the viewport statistics overlay.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RenderStats {
    pub draw_calls: u32,
    /// State batches the opaque draws collapse into (multi-draw groups).
    pub batches: u32,
    pub opaque_draws: u32,
    pub blended_draws: u32,
    /// Calls skipped by the frustum / group / category filters this frame.
    pub culled: u32,
    pub vertices: u32,
    pub triangles: u32,
    /// Milliseconds spent preparing and uploading draws.
    pub upload_ms: f32,
    /// Milliseconds spent rendering after scene setup, including upload.
    pub render_ms: f32,
    /// Raw visibility-buffer terrain probe: instance, triangle, three vertex
    /// indices, expanded position, first vertex words, clip w, material slot,
    /// perspective weights, screen positions and the winning pixel.
    pub vb_probe: [u32; 32],
    /// Whether the probe was filled by a visibility-buffer frame.
    pub vb_probe_valid: bool,
}

/// Directional lighting, ambient, fog and background of the scene.
///
/// The defaults are the fixed studio lighting the shaders used before a map
/// environment could drive them, so a scene without a preset is unchanged.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SceneLighting {
    /// First (key) light direction, pointing from the surface to the light.
    pub light0_dir: [f32; 3],
    pub light0_color: [f32; 3],
    /// Second (fill) light direction.
    pub light1_dir: [f32; 3],
    pub light1_color: [f32; 3],
    /// Ambient colour (grey 0.5 is the neutral default).
    pub ambient: [f32; 3],
    /// Fog colour; fog is off while `fog_end <= fog_start`.
    pub fog_color: [f32; 3],
    pub fog_start: f32,
    pub fog_end: f32,
    /// Viewport clear colour.
    pub background: [f32; 3],
    /// Sky dome: five rows of eight azimuth sectors (row 0 the horizon),
    /// linear RGB.
    pub sky: [[f32; 4]; 40],
    /// Draw the sky dome behind the geometry.
    pub sky_enabled: bool,
    /// Sun disc colour of the sky.
    pub sun_color: [f32; 3],
    /// Additive glare strength; zero draws no sun.
    pub glare: f32,
}

impl Default for SceneLighting {
    fn default() -> Self {
        Self {
            light0_dir: normalized([0.5, 0.85, 0.65]),
            light0_color: [1.0, 0.96, 0.88],
            light1_dir: normalized([-0.6, 0.35, -0.5]),
            light1_color: [0.45, 0.55, 0.7],
            ambient: [0.5, 0.5, 0.5],
            fog_color: [0.0; 3],
            fog_start: 0.0,
            fog_end: 0.0,
            background: [0.11, 0.11, 0.13],
            sky: [[0.0; 4]; 40],
            sky_enabled: false,
            sun_color: [1.0, 0.95, 0.8],
            glare: 0.0,
        }
    }
}

impl SceneLighting {
    pub fn fog_enabled(&self) -> bool {
        self.fog_end > self.fog_start
    }
}

fn normalized(v: [f32; 3]) -> [f32; 3] {
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if len > 1e-6 {
        [v[0] / len, v[1] / len, v[2] / len]
    } else {
        [0.0, 1.0, 0.0]
    }
}

/// Full mip chain of an RGBA8 image (level 0 first), each level the box filter
/// of the previous one. Used for the terrain atlas so the dense tile repeat in
/// the bake is sampled at a mip instead of point-sampled.
pub fn build_mip_chain(rgba: &[u8], width: u32, height: u32) -> Vec<(u32, u32, Vec<u8>)> {
    let mut out = Vec::new();
    if width == 0 || height == 0 || rgba.len() < (width as usize * height as usize * 4) {
        return out;
    }
    out.push((
        width,
        height,
        rgba[..width as usize * height as usize * 4].to_vec(),
    ));
    let (mut w, mut h) = (width, height);
    while w > 1 || h > 1 {
        let nw = (w / 2).max(1);
        let nh = (h / 2).max(1);
        let (pw, ph, previous) = &out[out.len() - 1];
        let mut next = vec![0u8; nw as usize * nh as usize * 4];
        for y in 0..nh {
            for x in 0..nw {
                let mut sum = [0u32; 4];
                let mut count = 0u32;
                for dy in 0..2 {
                    for dx in 0..2 {
                        let sx = x * 2 + dx;
                        let sy = y * 2 + dy;
                        if sx >= *pw || sy >= *ph {
                            continue;
                        }
                        let i = (sy * pw + sx) as usize * 4;
                        for channel in 0..4 {
                            sum[channel] += previous[i + channel] as u32;
                        }
                        count += 1;
                    }
                }
                let o = (y * nw + x) as usize * 4;
                for channel in 0..4 {
                    next[o + channel] = (sum[channel] / count.max(1)) as u8;
                }
            }
        }
        out.push((nw, nh, next));
        w = nw;
        h = nh;
    }
    out
}

/// One animated billboard particle, uploaded as six vertices by `set_particles`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ParticleData {
    pub position: [f32; 3],
    pub color: [f32; 4],
    /// World-space half-size.
    pub size: f32,
}

/// Category/level filter for the renderer diagnostic log.
///
/// `TREOVL_DEBUG=terrain,textures,occlusion,draws,...` selects categories;
/// `TREOVL_DEBUG=all` enables every category. `TREOVL_DEBUG_LEVEL=trace|info|warn`
/// sets the minimum level (info by default). Parsed once, so a debug session
/// needs no rebuild and the hot path only does a few string comparisons.
struct DebugLogConfig {
    categories: Vec<String>,
    all: bool,
    min_level: u8,
}

static DEBUG_LOG_CONFIG: std::sync::OnceLock<DebugLogConfig> = std::sync::OnceLock::new();

fn debug_config() -> &'static DebugLogConfig {
    DEBUG_LOG_CONFIG.get_or_init(|| {
        // Unset means the previous behaviour: every category is logged.
        // An explicitly set (even empty) value is a real filter.
        let spec = std::env::var("TREOVL_DEBUG");
        let categories: Vec<String> = spec
            .as_deref()
            .unwrap_or_default()
            .split(',')
            .map(|part| part.trim().to_ascii_lowercase())
            .filter(|part| !part.is_empty())
            .collect();
        let all = spec.is_err() || categories.iter().any(|part| part == "all");
        let level = std::env::var("TREOVL_DEBUG_LEVEL").unwrap_or_default();
        let min_level = match level.trim().to_ascii_lowercase().as_str() {
            "trace" => 0,
            "warn" => 2,
            _ => 1,
        };
        DebugLogConfig {
            categories,
            all,
            min_level,
        }
    })
}

fn level_rank(level: &str) -> u8 {
    match level {
        "trace" => 0,
        "warn" => 2,
        _ => 1,
    }
}

/// Writes a categorized, level-tagged line when the env filter allows it.
pub(crate) fn debug_log(category: &str, level: &str, line: &str) {
    let config = debug_config();
    if level_rank(level) < config.min_level {
        return;
    }
    if !config.all && !config.categories.iter().any(|entry| entry == category) {
        return;
    }
    append_debug_log(&format!("[{level}][{category}] {line}"));
}

/// Appends one diagnostic line to `treovl_debug.log` next to the executable.
///
/// The GUI does not capture stderr, so renderer diagnostics go to a file the
/// user (and the developer) can read after a run.
pub(crate) fn append_debug_log(line: &str) {
    use std::io::Write as _;
    let dir = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(std::path::Path::to_path_buf))
        .unwrap_or_else(std::env::temp_dir);
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("treovl_debug.log"))
    {
        let _ = writeln!(file, "{line}");
    }
}

pub struct SubmeshDrawData<'a> {
    pub positions: &'a [Vector3],
    pub indices: &'a [u32],
    pub normals: &'a [Vector3],
    pub tangents: &'a [Vector4],
    pub uvs: &'a [Vector2],
    pub joints: &'a [[u16; 4]],
    pub weights: &'a [Vector4],
    /// Whether this submesh carries usable joint indices and skin weights.
    ///
    /// A submesh without skin data has to stay in its bind pose. Defaulting the
    /// weight to 1.0 instead would bind the whole model to bone 0 and drag it along
    /// with that bone while the skeleton is drawn somewhere else.
    pub has_skin_data: bool,
    /// Heightfield: use the two-tile splat shader.
    pub is_terrain: bool,
    /// Maps the submesh's local joint indices onto skinning palette slots.
    /// `None` means the local indices already address the palette directly.
    pub joint_remap: Option<&'a [u16]>,
    pub texture: Option<TextureData<'a>>,
    pub normal_texture: Option<TextureData<'a>>,
    /// Specular/mask texture (R = gloss).
    pub mask_texture: Option<TextureData<'a>>,
    /// Render in the transparent OIT pass after opaque geometry.
    pub blend: bool,
    /// Draw with the animated water shader instead of the mesh shader.
    pub water: bool,
    /// False when the part is culled (hidden group, category or frustum): it
    /// stays uploaded so the batch cache survives camera movement, but the
    /// pass skips its draw calls.
    pub visible: bool,
    /// Discard fragments whose diffuse alpha is below one half (foliage).
    pub cutout: bool,
    /// Per-vertex colours (RGB multiplies diffuse; A multiplies alpha and cutout coverage).
    pub colors: &'a [Vector4],
    /// World transform of this instance (editor move / rotate / scale).
    pub transform: glam::Mat4,
}

struct CachedSubmeshBuffers {
    wire_buffer: Option<wgpu::Buffer>,
    wire_capacity: usize,
}

type TextureKey = (usize, u32, u32, usize, u32, u32, usize, u32, u32);

struct CachedTextureResource {
    _texture: wgpu::Texture,
    _view: wgpu::TextureView,
    _normal_texture: Option<wgpu::Texture>,
    _normal_view: Option<wgpu::TextureView>,
    _mask_texture: Option<wgpu::Texture>,
    _mask_view: Option<wgpu::TextureView>,
    bind_group: wgpu::BindGroup,
}

/// Shared texture arrays of the mesh pipeline's bindless material group.
///
/// Slot 0 is the neutral fallback material; every new texture combination is
/// appended. The group is rebuilt lazily, once per upload, with one entry per
/// live slot, so a frame with a thousand materials still binds one group.
struct BindlessTextures {
    /// Maximum number of material slots the bind group layout declares.
    capacity: u32,
    slot_of: HashMap<TextureKey, u32>,
    diffuse: Vec<wgpu::TextureView>,
    normal: Vec<wgpu::TextureView>,
    mask: Vec<wgpu::TextureView>,
    bind_group: Option<wgpu::BindGroup>,
    dirty: bool,
    overflow_warned: bool,
}

/// Cached inputs of the last terrain bake, used when LM controls change.
pub struct TerrainBakeInput<'a> {
    pub grid_w: u32,
    pub grid_h: u32,
    pub tiles: &'a [u32],
    pub atlas_rgba: &'a [u8],
    pub atlas_w: u32,
    pub atlas_h: u32,
    pub side: Option<&'a (u32, u32, Vec<u8>)>,
}

type TerrainBakeCache = (
    u32,
    u32,
    Vec<u32>,
    std::sync::Arc<(u32, u32, Vec<u8>)>,
    Option<std::sync::Arc<(u32, u32, Vec<u8>)>>,
);

#[derive(Clone, PartialEq, Eq)]
struct RenderStateKey {
    width: u32,
    height: u32,
    yaw_bits: u32,
    pitch_bits: u32,
    dist_bits: u32,
    target_bits: [u32; 3],
    fov_bits: u32,
    /// Far plane affects grid extent; include it so the frame is re-rendered.
    far_plane_bits: u32,
    lighting_mode: u32,
    point_light_count: usize,
    debug_view: u8,
    up_axis: u32,
    show_grid: bool,
    show_wire: bool,
    show_xray: bool,
    skin_debug: bool,
    skin_debug_bone_bits: u32,
    surface_wire: bool,
    wire_opacity_bits: u32,
    is_skinning_enabled: bool,
    debug_lines_len: usize,
    submesh_count: usize,
    terrain_epoch: u64,
    terrain_bits: u64,
    lightmap_bits: [u32; 8],
    /// Changes whenever `set_particles` uploads a new animation frame.
    particle_epoch: u64,
    matrix_hash: u64,
    /// Texture identity and pipeline flags of the submeshes.
    material_hash: u64,
    /// Hybrid rasterizer split threshold.
    hybrid_threshold_bits: u32,
    bounds_min_bits: [u32; 3],
    bounds_max_bits: [u32; 3],
}

#[derive(Clone)]
struct PreparedDrawCall {
    submesh_idx: usize,
    /// false selects the flat pipeline without a texture bind group.
    textured: bool,
    terrain: bool,
    /// Draw after the opaque pass in the transparent OIT pipeline, no depth write.
    blend: bool,
    /// Use the animated water shader for this call.
    water: bool,
    /// False when the part is culled; the call is skipped but kept.
    visible: bool,
    /// Slot of this draw in the instance buffer.
    instance: u32,
    /// Pipeline kind: 0 terrain, 1 textured mesh, 2 flat.
    group_kind: u8,
    /// Legacy material grouping key; currently always 0 (materials are per-instance `material_slot`s).
    material: u64,
    /// Bindless material slot carried by this draw's instance data.
    material_slot: u32,
    /// World AABB of the instance, for the Hi-Z occlusion test.
    bounds_min: [f32; 3],
    bounds_max: [f32; 3],
    /// False for bounds that may not cover the drawn geometry (skinned).
    cullable: bool,
    /// Discard transparent texels (foliage): the resolve needs the flag.
    cutout: bool,
    /// First index in the shared batch index buffer. Indices already contain
    /// the batch vertex offset, so no `baseVertex` is passed at draw time.
    index_offset: u32,
    index_count: u32,
    wire_count: u32,
    bind_group: wgpu::BindGroup,
}

pub struct WgpuRenderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipelines: Pipelines,
    targets_manager: RenderTargetManager,
    cortao: cortao::Cortao,
    cortao_frame: Option<cortao::FrameParams>,
    ao_temporal: ao_temporal::AoTemporal,
    ao_temporal_frame: Option<ao_temporal::FrameParams>,
    ssr: ssr::Ssr,
    ssr_frame: Option<ssr::FrameParams>,
    hdri_texture: Option<wgpu::Texture>,
    hdri_view: Option<wgpu::TextureView>,
    /// Whether the bound environment texture is a 6-layer cubemap.
    env_is_cube: bool,
    #[allow(dead_code)] // point cube-shadow dispatch disabled
    point_shadow: Option<point_shadow::PointShadow>,
    last_shadow_uniform: Option<pipelines::SceneUniform>,
    last_frame_time: Instant,
    last_pixel_buffer: Option<RgbaBuffer>,

    grid_buffer: Option<(wgpu::Buffer, usize)>,
    gizmo_buffer: Option<(wgpu::Buffer, usize)>,
    /// Six billboard vertices per particle, rebuilt by `set_particles`.
    particle_buffer: Option<(wgpu::Buffer, usize)>,
    /// Number of particles, tracked separately from the six-vertex count.
    particle_count: usize,
    particle_epoch: u64,
    submesh_buffers: Vec<CachedSubmeshBuffers>,
    /// One shared vertex/index buffer pair for all submeshes of a frame.
    batch_vertex_buffer: Option<wgpu::Buffer>,
    batch_index_buffer: Option<wgpu::Buffer>,
    batch_vertex_capacity: usize,
    batch_index_capacity: usize,
    /// One 4x4 instance matrix per draw call.
    instance_buffer: Option<wgpu::Buffer>,
    instance_capacity: usize,
    /// Indirect draw arguments of the multi-draw prototype (5 u32 per draw).
    indirect_buffer: Option<wgpu::Buffer>,
    indirect_capacity: usize,
    /// Hi-Z pyramid built from the depth prepass, one view per level.
    hiz_texture: Option<wgpu::Texture>,
    hiz_views: Vec<wgpu::TextureView>,
    hiz_size: (u32, u32),
    /// World AABBs of the opaque draws, in indirect-arguments order.
    occlusion_boxes: Option<wgpu::Buffer>,
    occlusion_boxes_capacity: usize,
    /// View-projection matrix and Hi-Z dimensions of the occlusion test.
    occlusion_params: Option<wgpu::Buffer>,
    /// Dimensions uniform of the compute rasterizer.
    vb_raster_dims: Option<wgpu::Buffer>,
    /// Terrain-resolve probe buffer (32 u32); reset each frame, read back periodically.
    vb_terrain_debug: Option<wgpu::Buffer>,
    vb_terrain_debug_logged: bool,
    /// Last probe values, copied into the stats for the HUD.
    vb_probe: Option<[u32; 32]>,
    /// Frame counter of the throttled probe readback.
    vb_probe_tick: u32,
    /// Average triangle size (pixels) up to which the compute rasterizer is
    /// used; larger draws go through the hardware rasterizer.
    hybrid_threshold: f32,
    /// Expanded position stream (one vec3 per batch index) for the ID pass.
    id_position_buffer: Option<wgpu::Buffer>,
    id_position_capacity: usize,
    /// Per-pixel (instance, triangle) of the ID pass, zero when empty.
    id_texture: Option<wgpu::Texture>,
    id_view: Option<wgpu::TextureView>,
    id_size: (u32, u32),
    /// Per-instance draw table read by the resolve.
    id_draw_buffer: Option<wgpu::Buffer>,
    id_draw_capacity: usize,
    /// Sorted (first triangle, instance) for the compute rasterizer.
    id_starts_buffer: Option<wgpu::Buffer>,
    id_starts_capacity: usize,
    /// Weighted blended OIT: accumulation, revealage, and the disabled third
    /// colour attachment of the transparent pipelines.
    oit_accum: Option<wgpu::Texture>,
    oit_accum_view: Option<wgpu::TextureView>,
    oit_reveal: Option<wgpu::Texture>,
    oit_reveal_view: Option<wgpu::TextureView>,
    oit_dummy_view: Option<wgpu::TextureView>,
    oit_size: (u32, u32),
    /// Compacted indirect args: one region per pipeline kind.
    compacted_args: Option<wgpu::Buffer>,
    /// Atomic draw counters per region, zeroed every frame.
    compaction_counts: Option<wgpu::Buffer>,
    compaction_params: Option<wgpu::Buffer>,
    /// The device issues indirect draws with a GPU-side count.
    compaction: bool,
    /// The device supports multi-draw indirect with a per-draw first instance.
    multi_draw: bool,
    texture_cache: HashMap<TextureKey, CachedTextureResource>,
    /// Bindless material arrays shared by every textured mesh draw.
    bindless: BindlessTextures,
    /// GPU-baked terrain diffuse and its texture bind group.
    terrain_output: Option<wgpu::Texture>,
    terrain_bind_group: Option<wgpu::BindGroup>,
    /// On-disk lightmap uploaded from OMP field 0x25.
    terrain_lightmap_bind_group: Option<wgpu::BindGroup>,
    /// Native lightmap view used by the terrain bake's soil-mask binding.
    terrain_lightmap_view: Option<wgpu::TextureView>,
    /// Mipmapped atlas of the last terrain bake, kept so the terrain shader
    /// can sample it at screen resolution.
    terrain_atlas_view: Option<wgpu::TextureView>,
    terrain_tile_debug_buffer: Option<wgpu::Buffer>,
    /// Last bake input, kept so LM slider changes can re-bake without a reload.
    terrain_bake_cache: Option<TerrainBakeCache>,
    terrain_bake_uv: [f32; 4],
    terrain_bake_extra: [f32; 4],
    terrain_epoch: u64,
    last_render_key: Option<RenderStateKey>,
    last_direct_key: Option<RenderStateKey>,
    /// Identity of the last uploaded submesh batch and its draw calls, so a
    /// camera-only frame reuses the geometry instead of rebuilding it.
    submesh_upload_key: Option<u64>,
    draw_call_cache: Vec<PreparedDrawCall>,
    /// Cost of the last frame, read by the viewport statistics overlay.
    last_stats: RenderStats,
    view_proj: glam::Mat4,
    direct_depth: Option<wgpu::Texture>,
    direct_normal: Option<wgpu::Texture>,
    /// Mesh-only color (no grid/wire), sampled by the SSR resolve pass.
    direct_ssr_color: Option<wgpu::Texture>,
    /// Snapshot of `direct_ssr_color` for the debug view. Binding the live
    /// texture as a resource while it is a color target is a wgpu usage
    /// conflict, so the debug binding points at this copy instead.
    ssr_source_debug: Option<wgpu::Texture>,
}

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
