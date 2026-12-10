//! Winit event loop, WGPU setup and per-frame render driver.
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use winit::application::ApplicationHandler;
use winit::event::{DeviceEvent, WindowEvent};
use winit::event_loop::ActiveEventLoop;
use winit::window::CursorGrabMode;
use winit::window::{Window, WindowId};

use crate::{
    scene,
    state::*,
    ui::{UiContext, draw_ui},
};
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

impl AppHandler {
    #[allow(clippy::collapsible_if)]
    fn render(&mut self) {
        let app = &mut self.app;
        apply_free_camera(app);
        app.poll_worker();
        // Execute commands queued by menus/toolbox in the previous frame.
        // Dialogs are safe here because no ImGui frame has started yet.
        let queued = std::mem::take(&mut app.queued_actions);
        for action in queued {
            app.perform_action(action);
        }
        // Native folder picker is triggered from the menu callback. We open it
        // here (before the ImGui frame) to keep the callback non-blocking.
        if app.pending_open.take().unwrap_or(false)
            && let Some(dir) = rfd::FileDialog::new().pick_folder()
        {
            app.open_project(dir);
        }
        if app.pending_unpack.take().unwrap_or(false) {
            if let Some(archive) = rfd::FileDialog::new()
                .add_filter("Overlord package", &["prp", "psp", "omp"])
                .add_filter("All files", &["*"])
                .pick_file()
            {
                use treovl_core::engine::container::project::{
                    default_project_dir, unpack_archive,
                };
                // No destination picker: the project folder follows the
                // installation layout (<game>/Extract/<pack>).
                let out_dir = default_project_dir(&archive);
                app.log(format!("[*] Unpacking into {}", out_dir.display()));
                match unpack_archive(&archive, &out_dir) {
                    Ok((count, msg)) => {
                        app.log(format!(
                            "[+] Unpacked {count} items -> {}",
                            out_dir.display()
                        ));
                        if !msg.is_empty() {
                            app.log(msg);
                        }
                        app.open_project(out_dir.clone());
                    }
                    Err(e) => app.log(format!("[!] Unpack failed: {e}")),
                }
            }
        }
        if app.pending_anim.take().unwrap_or(false)
            && let Some(path) = rfd::FileDialog::new().pick_file()
        {
            if let Ok(bytes) = std::fs::read(&path) {
                let json = path.extension().and_then(|e| e.to_str()) == Some("json");
                if let Some(s) = app.scene.as_mut() {
                    match s.load_animation(&bytes, json) {
                        Ok(name) => app.log(format!("[+] Loaded animation: {name}")),
                        Err(e) => app.log(format!("[!] Animation load failed: {e}")),
                    }
                }
            }
        }
        let (Some(device), Some(queue), Some(surface)) = (
            app.device.as_ref(),
            app.queue.as_ref(),
            app.surface.as_ref(),
        ) else {
            return;
        };

        // Real wall-clock delta: a fixed 1/60 made animations run faster on
        // high-refresh monitors and slower when a frame was dropped.
        let now = std::time::Instant::now();
        let frame_delta = app
            .last_frame_time
            .replace(now)
            .map(|prev| (now - prev).as_secs_f32().clamp(0.0, 0.1))
            .unwrap_or(1.0 / 60.0);
        app.imgui.io_mut().set_delta_time(frame_delta);
        // Smoothed FPS for the viewport statistics overlay.
        if frame_delta > 0.0 {
            let instant_fps = 1.0 / frame_delta;
            app.viewport.fps = if app.viewport.fps <= 0.0 {
                instant_fps
            } else {
                app.viewport.fps * 0.9 + instant_fps * 0.1
            };
        }

        if app.pending_texture.take().unwrap_or(false)
            && let Some(path) = rfd::FileDialog::new().pick_file()
        {
            if let Ok(bytes) = std::fs::read(&path) {
                let msg = match app.scene.as_mut() {
                    Some(s) => match s.load_texture(device, queue, &bytes) {
                        Ok(info) => format!("[+] Loaded texture: {info}"),
                        Err(e) => format!("[!] Texture load failed: {e}"),
                    },
                    None => "[!] No scene".to_string(),
                };
                app.log(msg);
            }
        }
        let frame = match surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(f)
            | wgpu::CurrentSurfaceTexture::Suboptimal(f) => f,
            _ => return,
        };
        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        // Load a mesh queued from the Inspector.
        let mut load_msg: Option<String> = None;
        if let Some(path) = app.pending_mesh.take() {
            let is_pack = path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("prp"));
            let loaded = if is_pack {
                app.scene
                    .as_mut()
                    .and_then(|s| s.load_geometry_pack(&path).ok())
            } else {
                std::fs::read(&path).ok().and_then(|bytes| {
                    app.scene
                        .as_mut()
                        .and_then(|s| s.load_mesh(device, queue, &bytes, Some(&path)).ok())
                        .map(|vertices| (vertices, String::new()))
                })
            };
            if let Some((vertices, model)) = loaded {
                app.viewport.skeleton_target = 0;
                app.rig_dirty = false;
                load_msg = Some(if is_pack {
                    format!(
                        "[+] Loaded geometry {model}: {vertices} vertices from {}",
                        path.display()
                    )
                } else {
                    format!(
                        "[+] Loaded mesh: {vertices} vertices from {}",
                        path.display()
                    )
                });
            } else {
                load_msg = Some("[!] Mesh load failed".to_string());
            }
        }
        if let Some(m) = load_msg {
            app.log(m);
        }
        // Render the selected mesh into the offscreen scene texture and register
        // it with the ImGui renderer so the Viewport panel can display it.
        let scene_info = app.scene.as_ref().map(|s| {
            let (t, d, f) = s.timeline();
            (s.is_playing(), t, d, f)
        });
        let terrain_source = app.terrain_source.take();
        let vp = app.viewport.clone();
        // Applying the rig every frame overwrote the embedded palette set by
        // load_mesh(); only apply it when the user actually picks a rig.
        let rig_choice = if app.rig_dirty {
            app.rig_dirty = false;
            Some(
                app.rig_cache
                    .rigs
                    .get(app.rig_cache.selected)
                    .map(|r| (r.bones.clone(), r.name.clone()))
                    .unwrap_or_default(),
            )
        } else {
            None
        };
        let surface_format = app
            .config
            .as_ref()
            .map(|c| c.format)
            .unwrap_or(wgpu::TextureFormat::Bgra8Unorm);
        let scene_tex = {
            let rendered_view = app.scene.as_mut().map(|s| {
                s.set_view_flags(
                    vp.show_grid,
                    vp.show_axes,
                    vp.wireframe,
                    vp.xray,
                    vp.shading,
                );
                s.set_object_toggles(
                    vp.skinning,
                    vp.surface_wire,
                    vp.skin_debug,
                    (vp.skin_debug_bone >= 0).then_some(vp.skin_debug_bone as u32),
                    vp.show_bones,
                    vp.root_motion,
                    vp.smooth_weights,
                    vp.show_skeleton,
                    vp.show_mesh,
                    vp.shadows,
                    vp.ao,
                );
                s.set_fov(vp.fov);
                s.set_skeleton_target(vp.skeleton_target);
                s.set_display_options(vp.brightness, vp.light_set as u8);
                s.set_ssr_strength(vp.ssr_strength);
                s.set_debug_view(vp.debug_view);
                if let Some((bones, name)) = &rig_choice {
                    s.set_active_rig(bones, name);
                }
                s.set_selected(vp.selected_object);
                s.set_selected_level_part(app.selected_level_part);
                s.set_hidden_marker_categories(&vp.hidden_marker_categories);
                s.set_hidden_groups(&vp.hidden_groups);
                s.set_level_culling(vp.cull_level);
                s.set_visibility_buffer(vp.visibility_buffer);
                s.set_lightmap_params(
                    [
                        vp.lightmap_scale[0],
                        vp.lightmap_scale[1],
                        vp.lightmap_offset[0],
                        vp.lightmap_offset[1],
                    ],
                    [
                        vp.lightmap_tuning[0].to_radians(),
                        vp.lightmap_tuning[1],
                        vp.lightmap_tuning[2],
                        vp.lightmap_tuning[3],
                    ],
                );
                s.set_debug_params(vp.mask_debug, vp.tile_debug);
                if let Some(src) = terrain_source.as_ref() {
                    s.set_terrain_gpu(
                        src.grid_w,
                        src.grid_h,
                        &src.tiles,
                        &src.atlas,
                        src.lightmap.as_ref(),
                        src.side_atlas.as_ref(),
                    );
                }
                s.set_far_plane(vp.far_plane);
                s.set_fly_speed(vp.camera_speed);
                // Keep the offscreen texture (and thus camera aspect ratio) in
                // sync with the actual ImGui viewport rectangle.
                s.resize(
                    device,
                    surface_format,
                    vp.view_size[0].max(64.0) as u32,
                    vp.view_size[1].max(64.0) as u32,
                );
                // A render panic must not abort the process: log it and keep
                // the previous frame instead of crashing on level open.
                if let Err(payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    s.render(device, queue, frame_delta);
                })) {
                    let text = if let Some(s) = payload.downcast_ref::<&str>() {
                        (*s).to_string()
                    } else if let Some(s) = payload.downcast_ref::<String>() {
                        s.clone()
                    } else {
                        "unknown panic".to_string()
                    };
                    crate::logs::append("treovl_app.log", &format!("RENDER_PANIC: {text}"));
                }
                s.color_view()
            });
            match (app.renderer.as_mut(), rendered_view) {
                (Some(renderer), Some(v)) => renderer.register_external_texture(&v).ok(),
                _ => None,
            }
        };
        app.scene_tex = scene_tex;

        // Snapshot UI data before borrowing imgui for the frame.
        let log_rc = app.log.clone();
        let status = app.status.clone();
        let resources_snapshot = app.resources.clone();
        let native_snapshot = app.native_leaves.clone();
        let project_dir = app.project_dir.clone();
        let mut selected = app.selected;
        let mut filter = app.filter.clone();
        let mut native_filter = app.native_filter.clone();
        let mut show_new_project = app.show_new_project;
        let mut np_dir = app.new_project_dir.clone();
        let mut np_name = app.new_project_name.clone();
        let mut active_toolbox_tab = app.active_toolbox_tab;
        let is_busy = app.is_busy;
        let progress_value = app.progress_value;
        let progress_label = app.progress_label.clone();
        let log_pack = log_rc.clone();
        let log_new = log_rc.clone();
        let np_dir_new = np_dir.clone();
        let np_name_new = np_name.clone();

        let orbit_delta = Rc::new(RefCell::new((0.0f32, 0.0f32)));
        let zoom_delta = Rc::new(RefCell::new(0.0f32));
        let pan_delta = Rc::new(RefCell::new([0.0f32, 0.0f32, 0.0f32]));
        let load_mesh_path = Rc::new(RefCell::new(None::<PathBuf>));
        let orbit_q = orbit_delta.clone();
        let zoom_q = zoom_delta.clone();
        let pan_q = pan_delta.clone();
        let mesh_q = load_mesh_path.clone();
        let mesh_src = selected
            .and_then(|i| resources_snapshot.get(i))
            .map(|r| PathBuf::from(&r.path));

        app.imgui.io_mut().set_delta_time(1.0 / 60.0);
        let ui = app.imgui.frame();

        // View/S/A/O menu actions queued from the viewport header.
        let pending_view = Rc::new(RefCell::new(None::<u8>));
        let pending_frame = Rc::new(RefCell::new(false));
        let pending_add = Rc::new(RefCell::new(None::<u8>));
        let pending_reset_transform = Rc::new(RefCell::new(false));
        let pending_dup = Rc::new(RefCell::new(false));
        let pending_del = Rc::new(RefCell::new(false));
        let q_view = pending_view.clone();
        let q_frame = pending_frame.clone();
        let q_add = pending_add.clone();
        let q_reset = pending_reset_transform.clone();
        let q_dup = pending_dup.clone();
        let q_del = pending_del.clone();
        let on_view = move |v: u8| {
            *q_view.borrow_mut() = Some(v);
        };
        let on_frame = move || {
            *q_frame.borrow_mut() = true;
        };
        let on_add = move |a: u8| {
            *q_add.borrow_mut() = Some(a);
        };
        let on_reset_transform = move || {
            *q_reset.borrow_mut() = true;
        };
        let on_dup = move || {
            *q_dup.borrow_mut() = true;
        };
        let on_del = move || {
            *q_del.borrow_mut() = true;
        };
        let on_select_object = || {
            // Object selection is tracked in ViewportSettings; kept for future
            // outliner sync / property panel focus.
        };
        let on_orbit = move |dx: f32, dy: f32| {
            let mut q = orbit_q.borrow_mut();
            q.0 += dx;
            q.1 += dy;
        };
        let on_zoom = move |d: f32| {
            *zoom_q.borrow_mut() += d;
        };
        let on_pan = move |right: f32, forward: f32, up: f32| {
            let mut q = pan_q.borrow_mut();
            q[0] += right;
            q[1] += forward;
            q[2] += up;
        };
        let on_load_mesh = move || {
            *mesh_q.borrow_mut() = mesh_src.clone();
        };

        let on_pack = || {
            let Some(dir) = &project_dir else {
                log_pack.borrow_mut().push("[!] No project loaded");
                return;
            };
            let out = dir.join("packed.prp");
            match treovl_core::engine::container::project::pack_archive(dir, &out, 0) {
                Ok(n) => log_pack.borrow_mut().push(format!(
                    "[+] Packed {} bytes -> {}",
                    n,
                    out.display()
                )),
                Err(e) => log_pack.borrow_mut().push(format!("[!] Pack failed: {e}")),
            }
        };
        let on_new = || {
            use treovl_core::engine::container::authoring::{NewProjectOptions, new_project};
            let dir = PathBuf::from(np_dir_new.clone());
            if dir.as_os_str().is_empty() {
                log_new.borrow_mut().push("[!] Choose a directory first");
                return;
            }
            let opts = NewProjectOptions {
                name: np_name_new.clone(),
                ..Default::default()
            };
            match new_project(&dir, &opts) {
                Ok(_) => log_new
                    .borrow_mut()
                    .push(format!("[+] Created project at {}", dir.display())),
                Err(e) => log_new
                    .borrow_mut()
                    .push(format!("[!] New project failed: {e}")),
            }
        };
        let open_requested = Rc::new(RefCell::new(false));
        let open_flag = open_requested.clone();
        let on_open = move || {
            *open_flag.borrow_mut() = true;
        };
        let unpack_requested = Rc::new(RefCell::new(false));
        let unpack_flag = unpack_requested.clone();
        let on_unpack = move || {
            *unpack_flag.borrow_mut() = true;
        };
        let mut sel_native = app.selected_native;
        let mut elem_hex = app.element_hex.clone();
        let mut elem_msg = app.element_msg.clone();
        let pending_open_leaf = Rc::new(RefCell::new(None::<usize>));
        let pending_apply = Rc::new(RefCell::new(None::<(usize, String)>));
        let pending_restore = Rc::new(RefCell::new(None::<usize>));
        let q_open = pending_open_leaf.clone();
        let q_apply = pending_apply.clone();
        let q_restore = pending_restore.clone();
        let on_open_leaf = move |i: usize| {
            *q_open.borrow_mut() = Some(i);
        };
        let on_apply_element = move |i: usize, hex: String| {
            *q_apply.borrow_mut() = Some((i, hex));
        };
        let on_restore_element = move |i: usize| {
            *q_restore.borrow_mut() = Some(i);
        };
        let pending_anim_flag = Rc::new(RefCell::new(false));
        let pending_toggle = Rc::new(RefCell::new(false));
        let pending_scrub = Rc::new(RefCell::new(None::<f32>));
        let q_anim = pending_anim_flag.clone();
        let pending_tex_flag = Rc::new(RefCell::new(false));
        let q_tex = pending_tex_flag.clone();
        let q_toggle = pending_toggle.clone();
        let q_scrub = pending_scrub.clone();
        let on_load_anim = move || {
            *q_anim.borrow_mut() = true;
        };
        let on_load_texture = move || {
            *q_tex.borrow_mut() = true;
        };
        let on_toggle_play = move || {
            *q_toggle.borrow_mut() = true;
        };
        let on_set_time = move |t: f32| {
            *q_scrub.borrow_mut() = Some(t);
        };
        // Real commands queued from menus and toolbox buttons.
        let actions = Rc::new(RefCell::new(Vec::<GuiAction>::new()));
        let q_update = actions.clone();
        let on_update_transform = move || {
            q_update.borrow_mut().push(GuiAction::UpdateTransform);
        };

        let mut show_authoring = app.show_authoring;
        let mut author_parent = app.author_parent.clone();
        let mut author_id = app.author_id;
        let mut show_mods = app.show_mods;
        let mut mod_id = app.mod_id.clone();

        let mut ctx = UiContext {
            shell: crate::ui::ShellUi {
                status: &status,
                log: &log_rc,
                is_busy,
                progress_value,
                progress_label: &progress_label,
                catalog: &app.catalog,
                actions: &actions,
                project: project_dir.as_ref(),
                mono_font: app.fonts.mono,
                bold_font: app.fonts.ui_bold,
                active_toolbox_tab: &mut active_toolbox_tab,
                show_new_project: &mut show_new_project,
                show_authoring: &mut show_authoring,
                author_parent: &mut author_parent,
                author_id: &mut author_id,
                show_mods: &mut show_mods,
                mod_id: &mut mod_id,
                new_project_dir: &mut np_dir,
                new_project_name: &mut np_name,
                on_pack: &on_pack,
                on_new_project: &on_new,
                on_open: &on_open,
                on_unpack: &on_unpack,
            },
            assets: crate::ui::AssetUi {
                resources: &resources_snapshot,
                selected: &mut selected,
                filter: &mut filter,
                native_leaves: &native_snapshot,
                native_filter: &mut native_filter,
                native_leaf: app.native_leaf.as_ref(),
                selected_native: &mut sel_native,
                element_hex: &mut elem_hex,
                element_msg: &mut elem_msg,
                on_open_leaf: &on_open_leaf,
                on_apply_element: &on_apply_element,
                on_restore_element: &on_restore_element,
                character_index: &app.character_index,
                selected_character: &mut app.selected_character,
            },
            scene: crate::ui::SceneUi {
                viewport_settings: &mut app.viewport,
                scene_tex,
                scene_info,
                scene: app.scene.as_ref(),
                tex_preview: &mut app.tex_preview,
                material_editor: &mut app.material_editor,
                class_browser: &mut app.class_browser,
                mesh_stats: &mut app.mesh_stats,
                rig_cache: &mut app.rig_cache,
                facefx_cache: &mut app.facefx_cache,
                transform: &mut app.transform,
                on_update_transform: &on_update_transform,
                entities: &app.entities,
                active_entity: app.active_entity,
                loaded_level: app.loaded_level.as_ref(),
                map_editor: &mut app.map_editor,
                level_explorer_filter: &mut app.level_explorer_filter,
                selected_level_part: &mut app.selected_level_part,
                level_logic: app.level_logic.as_ref(),
                cutscene_editor: &mut app.cutscene_editor,
                on_orbit: &on_orbit,
                on_zoom: &on_zoom,
                on_pan: &on_pan,
                on_select_object: &on_select_object,
                on_view: &on_view,
                on_frame: &on_frame,
                on_add: &on_add,
                on_reset_transform: &on_reset_transform,
                on_dup: &on_dup,
                on_del: &on_del,
                on_toggle_play: &on_toggle_play,
                on_set_time: &on_set_time,
                on_load_mesh: &on_load_mesh,
                on_load_anim: &on_load_anim,
                on_load_texture: &on_load_texture,
            },
            library: crate::ui::LibraryUi {
                asset_library: &app.asset_library,
                library_root: app.library_root.as_ref(),
                library_filter: &mut app.library_filter,
                localization_filter: &mut app.localization_filter,
                library_kind: &mut app.library_kind,
                effects_editor: &mut app.effects_editor,
                selected_quest: &mut app.selected_quest,
                selected_library_asset: &mut app.selected_library_asset,
                quest_edit_fields: &mut app.quest_edit_fields,
                quest_edit_stage: &mut app.quest_edit_stage,
                quest_edit_loaded: &mut app.quest_edit_loaded,
            },
        };
        draw_ui(ui, &mut ctx);
        // Persist popup state and hand queued commands to the next frame.
        app.queued_actions = actions.borrow_mut().drain(..).collect();
        app.show_authoring = show_authoring;
        app.author_parent = author_parent;
        app.author_id = author_id;
        app.show_mods = show_mods;
        app.mod_id = mod_id;

        // Upload decoded texture previews once per newly selected texture.
        // The inspector and the three Material Editor slots share this path.
        let mut pending_previews: Vec<&mut crate::state::TexturePreview> =
            vec![&mut app.tex_preview];
        for slot in app.material_editor.previews.iter_mut() {
            pending_previews.push(slot);
        }
        for preview in pending_previews {
            if let Some((rgba, tw, th)) = preview.pending.take() {
                let texture = device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("texture-preview"),
                    size: wgpu::Extent3d {
                        width: tw.max(1),
                        height: th.max(1),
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
                queue.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: &texture,
                        mip_level: 0,
                        origin: wgpu::Origin3d::ZERO,
                        aspect: wgpu::TextureAspect::All,
                    },
                    &rgba,
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(tw * 4),
                        rows_per_image: Some(th),
                    },
                    wgpu::Extent3d {
                        width: tw.max(1),
                        height: th.max(1),
                        depth_or_array_layers: 1,
                    },
                );
                let view = texture.create_view(&Default::default());
                let id = app
                    .renderer
                    .as_mut()
                    .and_then(|r| r.register_external_texture(&view).ok());
                preview.texture = Some(texture);
                preview.id = id;
            }
        }
        update_material_sphere(&mut app.material_editor, device, queue, &mut app.renderer);
        // Apply View / Add / Object menu actions from the viewport header.
        if let Some(v) = pending_view.borrow_mut().take() {
            if let Some(s) = app.scene.as_mut() {
                s.set_named_view(v);
            }
        }
        if *pending_frame.borrow() {
            if let Some(s) = app.scene.as_mut() {
                s.set_named_view(0);
            }
        }
        if let Some(a) = pending_add.borrow_mut().take() {
            let (kind, name) = match a {
                0 => ("Mesh", format!("Cube {}", app.entities.len() + 1)),
                1 => ("Light", format!("Point Light {}", app.entities.len() + 1)),
                2 => ("Camera", format!("Camera {}", app.entities.len() + 1)),
                _ => ("Unknown", "Entity".to_string()),
            };
            if a == 0 {
                if let (Some(d), Some(q)) = (app.device.as_ref(), app.queue.as_ref())
                    && let Some(s) = app.scene.as_mut()
                {
                    s.load_default_cube(d, q);
                }
            }
            app.entities.push(SceneEntity {
                name: name.clone(),
                kind,
                transform: [[0.0; 3], [0.0; 3], [1.0; 3]],
            });
            app.active_entity = Some(app.entities.len() - 1);
            app.transform = [[0.0; 3], [0.0; 3], [1.0; 3]];
            app.log(format!("[+] Added {kind} entity '{name}'"));
        }
        if *pending_reset_transform.borrow() {
            if let Some(s) = app.scene.as_mut() {
                s.reset_object();
            }
            app.transform = [[0.0; 3], [0.0; 3], [1.0; 3]];
            if let Some(i) = app.active_entity
                && let Some(e) = app.entities.get_mut(i)
            {
                e.transform = app.transform;
            }
            app.log("[*] Transform reset (location=0, rotation=0, scale=1)");
        }
        if *pending_dup.borrow() {
            if let Some(i) = app.active_entity
                && let Some(src) = app.entities.get(i).cloned()
            {
                let copy = SceneEntity {
                    name: format!("{} copy", src.name),
                    ..src
                };
                app.entities.push(copy);
                app.active_entity = Some(app.entities.len() - 1);
                app.log("[+] Duplicated entity");
            } else {
                app.log("[!] No active entity to duplicate");
            }
        }
        if *pending_del.borrow() {
            if let Some(i) = app.active_entity.take() {
                if let Some(e) = app.entities.get(i)
                    && e.kind == "Mesh"
                    && let (Some(d), Some(q)) = (app.device.as_ref(), app.queue.as_ref())
                    && let Some(s) = app.scene.as_mut()
                {
                    s.load_default_cube(d, q);
                }
                if i < app.entities.len() {
                    app.entities.remove(i);
                }
                app.log("[+] Deleted entity");
            }
            app.selected = None;
            app.viewport.selected_object = false;
        }
        {
            let (dx, dy) = *orbit_delta.borrow();
            let moved = dx.abs() > 0.001 || dy.abs() > 0.001;
            if let Some(s) = app.scene.as_mut().filter(|_| moved) {
                s.orbit(dx, dy);
            }
            let z = *zoom_delta.borrow();
            if z != 0.0
                && let Some(s) = app.scene.as_mut()
            {
                s.zoom(z);
            }
            let pan = *pan_delta.borrow();
            if pan != [0.0, 0.0, 0.0]
                && let Some(s) = app.scene.as_mut()
            {
                s.pan(pan[0], pan[1], pan[2]);
            }
            *pan_delta.borrow_mut() = [0.0, 0.0, 0.0];
            *orbit_delta.borrow_mut() = (0.0, 0.0);
            *zoom_delta.borrow_mut() = 0.0;
            let mp = load_mesh_path.borrow();
            if mp.is_some() {
                app.pending_mesh = mp.clone();
            }
        }
        // Auto-load a mesh when a new Mesh Resource is selected in the explorer.
        if selected != app.last_loaded_selection {
            if let Some(idx) = selected {
                if let Some(r) = resources_snapshot.get(idx) {
                    if r.kind_name.to_lowercase().contains("mesh")
                        || std::path::Path::new(&r.path)
                            .extension()
                            .is_some_and(|ext| ext.eq_ignore_ascii_case("prp"))
                    {
                        app.pending_mesh = Some(PathBuf::from(&r.path));
                    }
                }
            }
            // Any selection marks the object as active ΓåÆ original renders gizmo.
            app.viewport.selected_object = selected.is_some();
            app.last_loaded_selection = selected;
        }
        if *pending_anim_flag.borrow() {
            app.pending_anim = Some(true);
        }
        if *pending_tex_flag.borrow() {
            app.pending_texture = Some(true);
        }
        if *pending_toggle.borrow() {
            if let Some(s) = app.scene.as_mut() {
                s.toggle_play();
            }
        }
        if let Some(t) = pending_scrub.borrow_mut().take() {
            if let Some(s) = app.scene.as_mut() {
                s.set_time(t);
            }
        }
        // Apply native editor actions queued from the UI.
        if let Some(i) = pending_open_leaf.borrow_mut().take() {
            if let (Some(dir), Some(le)) = (&project_dir, native_snapshot.get(i)) {
                use treovl_core::engine::container::native_edit::open_leaf;
                match open_leaf(dir, &le.path) {
                    Ok(leaf) => {
                        app.native_leaf = Some(leaf);
                        app.element_msg = "Leaf opened".to_string();
                        app.element_hex.clear();
                    }
                    Err(e) => app.element_msg = format!("Open failed: {e}"),
                }
            }
        }
        if let Some((i, hex)) = pending_apply.borrow_mut().take() {
            if let (Some(dir), Some(leaf)) = (&project_dir, app.native_leaf.as_mut()) {
                let bytes: Result<Vec<u8>, _> = hex
                    .split_whitespace()
                    .map(|b| u8::from_str_radix(b, 16))
                    .collect();
                match bytes {
                    Ok(b) if i < leaf.elements.len() => {
                        leaf.elements[i].raw = b;
                        use treovl_core::engine::container::native_edit::save_leaf;
                        match save_leaf(
                            dir,
                            &leaf.chunk_rel_path,
                            leaf.type_id,
                            leaf.has_magic,
                            &leaf.elements,
                        ) {
                            Ok(_) => app.element_msg = "Element applied".to_string(),
                            Err(e) => app.element_msg = format!("Apply failed: {e}"),
                        }
                    }
                    Ok(_) => app.element_msg = "Bad element index".to_string(),
                    Err(e) => app.element_msg = format!("Bad hex: {e}"),
                }
            }
        }
        if let Some(i) = pending_restore.borrow_mut().take() {
            if let Some(leaf) = app.native_leaf.as_mut() {
                let id = leaf.elements.get(i).map(|e| e.id);
                if let Some(id) = id {
                    use treovl_core::engine::container::native_edit::restore_element;
                    match restore_element(leaf, id) {
                        Ok(_) => app.element_msg = "Element restored".to_string(),
                        Err(e) => app.element_msg = format!("Restore failed: {e}"),
                    }
                }
            }
        }
        app.selected_native = sel_native;
        app.element_hex = elem_hex;
        app.element_msg = elem_msg;
        app.selected = selected;
        app.filter = filter;
        app.native_filter = native_filter;
        app.show_new_project = show_new_project;
        app.new_project_dir = np_dir;
        app.new_project_name = np_name;
        app.active_toolbox_tab = active_toolbox_tab;
        app.pending_open = Some(*open_requested.borrow());
        app.pending_unpack = Some(*unpack_requested.borrow());

        let consumer = app
            .renderer
            .as_ref()
            .unwrap()
            .renderer_consumer()
            .expect("renderer consumer");
        let draw_frame = app.imgui.render(consumer);
        let extent = dear_imgui_wgpu::FramebufferExtent::from_texture(&frame.texture);

        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("imgui-encoder"),
        });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("imgui-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.06,
                            g: 0.06,
                            b: 0.07,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                multiview_mask: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            let _ = app
                .renderer
                .as_mut()
                .unwrap()
                .render(draw_frame, &mut pass, extent);
        }
        queue.submit(std::iter::once(encoder.finish()));
        queue.present(frame);
    }
}
