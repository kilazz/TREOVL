//! TREOVL - Dear ImGui frontend.
//!
//! Reuses `treovl-core` for all domain logic (unpack/pack, scan, authoring).
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use dear_imgui_rs::{Condition, Context, Ui};
use dear_imgui_winit::WinitPlatform;
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::window::{Window, WindowId};

// ---------------------------------------------------------------------------
// Application state
// ---------------------------------------------------------------------------

#[derive(Default)]
struct LogBuffer {
    lines: Vec<String>,
}

impl LogBuffer {
    fn push(&mut self, s: impl Into<String>) {
        self.lines.push(s.into());
        if self.lines.len() > 500 {
            self.lines.remove(0);
        }
    }
}

#[derive(Clone)]
struct ResourceEntry {
    display_name: String,
    kind_name: String,
    path: String,
    size: String,
}

#[derive(Clone)]
struct NativeLeaf {
    name: String,
    path: String,
    depth: usize,
}

struct App {
    imgui: Context,
    platform: WinitPlatform,
    window: Option<Arc<Window>>,
    renderer: Option<dear_imgui_wgpu::WgpuRenderer>,
    device: Option<wgpu::Device>,
    queue: Option<wgpu::Queue>,
    surface: Option<wgpu::Surface<'static>>,
    config: Option<wgpu::SurfaceConfiguration>,

    log: Rc<RefCell<LogBuffer>>,
    resources: Vec<ResourceEntry>,
    native_leaves: Vec<NativeLeaf>,
    project_dir: Option<PathBuf>,
    selected: Option<usize>,
    filter: String,
    native_filter: String,
    status: String,

    new_project_dir: String,
    new_project_name: String,
    show_new_project: bool,
    pending_open: Option<bool>,
}

impl App {
    fn new() -> Self {
        let mut imgui = Context::create();
        let platform = WinitPlatform::new(&mut imgui).expect("winit platform");
        let mut log = LogBuffer::default();
        log.push("[*] TREOVL ImGui frontend initialized.");
        Self {
            imgui,
            platform,
            window: None,
            renderer: None,
            device: None,
            queue: None,
            surface: None,
            config: None,
            log: Rc::new(RefCell::new(log)),
            resources: Vec::new(),
            native_leaves: Vec::new(),
            project_dir: None,
            selected: None,
            filter: String::new(),
            native_filter: String::new(),
            status: "No project loaded".into(),
            new_project_dir: String::new(),
            new_project_name: "NewPackage".into(),
            show_new_project: false,
            pending_open: None,
        }
    }

    fn log(&self, s: impl Into<String>) {
        self.log.borrow_mut().push(s);
    }

    fn open_project(&mut self, dir: PathBuf) {
        let items = treovl_core::engine::project::scan::scan_project_assets(&dir);
        self.resources = items
            .iter()
            .map(|i| ResourceEntry {
                display_name: i.display_name.clone(),
                kind_name: i.kind_name.to_string(),
                path: i.path.to_string_lossy().to_string(),
                size: format!("{}B", i.size_bytes),
            })
            .collect();
        // Build native tree from project.json
        self.native_leaves.clear();
        if let Ok(text) = std::fs::read_to_string(dir.join("project.json"))
            && let Ok(manifest) = serde_json::from_str::<serde_json::Value>(&text)
        {
                fn walk(node: &serde_json::Value, depth: usize, out: &mut Vec<NativeLeaf>) {
                    let id = node["id"].as_u64().unwrap_or(0);
                    let is_container = node["is_container"].as_bool().unwrap_or(false);
                    if is_container {
                        out.push(NativeLeaf {
                            name: format!("container ({} children)", node["children"].as_array().map(|a| a.len()).unwrap_or(0)),
                            path: format!("/{:X}", id),
                            depth,
                        });
                        if let Some(children) = node["children"].as_array() {
                            for c in children {
                                walk(c, depth + 1, out);
                            }
                        }
                    } else if let Some(fp) = node["file_path"].as_str() {
                        let name = fp.rsplit('/').next().unwrap_or(fp);
                        out.push(NativeLeaf {
                            name: name.to_string(),
                            path: fp.to_string(),
                            depth,
                        });
                    }
                }
                if let Some(root) = manifest.get("root") {
                    walk(root, 0, &mut self.native_leaves);
                }
        }
        self.project_dir = Some(dir.clone());
        self.status = format!("{} items", self.resources.len());
        self.log(format!("[+] Opened project {} ({} items, {} native leaves)", dir.display(), self.resources.len(), self.native_leaves.len()));
    }
}

