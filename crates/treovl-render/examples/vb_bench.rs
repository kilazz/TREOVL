//! Rough frame-cost comparison of the forward path and the visibility buffer
//! path on a dense synthetic scene.
//!
//! Run with: cargo run --release -p treovl-render --example vb_bench

use std::time::Instant;

use treovl_core::engine::math::{Vector2, Vector3, Vector4};
use treovl_render::{
    PointLight, RenderOptions, SceneLighting, SubmeshDrawData, TextureData, ViewportCamera,
    WgpuRenderer,
};

fn main() {
    let instance = wgpu::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        compatible_surface: None,
        force_fallback_adapter: false,
        apply_limit_buckets: false,
    }))
    .expect("adapter");
    let features = wgpu::Features::TEXTURE_FORMAT_16BIT_NORM
        | wgpu::Features::TEXTURE_BINDING_ARRAY
        | wgpu::Features::SAMPLED_TEXTURE_AND_STORAGE_BUFFER_ARRAY_NON_UNIFORM_INDEXING
        | wgpu::Features::PARTIALLY_BOUND_BINDING_ARRAY
        | (adapter.features()
            & (wgpu::Features::INDIRECT_FIRST_INSTANCE
                | wgpu::Features::MULTI_DRAW_INDIRECT_COUNT
                | wgpu::Features::TEXTURE_COMPRESSION_BC));
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        required_features: features,
        required_limits: wgpu::Limits {
            max_storage_textures_per_shader_stage: 8,
            max_binding_array_elements_per_shader_stage:
                adapter.limits().max_binding_array_elements_per_shader_stage,
            ..Default::default()
        },
        ..Default::default()
    }))
    .expect("device");
    let mut renderer = WgpuRenderer::new_with_device(device, queue).expect("renderer");
    if let Some(threshold) = std::env::var("VB_BENCH_HYBRID")
        .ok()
        .and_then(|v| v.parse::<f32>().ok())
    {
        renderer.set_hybrid_threshold(threshold);
    }

    // One big grid mesh, instanced a few times: ~1M triangles on screen.
    let side: u32 = std::env::var("VB_BENCH_SIDE")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(256);
    let mut positions = Vec::new();
    for y in 0..side {
        for x in 0..side {
            positions.push(Vector3 {
                x: x as f32 / side as f32 * 4.0 - 2.0,
                y: y as f32 / side as f32 * 4.0 - 2.0,
                z: 0.0,
            });
        }
    }
    let normals = vec![
        Vector3 {
            x: 0.0,
            y: 0.0,
            z: 1.0
        };
        positions.len()
    ];
    let tangents = vec![
        Vector4 {
            x: 1.0,
            y: 0.0,
            z: 0.0,
            w: 1.0
        };
        positions.len()
    ];
    let uvs = vec![Vector2 { x: 0.5, y: 0.5 }; positions.len()];
    let joints = vec![[0u16; 4]; positions.len()];
    let weights = vec![Vector4::default(); positions.len()];
    let mut indices = Vec::new();
    for y in 0..side - 1 {
        for x in 0..side - 1 {
            let i = y * side + x;
            indices.extend_from_slice(&[i, i + side, i + 1, i + 1, i + side, i + side + 1]);
        }
    }
    let texture_pixels = [200u8, 180, 160, 255].repeat(8 * 8);
    let copies: usize = std::env::var("VB_BENCH_COPIES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(8);
    let transforms: Vec<glam::Mat4> = (0..copies)
        .map(|i| {
            glam::Mat4::from_translation(glam::Vec3::new(
                ((i % 4) as f32 - 1.5) * 0.8,
                ((i / 4) as f32 - 0.5) * 0.8,
                (i as f32) * 0.15,
            ))
        })
        .collect();
    let submeshes: Vec<SubmeshDrawData<'_>> = transforms
        .iter()
        .map(|transform| SubmeshDrawData {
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
            texture: Some(TextureData {
                width: 8,
                height: 8,
                rgba: &texture_pixels,
            }),
            normal_texture: None,
            mask_texture: None,
            blend: false,
            water: false,
            visible: true,
            cutout: false,
            colors: &[],
            transform: *transform,
        })
        .collect();
    println!(
        "scene: {} draws, {} triangles",
        submeshes.len(),
        indices.len() / 3 * submeshes.len()
    );

    let size = (1280u32, 720u32);
    let target = renderer.device().create_texture(&wgpu::TextureDescriptor {
        label: Some("VB Bench Target"),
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

    let mut camera = ViewportCamera {
        distance: 6.0,
        ..Default::default()
    };
    let mut time = |renderer: &mut WgpuRenderer, visibility_buffer: bool| -> f32 {
        let mut options = bench_options(size);
        options.visibility_buffer = visibility_buffer;
        // Two warm-up frames, then measure ten; the camera moves a hair every
        // frame so the render key never short-circuits.
        for _ in 0..2 {
            camera.yaw += 0.0005;
            renderer.render_to_view(&submeshes, &[], &[], options, &camera, &view);
        }
        renderer
            .device()
            .poll(wgpu::PollType::Wait {
                submission_index: None,
                timeout: None,
            })
            .expect("poll");
        let start = Instant::now();
        for _ in 0..10 {
            camera.yaw += 0.0005;
            renderer.render_to_view(&submeshes, &[], &[], options, &camera, &view);
            renderer
                .device()
                .poll(wgpu::PollType::Wait {
                    submission_index: None,
                    timeout: None,
                })
                .expect("poll");
        }
        start.elapsed().as_secs_f32() * 100.0
    };
    let forward = time(&mut renderer, false);
    let visibility = time(&mut renderer, true);
    println!("forward:          {forward:.2} ms");
    println!("visibility buffer:{visibility:>6.2} ms");
    println!("ratio VB/forward: {:.2}", visibility / forward);
}

fn bench_options(size: (u32, u32)) -> RenderOptions {
    RenderOptions {
        is_skinning_enabled: false,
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
        far_plane: 500.0,
        skin_debug_bone: None,
        surface_wire: false,
        wire_opacity: 1.0,
        brightness: 1.0,
        light_set: 0,
        point_lights: [PointLight::default(); 8],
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
        lighting: SceneLighting {
            sky_enabled: false,
            ..Default::default()
        },
        time: 0.0,
        terrain_grid: [0.0; 4],
    }
}
