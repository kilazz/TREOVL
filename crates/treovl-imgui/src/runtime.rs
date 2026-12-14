//! Winit event loop, WGPU setup and per-frame render driver.
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use winit::application::ApplicationHandler;
use winit::event::{DeviceEvent, WindowEvent};
use winit::event_loop::ActiveEventLoop;
use winit::window::CursorGrabMode;
use winit::window::{Window, WindowId};

use crate::{scene, state::*};
/// Render the Material Editor sphere with the shipped mesh pipeline.
fn update_material_sphere(
    ed: &mut MaterialEditorState,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    imgui_renderer: &mut Option<dear_imgui_wgpu::WgpuRenderer>,
) {
    let Some((path, doc)) = ed.doc.as_ref() else {
        ed.sphere = None;
        return;
    };
    let Some(project_dir) = path.ancestors().nth(3).map(|p| p.to_path_buf()) else {
        return;
    };
    let (stamp_time, stamp_size) = file_stamp(path);
    let stamp = (path.to_string_lossy().into_owned(), stamp_time, stamp_size);

    if ed.sphere.is_none() {
        let Ok(renderer) =
            treovl_render::WgpuRenderer::new_with_device(device.clone(), queue.clone())
        else {
            return;
        };
        let size = (192u32, 192u32);
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("material-preview-sphere"),
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&Default::default());
        let id = imgui_renderer
            .as_mut()
            .and_then(|r| r.register_external_texture(&view).ok());
        let camera = treovl_render::ViewportCamera {
            yaw: 0.785,
            pitch: 0.35,
            distance: 3.2,
            target: treovl_core::engine::math::Vector3::default(),
            fov_degrees: 45.0,
            lighting_mode: 0,
            up_axis: 0,
        };
        ed.sphere = Some(MaterialSpherePreview {
            renderer,
            texture,
            view,
            id,
            camera,
            mesh: crate::material_sphere::sphere_mesh(),
            stamp: (String::new(), 0, 0),
            size,
        });
    }

    let Some(sphere) = ed.sphere.as_mut() else {
        return;
    };
    if sphere.stamp != stamp {
        crate::material_sphere::apply_material_textures(&mut sphere.mesh, doc, &project_dir);
        sphere.stamp = stamp;
    }
    fn tex<'a>(t: &'a Option<Arc<(u32, u32, Vec<u8>)>>) -> Option<treovl_render::TextureData<'a>> {
        t.as_ref().map(|v| treovl_render::TextureData {
            width: v.0,
            height: v.1,
            rgba: &v.2,
        })
    }
    let mesh = &sphere.mesh;
    let draw = treovl_render::SubmeshDrawData {
        positions: &mesh.rest_positions,
        indices: &mesh.indices,
        normals: &mesh.rest_normals,
        tangents: &mesh.rest_tangents,
        uvs: &mesh.uvs,
        joints: &mesh.joints,
        weights: &mesh.weights,
        has_skin_data: false,
        is_terrain: false,
        joint_remap: None,
        texture: tex(&mesh.texture),
        normal_texture: tex(&mesh.normal_texture),
        mask_texture: tex(&mesh.mask_texture),
        blend: false,
        water: false,
        visible: true,
        cutout: false,
        colors: &[],
        transform: glam::Mat4::IDENTITY,
    };
    let options = treovl_render::RenderOptions {
        lightmap_uv: [0.5, 1.0, 0.25, 0.0],
        lightmap_extra: [0.0, 0.0, 0.55, 0.0],
        mask_debug0: [0.5, 1.0, 0.25, 0.0],
        mask_debug1: [0.0, 0.0, 0.0, 0.0],
        tile_debug0: [1.0, 1.0, 1.0, 0.0],
        tile_debug1: [0.0, 0.0, 0.0, 0.0],
        is_skinning_enabled: false,
        show_grid: false,
        show_axes: false,
        show_wire: false,
        visibility_buffer: false,
        show_xray: false,
        skin_debug: false,
        smooth_weights: false,
        shadows: true,
        ao: false,
        ssr_strength: 0.0,
        far_plane: 100.0,
        skin_debug_bone: None,
        surface_wire: false,
        wire_opacity: 1.0,
        brightness: 1.0,
        light_set: 0,
        point_lights: [treovl_render::PointLight::default(); 8],
        point_light_count: 0,
        debug_view: 0,
        size: sphere.size,
        bounds_min: [-1.0, -1.0, -1.0],
        bounds_max: [1.0, 1.0, 1.0],
        lighting: treovl_render::SceneLighting::default(),
        time: 0.0,
        terrain_grid: [0.0; 4],
    };
    let view = sphere.view.clone();
    sphere
        .renderer
        .render_to_view(&[draw], &[], &[], options, &sphere.camera, &view);
}

pub(crate) struct AppHandler {
    pub(crate) app: App,
}