// ---------------------------------------------------------------------------
// UI drawing
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn draw_ui(
    ui: &Ui,
    status: &str,
    log: &Rc<RefCell<LogBuffer>>,
    resources: &[ResourceEntry],
    native_leaves: &[NativeLeaf],
    selected: &mut Option<usize>,
    filter: &mut String,
    native_filter: &mut String,
    show_new_project: &mut bool,
    new_project_dir: &mut String,
    new_project_name: &mut String,
    on_pack: &dyn Fn(),
    on_new_project: &dyn Fn(),
    on_open: &dyn Fn(),
) {
    // Full-window dockspace host
    let dock_id = ui
        .dockspace()
        .main_viewport()
        .flags(dear_imgui_rs::DockNodeFlags::AUTO_HIDE_TAB_BAR)
        .build()
        .ok();

    draw_menu_bar(ui, status, on_pack, on_open, show_new_project);

    if let Some(id) = dock_id {
        ui.set_next_window_dock_id(id);
    }
    ui.window("Resources")
        .size([280.0, 600.0], Condition::FirstUseEver)
        .build(|| draw_resources(ui, resources, selected, filter));

    if let Some(id) = dock_id {
        ui.set_next_window_dock_id(id);
    }
    ui.window("Viewport")
        .size([640.0, 600.0], Condition::FirstUseEver)
        .build(|| {
            ui.text("3D viewport (scene integration in progress)");
            ui.separator();
            ui.text_wrapped("Select a mesh resource in the left panel.");
        });

    if let Some(id) = dock_id {
        ui.set_next_window_dock_id(id);
    }
    ui.window("Inspector")
        .size([300.0, 600.0], Condition::FirstUseEver)
        .build(|| draw_inspector(ui, resources, *selected));

    if let Some(id) = dock_id {
        ui.set_next_window_dock_id(id);
    }
    ui.window("Native Editor")
        .size([320.0, 400.0], Condition::FirstUseEver)
        .build(|| draw_native_tree(ui, native_leaves, native_filter));

    if let Some(id) = dock_id {
        ui.set_next_window_dock_id(id);
    }
    ui.window("Terminal Log")
        .size([1000.0, 160.0], Condition::FirstUseEver)
        .build(|| draw_log(ui, log));

    if *show_new_project {
        ui.open_popup("New Project");
    }
    if let Some(_popup) = ui.begin_popup("New Project") {
        ui.text("Directory:");
        ui.input_text("##np_dir", new_project_dir).build();
        ui.text("Package name:");
        ui.input_text("##np_name", new_project_name).build();
        if ui.button("Create") {
            on_new_project();
            ui.close_current_popup();
        }
        ui.same_line();
        if ui.button("Cancel") {
            *show_new_project = false;
            ui.close_current_popup();
        }
    }
}

fn draw_menu_bar(
    ui: &Ui,
    status: &str,
    on_pack: &dyn Fn(),
    on_open: &dyn Fn(),
    show_new_project: &mut bool,
) {
    if let Some(_bar) = ui.begin_main_menu_bar() {
        if let Some(menu) = ui.begin_menu("File") {
            if ui.menu_item("New Project...") {
                *show_new_project = true;
            }
            if ui.menu_item("Open Project...") {
                on_open();
            }
            ui.separator();
            if ui.menu_item("Pack Project") {
                on_pack();
            }
            menu.end();
        }
        if let Some(menu) = ui.begin_menu("Project") {
            if ui.menu_item("Unpack PRP...") {
                // CLI handles unpack for now.
            }
            menu.end();
        }
        ui.text(status);
    }
}

fn draw_resources(ui: &Ui, resources: &[ResourceEntry], selected: &mut Option<usize>, filter: &mut String) {
    ui.input_text("##filter", filter).build();
    ui.separator();
    let f = filter.to_lowercase();
    for (idx, r) in resources.iter().enumerate() {
        if !f.is_empty() && !r.display_name.to_lowercase().contains(&f) && !r.kind_name.to_lowercase().contains(&f) {
            continue;
        }
        let label = format!("{}\n{} | {}", r.display_name, r.kind_name, r.size);
        if ui.selectable_config(&label).selected(*selected == Some(idx)).build() {
            *selected = Some(idx);
        }
    }
}

fn draw_inspector(ui: &Ui, resources: &[ResourceEntry], selected: Option<usize>) {
    if let Some(idx) = selected {
        if let Some(r) = resources.get(idx) {
            ui.text(&r.display_name);
            ui.separator();
            ui.text(format!("Kind: {}", r.kind_name));
            ui.text(format!("Size: {}", r.size));
            ui.text_wrapped(format!("Path: {}", r.path));
        }
    } else {
        ui.text("No resource selected");
    }
}

fn draw_native_tree(ui: &Ui, leaves: &[NativeLeaf], filter: &mut String) {
    ui.input_text("##native_filter", filter).build();
    ui.separator();
    let f = filter.to_lowercase();
    for leaf in leaves {
        if !f.is_empty() && !leaf.name.to_lowercase().contains(&f) && !leaf.path.to_lowercase().contains(&f) {
            continue;
        }
        let indent = "    ".repeat(leaf.depth.min(12));
        ui.text(format!("{}{}", indent, leaf.name));
    }
}

fn draw_log(ui: &Ui, log: &Rc<RefCell<LogBuffer>>) {
    let borrowed = log.borrow();
    for line in &borrowed.lines {
        ui.text(line);
    }
    drop(borrowed);
    if ui.button("Clear") {
        log.borrow_mut().lines.clear();
    }
}

