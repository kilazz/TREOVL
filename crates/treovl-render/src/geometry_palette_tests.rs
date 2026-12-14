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
    let adapter = match pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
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
        let mut encoder = renderer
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
        let mut encoder = renderer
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
        let mut encoder = renderer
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
        let mut encoder = renderer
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
            u32::from_le_bytes(gpu_indices[entry * 4..entry * 4 + 4].try_into().unwrap()) as usize;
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
    let first = renderer.prepared_draw_calls(&[make(true)], &[], &cam, false, 1.0, false, false);
    assert!(first[0].visible);
    // Same geometry, new camera result: the cached call must follow.
    let second = renderer.prepared_draw_calls(&[make(false)], &[], &cam, false, 1.0, false, false);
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