impl ApplicationHandler for AppHandler {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.app.window.is_some() {
            return;
        }
        let attrs = Window::default_attributes()
            .with_title("Overlord Modding Studio - Workspace")
            .with_inner_size(winit::dpi::LogicalSize::new(1360, 860));
        let window = Arc::new(event_loop.create_window(attrs).expect("window"));
        // The winit platform must own the main window before it will route
        // keyboard/mouse events into ImGui (otherwise `is_main` is false and
        // every input event is silently dropped -> buttons appear but don't react).
        use dear_imgui_winit::HiDpiMode;
        self.app
            .platform
            .attach_window(window.clone(), HiDpiMode::Default, &mut self.app.imgui)
            .expect("attach window");

        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::all(),
            flags: wgpu::InstanceFlags::default(),
            memory_budget_thresholds: wgpu::MemoryBudgetThresholds::default(),
            backend_options: wgpu::BackendOptions::default(),
            display: None,
        });
        let surface = instance.create_surface(window.clone()).expect("surface");
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
            apply_limit_buckets: false,
        }))
        .expect("adapter");
        // GPU-driven prototype: per-draw first instance when the adapter has
        // it (plain multi-draw is core in this wgpu version).
        let optional = wgpu::Features::INDIRECT_FIRST_INSTANCE;
        // Bindless materials index texture arrays from the shader; both
        // features exist on D3D12, Vulkan and Metal.
        let required_features = wgpu::Features::TEXTURE_FORMAT_16BIT_NORM
            | wgpu::Features::TEXTURE_BINDING_ARRAY
            | wgpu::Features::SAMPLED_TEXTURE_AND_STORAGE_BUFFER_ARRAY_NON_UNIFORM_INDEXING
            | wgpu::Features::PARTIALLY_BOUND_BINDING_ARRAY
            | (adapter.features()
                & (optional
                    | wgpu::Features::TEXTURE_COMPRESSION_BC
                    | wgpu::Features::MULTI_DRAW_INDIRECT_COUNT));
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("treovl-imgui"),
            required_features,
            required_limits: wgpu::Limits {
                max_storage_textures_per_shader_stage: 8,
                // Three bindless texture arrays share this budget.
                max_binding_array_elements_per_shader_stage:
                    adapter.limits().max_binding_array_elements_per_shader_stage,
                ..Default::default()
            },
            default_queue: wgpu::QueueDescriptor { label: None },
            memory_hints: wgpu::MemoryHints::default(),
            experimental_features: wgpu::ExperimentalFeatures::disabled(),
            trace: wgpu::Trace::Off,
        }))
        .expect("device");

        let size = window.inner_size();
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: wgpu::TextureFormat::Bgra8Unorm,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: wgpu::PresentMode::Fifo,
            alpha_mode: wgpu::CompositeAlphaMode::Auto,
            color_space: wgpu::SurfaceColorSpace::Srgb,
            view_formats: Vec::new(),
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&device, &config);

        self.app
            .imgui
            .io_mut()
            .set_display_size([size.width as f32, size.height as f32]);
        let renderer = dear_imgui_wgpu::WgpuRenderer::new(
            dear_imgui_wgpu::WgpuInitInfo::new(device.clone(), queue.clone(), config.format),
            &mut self.app.imgui,
        )
        .expect("renderer");

        let mut scene = scene::SceneRenderer::new(
            &device,
            queue.clone(),
            config.format,
            size.width.max(1),
            size.height.max(1),
        );
        // Blender-style default scene: a cube at the origin.
        scene.load_default_cube(&device, &queue);
        self.app.scene = Some(scene);
        self.app.scene_tex = None;

        self.app.window = Some(window);
        self.app.surface = Some(surface);
        self.app.config = Some(config);
        self.app.device = Some(device);
        self.app.queue = Some(queue);
        self.app.renderer = Some(renderer);
        self.app.log("[+] WGPU renderer initialized.");
        crate::logs::append(
            "treovl_app.log",
            &format!("FREE_CAM_MODE {}", self.app.viewport.free_camera),
        );
    }

    #[allow(clippy::collapsible_match)]
    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let Some(window) = self.app.window.as_ref() else {
            return;
        };
        if window.id() != id {
            return;
        }

        let _ = self.app.platform.handle_event(
            &mut self.app.imgui,
            &winit::event::Event::<()>::WindowEvent {
                window_id: id,
                event: event.clone(),
            },
        );
        // Free Camera input is captured here instead of in the ImGui frame,
        // so it works regardless of which UI widget has keyboard focus.
        match &event {
            WindowEvent::KeyboardInput { event: key, .. } => {
                use winit::event::ElementState;
                if let Some(code) = camera_key_code(key) {
                    match key.state {
                        ElementState::Pressed => {
                            self.app.camera_input.keys.insert(code);
                        }
                        ElementState::Released => {
                            self.app.camera_input.keys.remove(&code);
                        }
                    }
                    static KEY_LOG: AtomicU32 = AtomicU32::new(0);
                    let n = KEY_LOG.fetch_add(1, Ordering::Relaxed);
                    if n == 0 || n.is_multiple_of(60) {
                        crate::logs::append(
                            "treovl_app.log",
                            &format!("KEY_EVENT {code:?} {:?}", key.state),
                        );
                    }
                }
            }
            WindowEvent::Focused(false) => {
                self.app.camera_input.keys.clear();
                self.app.camera_input.right_down = false;
            }
            WindowEvent::MouseInput { state, button, .. } => {
                if *button == winit::event::MouseButton::Right {
                    let pressed = *state == winit::event::ElementState::Pressed;
                    self.app.camera_input.right_down = pressed;
                    self.app.camera_input.last_cursor = None;
                    // Blender/UE style: capture the pointer while looking so
                    // the mouse can turn the camera indefinitely.
                    if let Some(window) = self.app.window.as_ref() {
                        if pressed {
                            let _ = window.set_cursor_grab(CursorGrabMode::Locked);
                            window.set_cursor_visible(false);
                        } else {
                            let _ = window.set_cursor_grab(CursorGrabMode::None);
                            window.set_cursor_visible(true);
                        }
                    }
                }
            }
            _ => {}
        }
        match event {
            WindowEvent::CloseRequested => {
                let _ = self.app.imgui.save_ini_settings_to_disk("imgui.ini");
                event_loop.exit();
            }
            WindowEvent::Resized(size) => {
                if let (Some(device), Some(surface), Some(config)) =
                    (&self.app.device, &self.app.surface, &mut self.app.config)
                {
                    config.width = size.width.max(1);
                    config.height = size.height.max(1);
                    surface.configure(device, config);
                    if let Some(s) = self.app.scene.as_mut() {
                        s.resize(device, config.format, size.width.max(1), size.height.max(1));
                    }
                    self.app
                        .imgui
                        .io_mut()
                        .set_display_size([size.width as f32, size.height as f32]);
                }
            }
            WindowEvent::RedrawRequested => self.render(),
            _ => {}
        }
    }

    fn device_event(
        &mut self,
        _event_loop: &ActiveEventLoop,
        _device_id: winit::event::DeviceId,
        event: DeviceEvent,
    ) {
        // Raw mouse motion works with a locked pointer; CursorMoved is not
        // reliable once the cursor is captured by the window.
        if self.app.camera_input.right_down
            && let DeviceEvent::MouseMotion { delta } = event
        {
            self.app.camera_input.mouse_dx += delta.0 as f32;
            self.app.camera_input.mouse_dy += delta.1 as f32;
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(w) = self.app.window.as_ref() {
            w.request_redraw();
        }
    }
}