// ---------------------------------------------------------------------------
// WGPU / winit boilerplate
// ---------------------------------------------------------------------------

struct AppHandler {
    app: App,
}

impl ApplicationHandler for AppHandler {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.app.window.is_some() {
            return;
        }
        let attrs = Window::default_attributes()
            .with_title("Overlord Modding Studio - ImGui")
            .with_inner_size(winit::dpi::LogicalSize::new(1360, 860));
        let window = Arc::new(event_loop.create_window(attrs).expect("window"));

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
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("treovl-imgui"),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits::default(),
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

        self.app.imgui.io_mut().set_display_size([size.width as f32, size.height as f32]);
        let renderer = dear_imgui_wgpu::WgpuRenderer::new(
            dear_imgui_wgpu::WgpuInitInfo::new(device.clone(), queue.clone(), config.format),
            &mut self.app.imgui,
        )
        .expect("renderer");

        self.app.window = Some(window);
        self.app.surface = Some(surface);
        self.app.config = Some(config);
        self.app.device = Some(device);
        self.app.queue = Some(queue);
        self.app.renderer = Some(renderer);
        self.app.log("[+] WGPU renderer initialized.");
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let Some(window) = self.app.window.as_ref() else { return };
        if window.id() != id { return; }

        let _ = self.app.platform.handle_event(
            &mut self.app.imgui,
            &winit::event::Event::<()>::WindowEvent { window_id: id, event: event.clone() },
        );
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                if let (Some(device), Some(surface), Some(config)) =
                    (&self.app.device, &self.app.surface, &mut self.app.config)
                {
                    config.width = size.width.max(1);
                    config.height = size.height.max(1);
                    surface.configure(device, config);
                    self.app.imgui.io_mut().set_display_size([size.width as f32, size.height as f32]);
                }
            }
            WindowEvent::RedrawRequested => self.render(),
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(w) = self.app.window.as_ref() {
            w.request_redraw();
        }
    }
}

impl AppHandler {
    fn render(&mut self) {
        let app = &mut self.app;
        // Native folder picker is triggered from the menu callback. We open it
        // here (before the ImGui frame) to keep the callback non-blocking.
        if app.pending_open.take().unwrap_or(false)
            && let Some(dir) = rfd::FileDialog::new().pick_folder()
        {
            app.open_project(dir);
        }
        let (Some(device), Some(queue), Some(surface), Some(renderer)) = (
            app.device.as_ref(),
            app.queue.as_ref(),
            app.surface.as_ref(),
            app.renderer.as_mut(),
        ) else { return };

        let frame = match surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(f) | wgpu::CurrentSurfaceTexture::Suboptimal(f) => f,
            _ => return,
        };
        let view = frame.texture.create_view(&wgpu::TextureViewDescriptor::default());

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
        let log_pack = log_rc.clone();
        let log_new = log_rc.clone();
        let np_dir_new = np_dir.clone();
        let np_name_new = np_name.clone();

        app.imgui.io_mut().set_delta_time(1.0 / 60.0);
        let ui = app.imgui.frame();

        let on_pack = || {
            let Some(dir) = &project_dir else {
                log_pack.borrow_mut().push("[!] No project loaded");
                return;
            };
            let out = dir.join("packed.prp");
            match treovl_core::engine::container::project::pack_archive(dir, &out, 0) {
                Ok(n) => log_pack.borrow_mut().push(format!("[+] Packed {} bytes -> {}", n, out.display())),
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
            let opts = NewProjectOptions { name: np_name_new.clone(), ..Default::default() };
            match new_project(&dir, &opts) {
                Ok(_) => log_new.borrow_mut().push(format!("[+] Created project at {}", dir.display())),
                Err(e) => log_new.borrow_mut().push(format!("[!] New project failed: {e}")),
            }
        };
        let open_requested = Rc::new(RefCell::new(false));
        let open_flag = open_requested.clone();
        let on_open = move || {
            *open_flag.borrow_mut() = true;
        };

        draw_ui(
            ui, &status, &log_rc, &resources_snapshot, &native_snapshot, &mut selected,
            &mut filter, &mut native_filter, &mut show_new_project, &mut np_dir, &mut np_name,
            &on_pack, &on_new, &on_open,
        );
        app.selected = selected;
        app.filter = filter;
        app.native_filter = native_filter;
        app.show_new_project = show_new_project;
        app.new_project_dir = np_dir;
        app.new_project_name = np_name;
        app.pending_open = Some(*open_requested.borrow());

        let consumer = renderer.renderer_consumer().expect("renderer consumer");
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
                        load: wgpu::LoadOp::Clear(wgpu::Color { r: 0.06, g: 0.06, b: 0.07, a: 1.0 }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                multiview_mask: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            let _ = renderer.render(draw_frame, &mut pass, extent);
        }
        queue.submit(std::iter::once(encoder.finish()));
        queue.present(frame);
    }
}

fn main() {
    let event_loop = EventLoop::new().expect("event loop");
    let mut handler = AppHandler { app: App::new() };
    event_loop.run_app(&mut handler).expect("run");
}