/// Accept both physical keys and logical characters/layouts.
fn camera_key_code(key: &winit::event::KeyEvent) -> Option<winit::keyboard::KeyCode> {
    use winit::keyboard::{Key, KeyCode, NamedKey, PhysicalKey};
    if let PhysicalKey::Code(code) = key.physical_key {
        return Some(code);
    }
    match &key.logical_key {
        Key::Character(text) => match text.to_ascii_lowercase().as_str() {
            "w" => Some(KeyCode::KeyW),
            "a" => Some(KeyCode::KeyA),
            "s" => Some(KeyCode::KeyS),
            "d" => Some(KeyCode::KeyD),
            _ => None,
        },
        Key::Named(NamedKey::Shift) => Some(KeyCode::ShiftLeft),
        _ => None,
    }
}

/// Apply raw winit input to the Free Camera once per frame.
fn apply_free_camera(app: &mut App) {
    if !app.viewport.free_camera {
        return;
    }
    let Some(scene) = app.scene.as_mut() else {
        return;
    };
    use winit::keyboard::KeyCode;
    let keys = &app.camera_input.keys;
    let down = |code: KeyCode| keys.contains(&code);
    let boost = if down(KeyCode::ShiftLeft) || down(KeyCode::ShiftRight) {
        3.0
    } else {
        1.0
    };
    let mut right = 0.0;
    let mut forward = 0.0;
    let up = 0.0;
    if down(KeyCode::KeyW) {
        forward += 1.0;
    }
    if down(KeyCode::KeyS) {
        forward -= 1.0;
    }
    if down(KeyCode::KeyD) {
        right += 1.0;
    }
    if down(KeyCode::KeyA) {
        right -= 1.0;
    }
    let dx = app.camera_input.mouse_dx;
    let dy = app.camera_input.mouse_dy;
    if dx.abs() > 0.01 || dy.abs() > 0.01 {
        scene.orbit(dx, dy);
    }
    if right != 0.0 || forward != 0.0 || up != 0.0 {
        scene.fly(right * boost, forward * boost, up * boost);
    }
    static LOG: AtomicU32 = AtomicU32::new(0);
    let log_n = LOG.fetch_add(1, Ordering::Relaxed);
    if (right != 0.0 || forward != 0.0 || up != 0.0 || dx.abs() > 0.01 || dy.abs() > 0.01)
        && (log_n == 0 || log_n.is_multiple_of(120))
    {
        crate::logs::append(
            "treovl_app.log",
            &format!(
                "FREE_CAM keys={} rmb={} dx={dx} dy={dy} target={:?} dist={}",
                keys.len(),
                app.camera_input.right_down,
                scene.camera_target(),
                scene.camera_distance()
            ),
        );
    }
    app.camera_input.mouse_dx = 0.0;
    app.camera_input.mouse_dy = 0.0;
}

mod app_handler_impl;
