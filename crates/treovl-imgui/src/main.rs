//! TREOVL - Dear ImGui frontend.
//!
//! Reuses `treovl-core` for all domain logic (unpack/pack, scan, authoring).
mod i18n;
mod icons;
mod scene;
mod theme;

use std::cell::RefCell;
use std::path::{Path, PathBuf};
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
    /// Editable asset file in `edit/` (JSON/HLSL/LUA), if any.
    edit_path: String,
    is_modified: bool,
}

/// One property row from the selected asset JSON.
#[derive(Clone)]
struct PropertyRow {
    key: String,
    value: String,
}

#[derive(Clone)]
struct NativeLeaf {
    name: String,
    path: String,
    depth: usize,
}

/// Real commands queued from menus/toolbox and executed at frame start.
/// Every variant performs actual work (or opens a native file dialog), unlike
/// the old log-only placeholders.
#[derive(Clone, Debug)]
enum GuiAction {
    OpenAssetsFolder,
    CleanRebuild,
    MassUnpack,
    AddLeaf { parent: String, id: Option<u32> },
    AddContainer { parent: String, id: Option<u32> },
    GenerateFaceFxDumps,
    CreatePatch,
    ApplyPatch,
    ApplyMod { id: String },
    ApplyProfile,
    RevertMod { id: String },
    PackageMod,
    InstallModPackage,
    /// Toolbox button: (tab index, button index).
    Convert { tab: usize, idx: usize },
    ExportImage,
    ReplaceImage,
    ValidateChunk,
    DumpTagTree,
    ResetVanilla,
    LoadAnim(PathBuf),
    LoadFaceFx { index: usize, name: String },
}

/// State for the texture preview shown in the inspector.
#[derive(Default)]
struct TexturePreview {
    path: String,
    width: u32,
    height: u32,
    format: String,
    /// RGBA8 bytes waiting to be uploaded to a GPU texture.
    pending: Option<(Vec<u8>, u32, u32)>,
    texture: Option<wgpu::Texture>,
    id: Option<dear_imgui_wgpu::ExternalTextureId>,
}

/// Convert an absolute chunk path into the `data/...` relative form expected
/// by `native_edit::write_leaf_bytes` (so pack will not revert the edit).
fn chunk_rel_path(path: &Path, project_dir: &Path) -> Option<String> {
    let rel = path.strip_prefix(project_dir).unwrap_or(path);
    let parts: Vec<String> = rel
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect();
    parts
        .iter()
        .position(|p| p == "data")
        .map(|i| parts[i..].join("/"))
}

/// Pick the source chunk: prefer the selected resource when it looks relevant,
/// otherwise let the user choose a file.
fn pick_source(app: &App, kind_hint: &str, exts: &[&str]) -> Option<PathBuf> {
    if let Some(idx) = app.selected
        && let Some(r) = app.resources.get(idx)
        && r.kind_name.to_lowercase().contains(kind_hint)
    {
        return Some(PathBuf::from(&r.path));
    }
    let mut dialog = rfd::FileDialog::new();
    if let Some(dir) = &app.project_dir {
        dialog = dialog.set_directory(dir);
    }
    dialog.add_filter("Source chunk", exts).pick_file()
}

/// Pick the target chunk for an import operation.
fn pick_target(app: &App, kind_hint: &str, exts: &[&str]) -> Option<PathBuf> {
    pick_source(app, kind_hint, exts)
}

fn save_dialog(name: &str, ext: &str) -> Option<PathBuf> {
    rfd::FileDialog::new()
        .set_file_name(name)
        .add_filter(ext, &[ext])
        .save_file()
}

/// Viewport display settings (Blender-style shading / overlays / gizmos).
#[derive(Clone)]
pub struct ViewportSettings {
    pub show_floor: bool,
    pub show_axes: bool,
    pub show_grid: bool,
    pub grid_subdiv: i32,
    pub show_stats: bool,
    pub show_bones: bool,
    pub wireframe: bool,
    pub shading: u8,    // 0 Studio, 1 MatCap, 2 Flat, 3 Scene Lights
    pub color_mode: u8, // 0 Theme, 1 Object, 2 Random
    pub xray: bool,
    pub show_gizmos: bool,
    pub gizmo_move: bool,
    pub gizmo_rotate: bool,
    pub gizmo_scale: bool,
    pub orientation: u8,       // 0 Global, 1 Local, 2 View, 3 Cursor
    pub select_mode: u8,       // 0 Select Box, 1 Circle, 2 Lasso
    pub active_tool: u8,       // 0 Select, 1 Cursor, 2 Move, 3 Rotate, 4 Scale
    pub selected_object: bool, // true when the cube is selected via viewport click
    pub view_size: [f32; 2],   // last measured 3D viewport size (set by draw_ui)
    // 3D Object Entity Editor toggles (mirrors the original Slint toolbar).
    pub skinning: bool,
    pub root_motion: bool,
    pub show_mesh: bool,
    pub show_skeleton: bool,
    pub names: bool,
    pub vertex_labels: bool,
    pub smooth_weights: bool,
    pub skin_weights: bool,
    pub surface_wire: bool,
    pub together: bool,
    pub fov: f32,
    pub brightness: f32,
    pub light_set: usize,
    pub body_anim: usize,
    pub facefx_anim: usize,
    pub skin_debug_bone: i32, // -1 = all bones
}

impl Default for ViewportSettings {
    fn default() -> Self {
        Self {
            show_floor: true,
            show_axes: true,
            show_grid: true,
            grid_subdiv: 10,
            show_stats: true,
            show_bones: true,
            wireframe: false,
            shading: 0,
            color_mode: 0,
            xray: false,
            show_gizmos: true,
            gizmo_move: true,
            gizmo_rotate: true,
            gizmo_scale: true,
            orientation: 0,
            select_mode: 0,
            active_tool: 2,
            selected_object: false,
            view_size: [640.0, 480.0],
            skinning: true,
            root_motion: false,
            show_mesh: true,
            show_skeleton: true,
            names: false,
            vertex_labels: false,
            smooth_weights: true,
            skin_weights: false,
            surface_wire: false,
            together: false,
            fov: 45.0,
            brightness: 0.7,
            light_set: 0,
            body_anim: 0,
            facefx_anim: 0,
            skin_debug_bone: -1,
        }
    }
}

struct App {
    catalog: i18n::Catalog,
    fonts: theme::Fonts,
    imgui: Context,
    platform: WinitPlatform,
    window: Option<Arc<Window>>,
    renderer: Option<dear_imgui_wgpu::WgpuRenderer>,
    device: Option<wgpu::Device>,
    queue: Option<wgpu::Queue>,
    surface: Option<wgpu::Surface<'static>>,
    config: Option<wgpu::SurfaceConfiguration>,
    scene: Option<scene::SceneRenderer>,
    viewport: ViewportSettings,
    scene_tex: Option<dear_imgui_wgpu::ExternalTextureId>,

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
    // Slint workspace panel state
    left_panel_visible: bool,
    right_panel_visible: bool,
    active_toolbox_tab: usize,
    // Slint layout: draggable panel widths
    sidebar_width: f32,
    inspector_width: f32,
    log_height: f32,
    // Slint async progress state
    is_busy: bool,
    progress_value: f32,
    progress_label: String,
    pending_open: Option<bool>,
    pending_unpack: Option<bool>,
    pending_mesh: Option<PathBuf>,
    pending_anim: Option<bool>,
    pending_texture: Option<bool>,
    /// Commands collected from the UI, drained at the start of the next frame.
    queued_actions: Vec<GuiAction>,
    /// Authoring popup state (Add Leaf / Add Container).
    author_parent: String,
    author_id: i32,
    show_authoring: bool,
    /// Mod manager popup state.
    mod_id: String,
    show_mods: bool,
    /// Texture inspector state.
    tex_preview: TexturePreview,
    /// Last selection index for which a mesh was auto-loaded into the viewport.
    last_loaded_selection: Option<usize>,
    /// Native leaf currently open for element-level editing.
    native_leaf: Option<treovl_core::engine::container::native_edit::NativeLeaf>,
    selected_native: Option<usize>,
    element_hex: String,
    element_msg: String,
}

impl App {
    fn new() -> Self {
        let mut imgui = Context::create();
        let flags = imgui.io().config_flags() | dear_imgui_rs::ConfigFlags::DOCKING_ENABLE;
        imgui.io_mut().set_config_flags(flags);
        theme::apply(&mut imgui);
        let fonts = theme::load_fonts(&imgui);
        let platform = WinitPlatform::new(&mut imgui).expect("winit platform");
        let mut log = LogBuffer::default();
        log.push("[*] TREOVL ImGui frontend initialized.");
        Self {
            catalog: i18n::Catalog::embedded(),
            fonts,
            imgui,
            platform,
            window: None,
            renderer: None,
            device: None,
            queue: None,
            surface: None,
            config: None,
            scene: None,
            viewport: ViewportSettings::default(),
            scene_tex: None,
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
            left_panel_visible: true,
            right_panel_visible: true,
            active_toolbox_tab: 0,
            sidebar_width: 300.0,
            inspector_width: 260.0,
            log_height: 120.0,
            is_busy: false,
            progress_value: 0.0,
            progress_label: String::new(),
            pending_open: None,
            pending_unpack: None,
            pending_mesh: None,
            pending_anim: None,
            pending_texture: None,
            queued_actions: Vec::new(),
            author_parent: "0/23".into(),
            author_id: -1,
            show_authoring: false,
            mod_id: String::new(),
            show_mods: false,
            tex_preview: TexturePreview::default(),
            last_loaded_selection: None,
            native_leaf: None,
            selected_native: None,
            element_hex: String::new(),
            element_msg: String::new(),
        }
    }

    fn log(&self, s: impl Into<String>) {
        self.log.borrow_mut().push(s);
    }

    /// Persist modified chunk bytes through the native-edit write path so that
    /// `pack` keeps the edit instead of restoring the baseline chunk.
    fn write_chunk(&self, path: &Path, bytes: &[u8]) -> anyhow::Result<()> {
        let rel = self
            .project_dir
            .as_deref()
            .and_then(|d| chunk_rel_path(path, d));
        if let (Some(dir), Some(rel)) = (self.project_dir.as_ref(), rel) {
            treovl_core::engine::container::native_edit::write_leaf_bytes(dir, &rel, bytes)
        } else {
            std::fs::write(path, bytes)?;
            Ok(())
        }
    }

    fn selected_chunk(&self) -> Option<PathBuf> {
        self.selected
            .and_then(|i| self.resources.get(i))
            .map(|r| PathBuf::from(&r.path))
    }

    fn refresh_after_edit(&mut self) {
        if let Some(dir) = self.project_dir.clone() {
            self.open_project(dir);
        }
    }

    /// Execute a queued command. File dialogs are safe here because this runs
    /// at the start of `render()`, before the ImGui frame is started.
    fn perform_action(&mut self, action: GuiAction) {
        use treovl_core::engine::container::authoring::{add_container, add_leaf};
        use treovl_core::engine::container::project::unpack_archive_with_options;
        use treovl_core::engine::container::sync::clean_rebuild_project;
        use treovl_core::engine::mods::ModManager;

        match action {
            GuiAction::OpenAssetsFolder => {
                if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                    self.open_project(dir);
                }
            }
            GuiAction::CleanRebuild => {
                let Some(dir) = self.project_dir.clone() else {
                    self.log("[!] No project loaded");
                    return;
                };
                match clean_rebuild_project(&dir) {
                    Ok(n) => {
                        self.log(format!("[+] Clean rebuild: {n} chunks restored"));
                        self.refresh_after_edit();
                    }
                    Err(e) => self.log(format!("[!] Clean rebuild failed: {e}")),
                }
            }
            GuiAction::MassUnpack => {
                let Some(src) = rfd::FileDialog::new().pick_folder() else {
                    return;
                };
                let Some(dst) = rfd::FileDialog::new().pick_folder() else {
                    return;
                };
                let mut total = 0usize;
                let mut failed = 0usize;
                if let Ok(entries) = std::fs::read_dir(&src) {
                    for entry in entries.flatten() {
                        let path = entry.path();
                        let ext = path
                            .extension()
                            .and_then(|e| e.to_str())
                            .unwrap_or("")
                            .to_lowercase();
                        if !matches!(ext.as_str(), "prp" | "psp" | "omp") {
                            continue;
                        }
                        let stem = path
                            .file_stem()
                            .map(|s| s.to_string_lossy().into_owned())
                            .unwrap_or_else(|| "archive".into());
                        let out = dst.join(stem);
                        if let Err(e) = std::fs::create_dir_all(&out) {
                            self.log(format!("[!] Cannot create {}: {e}", out.display()));
                            failed += 1;
                            continue;
                        }
                        match unpack_archive_with_options(&path, &out, None, false) {
                            Ok((count, _)) => {
                                total += count;
                                self.log(format!(
                                    "[+] Unpacked {count} chunks from {} -> {}",
                                    path.file_name().unwrap_or_default().to_string_lossy(),
                                    out.display()
                                ));
                            }
                            Err(e) => {
                                failed += 1;
                                self.log(format!("[!] Unpack {} failed: {e}", path.display()));
                            }
                        }
                    }
                }
                self.log(format!("[+] Mass unpack done: {total} chunks, {failed} failed"));
                if let Some(first) = std::fs::read_dir(&dst)
                    .ok()
                    .and_then(|mut it| it.next())
                    .and_then(|e| e.ok())
                    .map(|e| e.path())
                {
                    self.open_project(first);
                }
            }
            GuiAction::AddLeaf { parent, id } => {
                let Some(dir) = self.project_dir.clone() else {
                    self.log("[!] No project loaded");
                    return;
                };
                let Some(src) = rfd::FileDialog::new()
                    .add_filter("Raw chunk", &["bin"])
                    .pick_file()
                else {
                    return;
                };
                match add_leaf(&dir, &src, &parent, id) {
                    Ok(node) => {
                        self.log(format!("[+] Added leaf {node} from {}", src.display()));
                        self.refresh_after_edit();
                    }
                    Err(e) => self.log(format!("[!] Add leaf failed: {e}")),
                }
            }
            GuiAction::AddContainer { parent, id } => {
                let Some(dir) = self.project_dir.clone() else {
                    self.log("[!] No project loaded");
                    return;
                };
                match add_container(&dir, &parent, id) {
                    Ok(node) => {
                        self.log(format!("[+] Added container {node}"));
                        self.refresh_after_edit();
                    }
                    Err(e) => self.log(format!("[!] Add container failed: {e}")),
                }
            }
            GuiAction::GenerateFaceFxDumps => {
                use treovl_facefx::facefx_animation::{
                    parse_facefx_animation_set, split_animation_set,
                };
                let Some(dump) = rfd::FileDialog::new()
                    .add_filter("FaceFX dump", &["json", "facefx"])
                    .pick_file()
                else {
                    return;
                };
                let Ok(bytes) = std::fs::read(&dump) else {
                    self.log("[!] Cannot read dump");
                    return;
                };
                let set = match parse_facefx_animation_set(&bytes) {
                    Ok(s) => s,
                    Err(e) => {
                        self.log(format!("[!] Bad FaceFX dump: {e}"));
                        return;
                    }
                };
                let out_dir = rfd::FileDialog::new()
                    .pick_folder()
                    .unwrap_or_else(|| dump.parent().map(Path::to_path_buf).unwrap_or_default());
                let stem = dump
                    .file_stem()
                    .map(|s| s.to_string_lossy().trim_end_matches(".facefx").to_string())
                    .unwrap_or_else(|| "facefx".into());
                match split_animation_set(&set, &out_dir, &stem) {
                    Ok(files) => self.log(format!(
                        "[+] Generated {} FaceFX dumps -> {}",
                        files.len(),
                        out_dir.display()
                    )),
                    Err(e) => self.log(format!("[!] FaceFX dump split failed: {e}")),
                }
            }
            GuiAction::CreatePatch => {
                let Some(base) = rfd::FileDialog::new().pick_folder() else {
                    return;
                };
                let Some(mod_dir) = rfd::FileDialog::new().pick_folder() else {
                    return;
                };
                let Some(out) = save_dialog("patch.json", "json") else {
                    return;
                };
                match treovl_core::utils::diff::create_diff(&base, &mod_dir, &out) {
                    Ok(n) => self.log(format!("[+] Patch with {n} changes -> {}", out.display())),
                    Err(e) => self.log(format!("[!] Create patch failed: {e}")),
                }
            }
            GuiAction::ApplyPatch => {
                let Some(dir) = self.project_dir.clone() else {
                    self.log("[!] No project loaded");
                    return;
                };
                let Some(patch) = rfd::FileDialog::new()
                    .add_filter("Patch", &["json"])
                    .pick_file()
                else {
                    return;
                };
                match treovl_core::utils::diff::apply_patch(&dir, &patch) {
                    Ok(n) => {
                        self.log(format!("[+] Applied {n} patch changes"));
                        self.refresh_after_edit();
                    }
                    Err(e) => self.log(format!("[!] Apply patch failed: {e}")),
                }
            }
            GuiAction::ApplyMod { id } => {
                let Some(dir) = self.project_dir.clone() else {
                    self.log("[!] No project loaded");
                    return;
                };
                let mods_dir = dir.join("mods");
                match ModManager::new(mods_dir).apply_mod(&dir, &id) {
                    Ok(_) => {
                        self.log(format!("[+] Applied mod '{id}'"));
                        self.refresh_after_edit();
                    }
                    Err(e) => self.log(format!("[!] Apply mod failed: {e}")),
                }
            }
            GuiAction::ApplyProfile => {
                let Some(dir) = self.project_dir.clone() else {
                    self.log("[!] No project loaded");
                    return;
                };
                let profile = ModManager::load_profile(&dir);
                let mods_dir = dir.join("mods");
                match ModManager::new(mods_dir).apply_profile(&dir, &profile) {
                    Ok(_) => {
                        self.log(format!("[+] Applied mod profile ({} mods)", profile.mods.len()));
                        self.refresh_after_edit();
                    }
                    Err(e) => self.log(format!("[!] Apply profile failed: {e}")),
                }
            }
            GuiAction::RevertMod { id } => {
                let Some(dir) = self.project_dir.clone() else {
                    self.log("[!] No project loaded");
                    return;
                };
                let mods_dir = dir.join("mods");
                match ModManager::new(mods_dir).revert_mod(&dir, &id) {
                    Ok(_) => {
                        self.log(format!("[+] Reverted mod '{id}'"));
                        self.refresh_after_edit();
                    }
                    Err(e) => self.log(format!("[!] Revert mod failed: {e}")),
                }
            }
            GuiAction::PackageMod => {
                let Some(mod_dir) = rfd::FileDialog::new().pick_folder() else {
                    return;
                };
                let Some(out) = save_dialog("mod.pmod", "pmod") else {
                    return;
                };
                let mods_dir = self.project_dir.clone().unwrap_or_default().join("mods");
                match ModManager::new(mods_dir).package_mod(&mod_dir, &out) {
                    Ok(_) => self.log(format!("[+] Packaged mod -> {}", out.display())),
                    Err(e) => self.log(format!("[!] Package mod failed: {e}")),
                }
            }
            GuiAction::InstallModPackage => {
                let Some(dir) = self.project_dir.clone() else {
                    self.log("[!] No project loaded");
                    return;
                };
                let Some(pkg) = rfd::FileDialog::new()
                    .add_filter("Mod package", &["pmod", "zip", "bin"])
                    .pick_file()
                else {
                    return;
                };
                let mods_dir = dir.join("mods");
                match ModManager::new(mods_dir).install_mod_package(&dir, &pkg) {
                    Ok(_) => {
                        self.log(format!("[+] Installed mod package {}", pkg.display()));
                        self.refresh_after_edit();
                    }
                    Err(e) => self.log(format!("[!] Install mod failed: {e}")),
                }
            }
            GuiAction::Convert { tab, idx } => self.perform_convert(tab, idx),
            GuiAction::ExportImage => self.export_texture_image(),
            GuiAction::ReplaceImage => self.replace_texture_image(),
            GuiAction::ValidateChunk => self.validate_selected_chunk(),
            GuiAction::DumpTagTree => self.dump_selected_tag_tree(),
            GuiAction::ResetVanilla => self.reset_selected_to_vanilla(),
            GuiAction::LoadFaceFx { index, name } => {
                self.viewport.facefx_anim = index;
                self.log(format!("[+] Selected FaceFX clip {index}: {name}"));
            }
            GuiAction::LoadAnim(path) => {
                let json = path.extension().and_then(|e| e.to_str()) == Some("json");
                if let Ok(bytes) = std::fs::read(&path)
                    && let Some(s) = self.scene.as_mut()
                {
                    match s.load_animation(&bytes, json) {
                        Ok(name) => self.log(format!("[+] Loaded animation: {name}")),
                        Err(e) => self.log(format!("[!] Animation load failed: {e}")),
                    }
                }
            }
        }
    }

    /// Dispatch one toolbox button to a real conversion operation.
    fn perform_convert(&mut self, tab: usize, idx: usize) {
        use treovl_core::engine::assets;
        use treovl_core::engine::container::project::pack_archive;
        use treovl_core::engine::service::compile::{compile_8ld_file, decompile_8ld_file};

        let spec = match (tab, idx) {
            (0, 0) => "l8ld_export",
            (0, 1) => "l8ld_import",
            (0, 2) => "vpk_export",
            (0, 3) => "vpk_import",
            (0, 4) => "l8ld_batch_export",
            (0, 5) => "l8ld_batch_import",
            (1, 0) => "dta_export",
            (1, 1) => "dta_import",
            (1, 2) => "env_export",
            (1, 3) => "env_import",
            (2, 0) => "unpack",
            (2, 1) => "pack",
            (2, 2) => "pack_map",
            (2, 3) => "mesh_glb",
            (2, 4) => "mesh_obj",
            (2, 5) => "mesh_import",
            (2, 6) => "terrain_glb",
            (3, 0) => "collision_export",
            (3, 1) => "collision_import",
            (3, 2) => "font_export",
            (3, 3) => "font_import",
            (4, 0) => "texture_export",
            (4, 1) => "texture_import",
            (4, 2) => "audio_export",
            (4, 3) => "audio_import",
            _ => return,
        };

        // Read the source chunk bytes for the usual export operations.
        let read_src = |app: &Self, hint: &str, exts: &[&str]| -> Option<(PathBuf, Vec<u8>)> {
            let p = pick_source(app, hint, exts)?;
            std::fs::read(&p).ok().map(|b| (p, b))
        };
        let save_json = |name: &str, text: &str| {
            if let Some(out) = save_dialog(name, "json") {
                match std::fs::write(&out, text.as_bytes()) {
                    Ok(_) => format!("[+] Exported -> {}", out.display()),
                    Err(e) => format!("[!] Export failed: {e}"),
                }
            } else {
                "[*] Export cancelled".to_string()
            }
        };
        let save_bytes = |name: &str, ext: &str, data: &[u8]| {
            if let Some(out) = save_dialog(name, ext) {
                match std::fs::write(&out, data) {
                    Ok(_) => format!("[+] Exported -> {}", out.display()),
                    Err(e) => format!("[!] Export failed: {e}"),
                }
            } else {
                "[*] Export cancelled".to_string()
            }
        };

        match spec {
            "unpack" => {
                self.pending_unpack = Some(true);
                self.log("[*] Choose an archive and destination folder");
            }
            "pack" | "pack_map" => {
                let Some(dir) = self.project_dir.clone() else {
                    self.log("[!] No project loaded");
                    return;
                };
                let ext = if spec == "pack_map" { "omp" } else { "prp" };
                let name = format!("packed.{ext}");
                if let Some(out) = save_dialog(&name, ext) {
                    match pack_archive(&dir, &out, 0) {
                        Ok(n) => self.log(format!("[+] Packed {n} bytes -> {}", out.display())),
                        Err(e) => self.log(format!("[!] Pack failed: {e}")),
                    }
                }
            }
            "l8ld_export" => {
                let Some(src) = pick_source(self, "8ld", &["8ld", "bin"]) else {
                    return;
                };
                let stem = src
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "script".into());
                if let Some(out) = save_dialog(&format!("{stem}.xml"), "xml") {
                    match decompile_8ld_file(&src, &out) {
                        Ok(p) => self.log(format!("[+] Decompiled 8LD -> {}", p.display())),
                        Err(e) => self.log(format!("[!] 8LD export failed: {e}")),
                    }
                }
            }
            "l8ld_import" => {
                let Some(xml) = rfd::FileDialog::new()
                    .add_filter("XML", &["xml"])
                    .pick_file()
                else {
                    return;
                };
                let Some(target) = pick_target(self, "8ld", &["bin"]) else {
                    return;
                };
                match compile_8ld_file(&xml, &target) {
                    Ok(p) => self.log(format!("[+] Compiled 8LD -> {}", p.display())),
                    Err(e) => self.log(format!("[!] 8LD import failed: {e}")),
                }
            }
            "l8ld_batch_export" | "l8ld_batch_import" => {
                let Some(src) = rfd::FileDialog::new().pick_folder() else {
                    return;
                };
                let Some(dst) = rfd::FileDialog::new().pick_folder() else {
                    return;
                };
                let export = spec.ends_with("export");
                let mut count = 0usize;
                let mut errors = 0usize;
                if let Ok(entries) = std::fs::read_dir(&src) {
                    for entry in entries.flatten() {
                        let p = entry.path();
                        let ext = p
                            .extension()
                            .and_then(|e| e.to_str())
                            .unwrap_or("")
                            .to_lowercase();
                        let stem = p
                            .file_stem()
                            .map(|s| s.to_string_lossy().into_owned())
                            .unwrap_or_default();
                        let result = if export && ext == "8ld" {
                            decompile_8ld_file(&p, &dst.join(format!("{stem}.xml")))
                                .map(|_| ())
                        } else if !export && ext == "xml" {
                            compile_8ld_file(&p, &dst.join(format!("{stem}.8ld")))
                                .map(|_| ())
                        } else {
                            continue;
                        };
                        match result {
                            Ok(_) => count += 1,
                            Err(_) => errors += 1,
                        }
                    }
                }
                self.log(format!("[+] 8LD batch: {count} files, {errors} errors"));
            }
            "vpk_export" => {
                if let Some((p, bytes)) = read_src(self, "vpk", &["bin"]) {
                    let name = format!(
                        "{}.json",
                        p.file_stem().map(|s| s.to_string_lossy()).unwrap_or("vpk".into())
                    );
                    match assets::media::vpk::export_vpk_to_json(&bytes) {
                        Ok(j) => self.log(save_json(&name, &j)),
                        Err(e) => self.log(format!("[!] VPK export failed: {e}")),
                    }
                }
            }
            "vpk_import" => {
                let Some(json) = rfd::FileDialog::new()
                    .add_filter("JSON", &["json"])
                    .pick_file()
                else {
                    return;
                };
                let Some(target) = pick_target(self, "vpk", &["bin"]) else {
                    return;
                };
                let Ok(text) = std::fs::read_to_string(&json) else {
                    return;
                };
                let Ok(baseline) = std::fs::read(&target) else {
                    return;
                };
                match assets::media::vpk::import_vpk_from_json(&text, &baseline) {
                    Ok(b) => match self.write_chunk(&target, &b) {
                        Ok(_) => self.log(format!("[+] Imported VPK -> {}", target.display())),
                        Err(e) => self.log(format!("[!] Write failed: {e}")),
                    },
                    Err(e) => self.log(format!("[!] VPK import failed: {e}")),
                }
            }
            "dta_export" | "env_export" => {
                let hint = if spec == "dta_export" { "dta" } else { "environment" };
                if let Some((p, bytes)) = read_src(self, hint, &["bin"]) {
                    let stem = p
                        .file_stem()
                        .map(|s| s.to_string_lossy().into_owned())
                        .unwrap_or_else(|| "asset".into());
                    let name = format!("{stem}.json");
                    let result = if spec == "dta_export" {
                        assets::world::dta::export_dta_to_json(&bytes, &stem)
                    } else {
                        assets::world::environment::export_environment_to_json(&bytes)
                    };
                    match result {
                        Ok(j) => self.log(save_json(&name, &j)),
                        Err(e) => self.log(format!("[!] Export failed: {e}")),
                    }
                }
            }
            "dta_import" | "env_import" => {
                let Some(json) = rfd::FileDialog::new()
                    .add_filter("JSON", &["json"])
                    .pick_file()
                else {
                    return;
                };
                let hint = if spec == "dta_import" { "dta" } else { "environment" };
                let Some(target) = pick_target(self, hint, &["bin"]) else {
                    return;
                };
                let (Ok(text), Ok(baseline)) =
                    (std::fs::read_to_string(&json), std::fs::read(&target))
                else {
                    return;
                };
                let result = if spec == "dta_import" {
                    assets::world::dta::import_dta_from_json(&text, &baseline)
                } else {
                    assets::world::environment::import_environment_from_json(&text, &baseline)
                };
                match result {
                    Ok(b) => match self.write_chunk(&target, &b) {
                        Ok(_) => self.log(format!("[+] Imported -> {}", target.display())),
                        Err(e) => self.log(format!("[!] Write failed: {e}")),
                    },
                    Err(e) => self.log(format!("[!] Import failed: {e}")),
                }
            }
            "mesh_glb" | "mesh_obj" => {
                if let Some((p, bytes)) = read_src(self, "mesh", &["bin"]) {
                    let stem = p
                        .file_stem()
                        .map(|s| s.to_string_lossy().into_owned())
                        .unwrap_or_else(|| "mesh".into());
                    if spec == "mesh_glb" {
                        match assets::mesh::io_gltf::export_mesh_to_glb(&bytes) {
                            Ok((glb, stats)) => {
                                self.log(save_bytes(&format!("{stem}.glb"), "glb", &glb));
                                self.log(format!(
                                    "[+] Mesh stats: {} vertices, {} triangles",
                                    stats.vertex_count, stats.triangle_count
                                ));
                            }
                            Err(e) => self.log(format!("[!] GLB export failed: {e}")),
                        }
                    } else {
                        match assets::mesh::io_obj::export_mesh_to_obj(&bytes) {
                            Ok((obj, stats)) => {
                                self.log(save_bytes(&format!("{stem}.obj"), "obj", obj.as_bytes()));
                                self.log(format!(
                                    "[+] Mesh stats: {} vertices, {} triangles",
                                    stats.vertex_count, stats.triangle_count
                                ));
                            }
                            Err(e) => self.log(format!("[!] OBJ export failed: {e}")),
                        }
                    }
                }
            }
            "mesh_import" | "terrain_glb" => {
                if spec == "terrain_glb" {
                    if let Some((p, bytes)) = read_src(self, "terrain", &["bin"]) {
                        match assets::world::terrain::export_terrain_to_glb(&bytes) {
                            Ok((glb, v, t)) => {
                                let stem = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "terrain".into());
                                self.log(save_bytes(&format!("{stem}.glb"), "glb", &glb));
                                self.log(format!("[+] Terrain: {v} vertices, {t} triangles"));
                            }
                            Err(e) => self.log(format!("[!] Terrain export failed: {e}")),
                        }
                    }
                    return;
                }
                let Some(src) = rfd::FileDialog::new()
                    .add_filter("3D model", &["glb", "obj"])
                    .pick_file()
                else {
                    return;
                };
                let Some(target) = pick_target(self, "mesh", &["bin"]) else {
                    return;
                };
                let Ok(baseline) = std::fs::read(&target) else {
                    return;
                };
                let is_glb = src.extension().and_then(|e| e.to_str()) == Some("glb");
                let result = if is_glb {
                    std::fs::read(&src)
                        .ok()
                        .and_then(|g| assets::mesh::io_gltf::import_glb_to_mesh(&baseline, &g).ok())
                } else {
                    std::fs::read_to_string(&src)
                        .ok()
                        .and_then(|o| assets::mesh::io_obj::import_obj_to_mesh(&baseline, &o).ok())
                };
                match result {
                    Some(b) => match self.write_chunk(&target, &b) {
                        Ok(_) => self.log(format!("[+] Injected 3D -> {}", target.display())),
                        Err(e) => self.log(format!("[!] Write failed: {e}")),
                    },
                    None => self.log("[!] 3D injection failed"),
                }
            }
            "collision_export" => {
                if let Some((p, bytes)) = read_src(self, "collision", &["bin"]) {
                    match assets::collision::export_collision_to_glb(&bytes) {
                        Ok(glb) => {
                            let stem = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "collision".into());
                            self.log(save_bytes(&format!("{stem}.glb"), "glb", &glb));
                        }
                        Err(e) => self.log(format!("[!] Collision export failed: {e}")),
                    }
                }
            }
            "collision_import" => {
                let Some(glb) = rfd::FileDialog::new()
                    .add_filter("GLB", &["glb"])
                    .pick_file()
                else {
                    return;
                };
                let Some(target) = pick_target(self, "collision", &["bin"]) else {
                    return;
                };
                if let Ok(g) = std::fs::read(&glb) {
                    match assets::collision::import_collision_from_glb(&g) {
                        Ok(b2) => match self.write_chunk(&target, &b2) {
                            Ok(_) => self.log(format!("[+] Injected collision -> {}", target.display())),
                            Err(e) => self.log(format!("[!] Write failed: {e}")),
                        },
                        Err(e) => self.log(format!("[!] Collision import failed: {e}")),
                    }
                }
            }
            "font_export" => {
                if let Some((p, bytes)) = read_src(self, "font", &["bin"]) {
                    match assets::ui::font::export_font_to_json(&bytes) {
                        Ok(j) => {
                            let stem = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "font".into());
                            self.log(save_json(&format!("{stem}.json"), &j));
                        }
                        Err(e) => self.log(format!("[!] Font export failed: {e}")),
                    }
                }
            }
            "font_import" => {
                let Some(json) = rfd::FileDialog::new()
                    .add_filter("JSON", &["json"])
                    .pick_file()
                else {
                    return;
                };
                let Some(target) = pick_target(self, "font", &["bin"]) else {
                    return;
                };
                if let (Ok(text), Ok(baseline)) =
                    (std::fs::read_to_string(&json), std::fs::read(&target))
                {
                    match assets::ui::font::import_font_from_json(&text, &baseline) {
                        Ok(b) => match self.write_chunk(&target, &b) {
                            Ok(_) => self.log(format!("[+] Imported font -> {}", target.display())),
                            Err(e) => self.log(format!("[!] Write failed: {e}")),
                        },
                        Err(e) => self.log(format!("[!] Font import failed: {e}")),
                    }
                }
            }
            "texture_export" => self.export_texture_dds(),
            "texture_import" => self.replace_texture_image(),
            "audio_export" => {
                if let Some((p, bytes)) = read_src(self, "sound", &["bin"]) {
                    match assets::media::audio::export_wav(&bytes) {
                        Ok(wav) => {
                            let stem = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "audio".into());
                            self.log(save_bytes(&format!("{stem}.wav"), "wav", &wav));
                        }
                        Err(e) => self.log(format!("[!] WAV export failed: {e}")),
                    }
                }
            }
            "audio_import" => {
                let Some(wav) = rfd::FileDialog::new()
                    .add_filter("WAV", &["wav"])
                    .pick_file()
                else {
                    return;
                };
                let Some(target) = pick_target(self, "sound", &["bin"]) else {
                    return;
                };
                if let (Ok(w), Ok(b)) = (std::fs::read(&wav), std::fs::read(&target)) {
                    match assets::media::audio::replace_wav(&b, &w) {
                        Ok(b2) => match self.write_chunk(&target, &b2) {
                            Ok(_) => self.log(format!("[+] Injected WAV -> {}", target.display())),
                            Err(e) => self.log(format!("[!] Write failed: {e}")),
                        },
                        Err(e) => self.log(format!("[!] WAV import failed: {e}")),
                    }
                }
            }
            _ => {}
        }
    }

    // ---- Texture inspector actions ---------------------------------------

    fn texture_chunk_path(&self) -> Option<PathBuf> {
        if let Some(p) = self.selected_chunk() {
            let kind = self
                .selected
                .and_then(|i| self.resources.get(i))
                .map(|r| r.kind_name.to_lowercase())
                .unwrap_or_default();
            if kind.contains("texture") || p.extension().and_then(|e| e.to_str()) == Some("bin") {
                return Some(p);
            }
        }
        rfd::FileDialog::new()
            .add_filter("Texture chunk", &["bin", "dds", "tga"])
            .pick_file()
    }

    fn export_texture_dds(&mut self) {
        let Some(path) = self.texture_chunk_path() else {
            return;
        };
        let Ok(bytes) = std::fs::read(&path) else {
            return;
        };
        match treovl_core::engine::assets::texture::export_to_dds(&bytes) {
            Ok(data) => {
                let is_tga = bytes.len() >= 4 && &bytes[..4] == b"\x98\x00\x41\x00";
                let ext = if is_tga { "tga" } else { "dds" };
                let stem = path
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "texture".into());
                if let Some(out) = save_dialog(&format!("{stem}.{ext}"), ext) {
                    match std::fs::write(&out, &data) {
                        Ok(_) => self.log(format!("[+] Exported texture -> {}", out.display())),
                        Err(e) => self.log(format!("[!] Export failed: {e}")),
                    }
                }
            }
            Err(e) => self.log(format!("[!] Texture export failed: {e}")),
        }
    }

    fn export_texture_image(&mut self) {
        let Some(path) = self.texture_chunk_path() else {
            return;
        };
        let Ok(bytes) = std::fs::read(&path) else {
            return;
        };
        use treovl_core::utils::dds_decoder::decode_to_rgba;
        use treovl_core::engine::assets::texture::parse_texture_chunk;
        let tex = match parse_texture_chunk(&bytes) {
            Ok(t) => t,
            Err(e) => {
                self.log(format!("[!] Texture parse failed: {e}"));
                return;
            }
        };
        let rgba = decode_to_rgba(tex.width, tex.height, tex.format, &tex.pixel_data);
        let png = treovl_core::utils::png::encode_rgba_to_png(tex.width, tex.height, &rgba);
        match png {
            Ok(data) => {
                let stem = path
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "texture".into());
                if let Some(out) = save_dialog(&format!("{stem}.png"), "png") {
                    match std::fs::write(&out, &data) {
                        Ok(_) => self.log(format!("[+] Exported image -> {}", out.display())),
                        Err(e) => self.log(format!("[!] Export failed: {e}")),
                    }
                }
            }
            Err(e) => self.log(format!("[!] PNG encode failed: {e}")),
        }
    }

    fn replace_texture_image(&mut self) {
        let Some(target) = self.texture_chunk_path() else {
            return;
        };
        let Some(image) = rfd::FileDialog::new()
            .add_filter("DDS / TGA", &["dds", "tga"])
            .pick_file()
        else {
            return;
        };
        let (Ok(chunk), Ok(img)) = (std::fs::read(&target), std::fs::read(&image)) else {
            return;
        };
        match treovl_core::engine::assets::texture::replace_texture_in_chunk(&chunk, &img) {
            Ok(new_chunk) => match self.write_chunk(&target, &new_chunk) {
                Ok(_) => {
                    self.log(format!("[+] Replaced texture -> {}", target.display()));
                    self.tex_preview.pending = None;
                    self.refresh_after_edit();
                }
                Err(e) => self.log(format!("[!] Write failed: {e}")),
            },
            Err(e) => self.log(format!("[!] Texture replace failed: {e}")),
        }
    }

    fn validate_selected_chunk(&mut self) {
        let Some(path) = self.selected_chunk() else {
            self.log("[!] Select a resource first");
            return;
        };
        let Ok(bytes) = std::fs::read(&path) else {
            return;
        };
        match treovl_core::engine::container::validator::validate_container(&bytes) {
            Some(r) => self.log(format!(
                "[?] {} | {} bytes | {} elements | roundtrip={} | issues={} | unknown tags={}",
                r.type_id_hex,
                r.file_len,
                r.element_count,
                r.roundtrip_ok,
                r.issues.len(),
                r.unknown_tags.len()
            )),
            None => self.log("[!] Not a typed container chunk"),
        }
    }

    fn dump_selected_tag_tree(&mut self) {
        let Some(path) = self.selected_chunk() else {
            self.log("[!] Select a resource first");
            return;
        };
        let Ok(bytes) = std::fs::read(&path) else {
            return;
        };
        use treovl_core::engine::container::validator::{build_tag_tree, tag_tree_dump};
        match build_tag_tree(&bytes).map(|t| tag_tree_dump(&t, Some(200))) {
            Some(dump) => {
                for line in dump.lines().take(200) {
                    self.log(line.to_string());
                }
            }
            None => self.log("[!] Cannot build tag tree for this chunk"),
        }
    }

    fn reset_selected_to_vanilla(&mut self) {
        let (Some(dir), Some(path)) = (self.project_dir.clone(), self.selected_chunk()) else {
            self.log("[!] No project or selection");
            return;
        };
        let Some(name) = path.file_name().map(|s| s.to_string_lossy().into_owned()) else {
            return;
        };
        let Some(rel) = chunk_rel_path(&path, &dir) else {
            self.log("[!] Chunk is outside project data/");
            return;
        };
        match treovl_core::engine::container::baseline::restore_chunk_at(&dir, &rel, &name) {
            Ok(_) => {
                self.log(format!("[+] Restored vanilla chunk: {name}"));
                self.tex_preview.pending = None;
                self.refresh_after_edit();
            }
            Err(e) => self.log(format!("[!] Reset failed: {e}")),
        }
    }

    fn open_project(&mut self, dir: PathBuf) {
        // Map chunk file name -> editable asset path from state.json.
        let mut edit_by_chunk: std::collections::HashMap<String, String> =
            std::collections::HashMap::new();
        if let Ok(text) = std::fs::read_to_string(dir.join("state.json"))
            && let Ok(state) = serde_json::from_str::<serde_json::Value>(&text)
            && let Some(entries) = state["entries"].as_object()
        {
            for (asset, entry) in entries {
                let chunk = entry["chunk_rel_path"].as_str().unwrap_or_default();
                let file = chunk.rsplit('/').next().unwrap_or(chunk).to_string();
                edit_by_chunk.insert(file, asset.clone());
            }
        }
        let items = treovl_core::engine::project::scan::scan_project_assets(&dir);
        self.resources = items
            .iter()
            .map(|i| {
                let chunk = i
                    .path
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string();
                let edit_path = edit_by_chunk.get(&chunk).cloned().unwrap_or_default();
                ResourceEntry {
                    display_name: fix_mojibake(&i.display_name),
                    kind_name: i.kind_name.to_string(),
                    path: i.path.to_string_lossy().to_string(),
                    size: format!("{}B", i.size_bytes),
                    is_modified: i.is_modified,
                    edit_path,
                }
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
                        name: format!(
                            "container ({} children)",
                            node["children"].as_array().map(|a| a.len()).unwrap_or(0)
                        ),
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
        self.log(format!(
            "[+] Opened project {} ({} items, {} native leaves)",
            dir.display(),
            self.resources.len(),
            self.native_leaves.len()
        ));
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
    show_authoring: &mut bool,
    author_parent: &mut String,
    author_id: &mut i32,
    show_mods: &mut bool,
    mod_id: &mut String,
    new_project_dir: &mut String,
    new_project_name: &mut String,
    left_panel_visible: &mut bool,
    right_panel_visible: &mut bool,
    active_toolbox_tab: &mut usize,
    sidebar_width: &mut f32,
    inspector_width: &mut f32,
    log_height: &mut f32,
    is_busy: bool,
    progress_value: f32,
    progress_label: &str,
    catalog: &i18n::Catalog,
    actions: &Rc<RefCell<Vec<GuiAction>>>,
    mono_font: Option<dear_imgui_rs::FontId>,
    bold_font: Option<dear_imgui_rs::FontId>,
    project: Option<&PathBuf>,
    scene_tex: Option<dear_imgui_wgpu::ExternalTextureId>,
    scene_info: Option<(bool, f32, f32, f32)>, // playing, time, duration, frame_rate
    tex_preview: &mut TexturePreview,
    viewport_settings: &mut ViewportSettings,
    on_view: &dyn Fn(u8),
    on_frame: &dyn Fn(),
    on_add: &dyn Fn(u8),
    on_reset_transform: &dyn Fn(),
    on_dup: &dyn Fn(),
    on_del: &dyn Fn(),
    on_select_object: &dyn Fn(),
    scene: Option<&scene::SceneRenderer>,

    on_orbit: &dyn Fn(f32, f32),
    on_zoom: &dyn Fn(f32),
    on_load_mesh: &dyn Fn(),
    on_load_anim: &dyn Fn(),
    on_load_texture: &dyn Fn(),
    on_toggle_play: &dyn Fn(),
    on_set_time: &dyn Fn(f32),
    on_pack: &dyn Fn(),
    on_new_project: &dyn Fn(),
    on_open: &dyn Fn(),
    on_unpack: &dyn Fn(),
    native_leaf: Option<&treovl_core::engine::container::native_edit::NativeLeaf>,
    selected_native: &mut Option<usize>,
    element_hex: &mut String,
    element_msg: &mut String,
    on_open_leaf: &dyn Fn(usize),
    on_apply_element: &dyn Fn(usize, String),
    on_restore_element: &dyn Fn(usize),
) {
    // Slint-style workspace: one full-window surface with a top menu bar,
    // three workspace tabs, a colored Toolbox and a three-column editor area.
    draw_menu_bar(
        ui,
        status,
        on_pack,
        on_open,
        &on_unpack,
        show_new_project,
        show_authoring,
        show_mods,
        actions,
        catalog,
        project,
        resources.len(),
    );

    let avail = ui.io().display_size();
    // Leave room for the main menu bar drawn before this window.
    let menu_h = 20.0;
    let root_flags = dear_imgui_rs::WindowFlags::NO_TITLE_BAR
        | dear_imgui_rs::WindowFlags::NO_RESIZE
        | dear_imgui_rs::WindowFlags::NO_MOVE
        | dear_imgui_rs::WindowFlags::NO_COLLAPSE
        | dear_imgui_rs::WindowFlags::NO_SCROLLBAR
        | dear_imgui_rs::WindowFlags::NO_SCROLL_WITH_MOUSE;
    ui.window("##workspace_root")
        .position([0.0, menu_h], Condition::Always)
        .size([avail[0], avail[1] - menu_h], Condition::Always)
        .flags(root_flags)
        .build(|| {
            if let Some(_bar) = ui.tab_bar("##workspace_tabs") {
                if let Some(_tab) = ui.tab_item("Studio Workspace") {
                    draw_studio_workspace(
                        ui,
                        resources,
                        selected,
                        filter,
                        scene_tex,
                        scene_info,
                        on_orbit,
                        on_zoom,
                        on_load_anim,
                        on_load_texture,
                        on_toggle_play,
                        on_set_time,
                        project,
                        on_load_mesh,
                        on_pack,
                        status,
                        bold_font,
                        left_panel_visible,
                        right_panel_visible,
                        active_toolbox_tab,
                        sidebar_width,
                        inspector_width,
                        log_height,
                        is_busy,
                        progress_value,
                        progress_label,
                        log,
                        mono_font,
                        viewport_settings,
                        on_view,
                        on_frame,
                        on_add,
                        on_reset_transform,
                        on_dup,
                        on_del,
                        on_select_object,
                        scene,
                        actions,
                        tex_preview,
                    );
                }
                if let Some(_tab) = ui.tab_item("Native Editor") {
                    draw_native_editor(
                        ui,
                        native_leaves,
                        native_filter,
                        native_leaf,
                        selected_native,
                        element_hex,
                        element_msg,
                        mono_font,
                        on_open_leaf,
                        on_apply_element,
                        on_restore_element,
                    );
                }
            }
        });

    // Authoring popup: real Add Leaf / Add Container operations.
    if *show_authoring {
        ui.open_popup("Add Leaf / Container");
    }
    if let Some(_popup) = ui.begin_popup("Add Leaf / Container") {
        ui.text("Parent path (e.g. 0/23):");
        ui.input_text("##author_parent", author_parent).build();
        ui.text("Type ID (-1 = auto):");
        ui.input_int("##author_id", author_id);
        let id = if *author_id < 0 {
            None
        } else {
            Some(*author_id as u32)
        };
        if ui.button("Add Leaf... (raw .bin)") {
            actions.borrow_mut().push(GuiAction::AddLeaf {
                parent: author_parent.clone(),
                id,
            });
            *show_authoring = false;
            ui.close_current_popup();
        }
        ui.same_line();
        if ui.button("Add Container") {
            actions.borrow_mut().push(GuiAction::AddContainer {
                parent: author_parent.clone(),
                id,
            });
            *show_authoring = false;
            ui.close_current_popup();
        }
        ui.same_line();
        if ui.button("Cancel") {
            *show_authoring = false;
            ui.close_current_popup();
        }
    }

    // Mods popup: pick a mod id and apply/revert it for real.
    if *show_mods {
        ui.open_popup("Mods");
    }
    if let Some(_popup) = ui.begin_popup("Mods") {
        ui.text("Mod ID:");
        ui.input_text("##mod_id", mod_id).build();
        let mods_dir = project
            .map(|p| p.join("mods"))
            .unwrap_or_else(|| PathBuf::from("mods"));
        let available: Vec<String> = std::fs::read_dir(&mods_dir)
            .ok()
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| {
                let p = e.path();
                if p.join("manifest.json").exists() {
                    p.file_name().map(|n| n.to_string_lossy().into_owned())
                } else {
                    None
                }
            })
            .collect();
        if !available.is_empty() {
            ui.text(format!("Installed: {}", available.join(", ")));
        }
        if ui.button("Apply Mod") && !mod_id.is_empty() {
            actions.borrow_mut().push(GuiAction::ApplyMod { id: mod_id.clone() });
        }
        ui.same_line();
        if ui.button("Revert Mod") && !mod_id.is_empty() {
            actions.borrow_mut().push(GuiAction::RevertMod { id: mod_id.clone() });
        }
        ui.separator();
        if ui.button("Close") {
            *show_mods = false;
            ui.close_current_popup();
        }
    }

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

/// Repair UTF-8 bytes that were decoded as Latin-1 (mojibake like `ÃÂ¢`).
fn fix_mojibake(s: &str) -> String {
    if !s.chars().any(|c| ('\u{00C0}'..='\u{00FF}').contains(&c)) {
        return s.to_string();
    }
    let raw: Vec<u8> = s
        .chars()
        .take_while(|&c| (c as u32) <= 0xFF)
        .map(|c| c as u8)
        .collect();
    if raw.is_empty() {
        return s.to_string();
    }
    match String::from_utf8(raw) {
        Ok(ok) if !ok.contains('\u{FFFD}') => ok,
        _ => s.to_string(),
    }
}

/// Bold text helper using the Consolas Bold font from the Slint theme.
fn bold_text(ui: &Ui, font: Option<dear_imgui_rs::FontId>, color: [f32; 4], text: &str) {
    let _f = font.map(|f| ui.push_font(f));
    ui.text_colored(color, text);
}

/// Vertical tool shelf pinned to the TOP-LEFT of the viewport (Blender-style).
/// `local_top` is the local cursor position where the 3D image starts.
fn viewport_tool_shelf(ui: &Ui, local_top: [f32; 2], active_tool: &mut u8) -> f32 {
    // Blender-like tool icons rendered with vector-ish ASCII glyphs.
    // Index: 0 select-box, 1 cursor, 2 move, 3 rotate, 4 scale, 5 transform,
    //        6 annotate, 7 measure, 8 add-cube, 9 light.
    let glyphs = icons::TOOL_GLYPHS;
    const TIPS: [&str; 10] = [
        "Select Box",
        "3D Cursor",
        "Move",
        "Rotate",
        "Scale",
        "Transform",
        "Annotate",
        "Measure",
        "Add Cube",
        "Add Light",
    ];
    let saved = ui.cursor_pos();
    let _c = ui.push_style_color(
        dear_imgui_rs::StyleColor::Button,
        [
            0x2b as f32 / 255.0,
            0x2d as f32 / 255.0,
            0x31 as f32 / 255.0,
            0.92,
        ],
    );
    let _h = ui.push_style_color(
        dear_imgui_rs::StyleColor::ButtonHovered,
        [
            0x3e as f32 / 255.0,
            0x6a as f32 / 255.0,
            0x90 as f32 / 255.0,
            1.0,
        ],
    );
    for (i, glyph) in glyphs.iter().enumerate() {
        ui.set_cursor_pos([local_top[0] + 6.0, local_top[1] + 36.0 + i as f32 * 34.0]);
        // Highlight the active tool (Blender blue).
        let _sel = ui.push_style_color(
            dear_imgui_rs::StyleColor::Button,
            if *active_tool == i as u8 {
                [
                    0x25 as f32 / 255.0,
                    0x4c as f32 / 255.0,
                    0x7a as f32 / 255.0,
                    1.0,
                ]
            } else {
                [
                    0x2b as f32 / 255.0,
                    0x2d as f32 / 255.0,
                    0x31 as f32 / 255.0,
                    0.92,
                ]
            },
        );
        if ui.button_with_size(*glyph, [38.0, 30.0]) {
            *active_tool = i as u8;
        }
        drop(_sel);
        if ui.is_item_hovered() {
            // Tooltip via simple text next to the shelf (avoids nested popup).
            ui.set_cursor_pos([local_top[0] + 46.0, local_top[1] + 40.0 + i as f32 * 34.0]);
            ui.text_colored(theme::accent::GOLD, TIPS[i]);
            ui.set_cursor_pos([
                local_top[0] + 6.0,
                local_top[1] + 36.0 + (i + 1) as f32 * 34.0,
            ]);
        }
    }
    ui.set_cursor_pos(saved);
    36.0
}

/// Draw viewport overlay hints on top of the 3D image (CE5/Blender style).
fn dl_overlay(
    ui: &Ui,
    view_pos: [f32; 2],
    view_size: [f32; 2],
    selected: &Option<usize>,
    resources: &[ResourceEntry],
    has_texture: bool,
) {
    let dl = ui.get_foreground_draw_list();
    let _clip = dl.push_clip_rect(
        [view_pos[0], view_pos[1]],
        [view_pos[0] + view_size[0], view_pos[1] + view_size[1]],
        true,
    );
    // Top-left: title / object name.
    let title = if let Some(idx) = selected {
        resources
            .get(*idx)
            .map(|r| r.display_name.as_str())
            .unwrap_or("No Resource Selected")
    } else {
        "No Resource Selected"
    };
    dl.add_text(
        [view_pos[0] + 10.0, view_pos[1] + 8.0],
        theme::accent::GOLD,
        title,
    );
    // Bottom-left: axis/zoom hint.
    dl.add_text(
        [view_pos[0] + 10.0, view_pos[1] + view_size[1] - 20.0],
        [0.55, 0.55, 0.55, 1.0],
        "LMB orbit  |  Wheel zoom",
    );
    if !has_texture {
        // Centered hint when no mesh is loaded.
        let msg = "Select a Mesh resource, then click 'Load Mesh' to view it here.";
        let w = ui.calc_text_size(msg)[0];
        dl.add_text(
            [
                view_pos[0] + (view_size[0] - w) * 0.5,
                view_pos[1] + view_size[1] * 0.5,
            ],
            [0.75, 0.75, 0.75, 1.0],
            msg,
        );
    }
}

/// Colored button helper matching the Slint toolbox/action rows.
fn accent_button(ui: &Ui, label: &str, color: [f32; 4]) -> bool {
    let _c = ui.push_style_color(dear_imgui_rs::StyleColor::Button, color);
    let _h = ui.push_style_color(
        dear_imgui_rs::StyleColor::ButtonHovered,
        [
            (color[0] + 0.15).min(1.0),
            (color[1] + 0.15).min(1.0),
            (color[2] + 0.15).min(1.0),
            1.0,
        ],
    );
    let w = (ui.calc_text_size(label)[0] + 12.0).max(72.0);
    ui.button_with_size(label, [w, 24.0])
}

/// Draggable splitter matching Slint's `SplitterBar` component:
/// 8px wide strip with a 2x24px grip (#808080), hover #3e3e42.
/// Uses an invisible button only for hit-testing; the visuals are drawn
/// directly with the window draw list so it looks like a real divider.
fn splitter_bar(
    ui: &Ui,
    id: &str,
    width: &mut f32,
    min: f32,
    max: f32,
    invert: bool,
    visible: &mut bool,
) {
    let h = ui.content_region_avail()[1].max(24.0);
    let p = ui.cursor_screen_pos();

    // Hit area first (so `is_item_hovered` refers to the splitter).
    ui.invisible_button(id, [8.0, h]);
    let hovered = ui.is_item_hovered();
    let active = ui.is_item_active();

    // Draw the divider visuals on the foreground draw list.
    let dl = ui.get_foreground_draw_list();
    let bg = if hovered || active {
        [
            0x3e as f32 / 255.0,
            0x3e as f32 / 255.0,
            0x42 as f32 / 255.0,
            1.0,
        ]
    } else {
        [
            0x14 as f32 / 255.0,
            0x14 as f32 / 255.0,
            0x14 as f32 / 255.0,
            1.0,
        ]
    };
    dl.add_rect([p[0], p[1]], [p[0] + 8.0, p[1] + h], bg)
        .filled(true)
        .build();
    let gx = p[0] + 3.0;
    let gy = p[1] + (h - 24.0) * 0.5;
    let grip = [
        0x80 as f32 / 255.0,
        0x80 as f32 / 255.0,
        0x80 as f32 / 255.0,
        1.0,
    ];
    dl.add_rect([gx, gy], [gx + 2.0, gy + 24.0], grip)
        .filled(true)
        .build();

    if active && ui.is_mouse_dragging(dear_imgui_rs::MouseButton::Left) {
        let d = ui.mouse_drag_delta(dear_imgui_rs::MouseButton::Left);
        let delta = if invert { -d[0] } else { d[0] };
        let next = *width + delta;
        // Dragging past the minimum collapses the panel (Blender-style),
        // matching how the toggle buttons hide/show panels in Slint.
        if next < min * 0.6 {
            *visible = false;
        } else {
            *width = next.clamp(min, max);
        }
        ui.reset_mouse_drag_delta(dear_imgui_rs::MouseButton::Left);
    }
}

/// Horizontal splitter for stacking the terminal log under the viewport.
fn hsplitter_bar(ui: &Ui, id: &str, height: &mut f32, min: f32, max: f32) {
    let w = ui.content_region_avail()[0].max(24.0);
    let p = ui.cursor_screen_pos();
    ui.invisible_button(id, [w, 6.0]);
    let hovered = ui.is_item_hovered();
    let active = ui.is_item_active();
    let dl = ui.get_foreground_draw_list();
    let col = if hovered || active {
        [
            0x3e as f32 / 255.0,
            0x3e as f32 / 255.0,
            0x42 as f32 / 255.0,
            1.0,
        ]
    } else {
        [
            0x14 as f32 / 255.0,
            0x14 as f32 / 255.0,
            0x14 as f32 / 255.0,
            1.0,
        ]
    };
    dl.add_rect([p[0], p[1]], [p[0] + w, p[1] + 6.0], col)
        .filled(true)
        .build();
    if active && ui.is_mouse_dragging(dear_imgui_rs::MouseButton::Left) {
        let d = ui.mouse_drag_delta(dear_imgui_rs::MouseButton::Left);
        *height = (*height - d[1]).clamp(min, max);
        ui.reset_mouse_drag_delta(dear_imgui_rs::MouseButton::Left);
    }
}

/// Thin edge handle shown when a panel is collapsed; dragging it inward
/// restores the panel (Blender-style). `from_left` = handle on the left edge.
fn restore_splitter(
    ui: &Ui,
    id: &str,
    width: &mut f32,
    default: f32,
    from_left: bool,
    visible: &mut bool,
) {
    let h = ui.content_region_avail()[1].max(24.0);
    let p = ui.cursor_screen_pos();
    ui.invisible_button(id, [8.0, h]);
    let hovered = ui.is_item_hovered();
    let active = ui.is_item_active();
    let dl = ui.get_foreground_draw_list();
    let col = if hovered || active {
        [
            0x3e as f32 / 255.0,
            0x3e as f32 / 255.0,
            0x42 as f32 / 255.0,
            1.0,
        ]
    } else {
        [
            0x2b as f32 / 255.0,
            0x2d as f32 / 255.0,
            0x31 as f32 / 255.0,
            1.0,
        ]
    };
    dl.add_rect([p[0], p[1]], [p[0] + 8.0, p[1] + h], col)
        .filled(true)
        .build();
    let gy = p[1] + (h - 24.0) * 0.5;
    dl.add_rect(
        [p[0] + 3.0, gy],
        [p[0] + 5.0, gy + 24.0],
        [0x80 as f32 / 255.0; 4],
    )
    .filled(true)
    .build();
    if active && ui.is_mouse_dragging(dear_imgui_rs::MouseButton::Left) {
        let d = ui.mouse_drag_delta(dear_imgui_rs::MouseButton::Left);
        let inward = if from_left { d[0] > 4.0 } else { d[0] < -4.0 };
        if inward {
            *width = default;
            *visible = true;
        }
        ui.reset_mouse_drag_delta(dear_imgui_rs::MouseButton::Left);
    }
}

/// View menu: named viewport angles, frame selected, reset.
fn draw_view_menu(ui: &Ui, on_view: &mut Option<u8>, on_frame: &mut bool) {
    ui.text("View");
    ui.separator();
    if ui.menu_item("Perspective") {
        *on_view = Some(0);
    }
    if ui.menu_item("Front (Numpad 1)") {
        *on_view = Some(1);
    }
    if ui.menu_item("Top (Numpad 7)") {
        *on_view = Some(2);
    }
    if ui.menu_item("Right (Numpad 3)") {
        *on_view = Some(3);
    }
    ui.separator();
    if ui.menu_item("Frame Selected") {
        *on_frame = true;
    }
}

/// Select menu: all / none / invert selection.
fn draw_select_menu(ui: &Ui, selected: &mut Option<usize>, count: usize) {
    ui.text("Select");
    ui.separator();
    if ui.menu_item("All") {
        *selected = Some(0);
    }
    if ui.menu_item("None") {
        *selected = None;
    }
    if ui.menu_item("Invert") {
        *selected = match *selected {
            Some(i) if i + 1 < count => Some(i + 1),
            _ => Some(0),
        };
    }
    ui.text_disabled(format!("{} items", count));
}

/// Add menu: default objects into the scene.
fn draw_add_menu(ui: &Ui, on_add: &mut Option<u8>) {
    ui.text("Add");
    ui.separator();
    if ui.menu_item("Mesh > Cube") {
        *on_add = Some(0);
    }
    if ui.menu_item("Light") {
        *on_add = Some(1);
    }
    if ui.menu_item("Camera") {
        *on_add = Some(2);
    }
}

/// Object menu: transform / duplicate / delete actions.
fn draw_object_menu(
    ui: &Ui,
    on_reset: &mut bool,
    on_dup: &mut bool,
    on_del: &mut bool,
    selected: Option<usize>,
) {
    ui.text("Object");
    ui.separator();
    if ui.menu_item("Reset Transform") {
        *on_reset = true;
    }
    if ui.menu_item("Duplicate") {
        *on_dup = true;
    }
    if ui.menu_item("Delete") {
        *on_del = true;
    }
    ui.separator();
    ui.text_disabled(if selected.is_some() {
        "1 selected"
    } else {
        "No selection"
    });
}

/// ASCII toggle button — avoids the missing-glyph check mark of the Inter font.
fn ascii_toggle(ui: &Ui, label: &str, value: &mut bool) {
    let text = if *value {
        format!("[x] {label}")
    } else {
        format!("[ ] {label}")
    };
    if ui.button(text) {
        *value = !*value;
    }
}

/// Blender-style Viewport Overlays popup (full settings).
fn draw_overlays_popup(ui: &Ui, v: &mut ViewportSettings) {
    ui.text("Viewport Overlays");
    ui.separator();
    ui.text("Guides");
    ui.separator();
    ascii_toggle(ui, "Floor", &mut v.show_floor);
    ui.same_line();
    ascii_toggle(ui, "Axes", &mut v.show_axes);
    ascii_toggle(ui, "Grid", &mut v.show_grid);
    ui.text("Grid scale");
    ui.same_line();
    ui.input_int("##gridsub", &mut v.grid_subdiv);
    ui.separator();
    ui.text("Text");
    ui.separator();
    ascii_toggle(ui, "Stats", &mut v.show_stats);
    ui.same_line();
    ascii_toggle(ui, "Bones", &mut v.show_bones);
    ui.separator();
    ui.text("Geometry");
    ui.separator();
    ascii_toggle(ui, "Wireframe", &mut v.wireframe);
}

/// Blender-style Viewport Shading popup (studio lights, color, x-ray).
fn draw_shading_popup(ui: &Ui, v: &mut ViewportSettings) {
    ui.text("Viewport Shading");
    ui.separator();
    ui.text("Color");
    ui.separator();
    let modes = ["Theme", "Object", "Random"];
    for (i, m) in modes.iter().enumerate() {
        if i > 0 {
            ui.same_line();
        }
        if ui.button_with_size(*m, [70.0, 24.0]) {
            v.color_mode = i as u8;
        }
    }
    ui.separator();
    ui.text("Lighting");
    ui.separator();
    let lights = ["Studio", "MatCap", "Flat", "Scene"];
    for (i, m) in lights.iter().enumerate() {
        if i > 0 {
            ui.same_line();
        }
        if ui.button_with_size(*m, [65.0, 24.0]) {
            v.shading = i as u8;
        }
    }
    ui.separator();
    ascii_toggle(ui, "X-Ray", &mut v.xray);
}

/// Blender-style Viewport Gizmos popup.
fn draw_gizmos_popup(ui: &Ui, v: &mut ViewportSettings) {
    ui.text("Viewport Gizmos");
    ui.separator();
    ascii_toggle(ui, "Show gizmos", &mut v.show_gizmos);
    ui.separator();
    ui.text("Object Gizmos");
    ui.separator();
    ascii_toggle(ui, "Move", &mut v.gizmo_move);
    ui.same_line();
    ascii_toggle(ui, "Rotate", &mut v.gizmo_rotate);
    ui.same_line();
    ascii_toggle(ui, "Scale", &mut v.gizmo_scale);
    ui.separator();
    let orientations = ["Global", "Local", "View", "Cursor"];
    ui.text("Orientation");
    ui.same_line();
    if ui.button_with_size(orientations[v.orientation as usize], [72.0, 24.0]) {
        v.orientation = (v.orientation + 1) % orientations.len() as u8;
    }
}

/// Editable transform panel in Inspector: Location, Rotation, Scale.
fn draw_transform_editor(ui: &Ui, sel: Option<&ResourceEntry>, log: &Rc<RefCell<LogBuffer>>) {
    let title = if let Some(r) = sel {
        r.display_name.as_str()
    } else {
        "Default scene"
    };
    bold_text(ui, None, theme::accent::GOLD, title);
    ui.separator();
    const LABELS: [&str; 3] = ["Location", "Rotation", "Scale"];
    for (i, &label) in LABELS.iter().enumerate() {
        ui.text(format!("{label}:"));
        for j in 0..3 {
            let id = format!("##tr_{i}_{j}");
            ui.same_line();
            ui.set_next_item_width(56.0);
            let mut v = match (i, j) {
                (2, _) => 1.0,
                _ => 0.0,
            };
            ui.input_float(&id, &mut v);
        }
    }
    // Apply button: prompts a log entry since actual mesh edits are per-asset.
    if ui.button_with_size("Update Plane", [84.0, 22.0]) {
        log.borrow_mut()
            .push("[+] Transform updated (plane expansion: edit Plane JSON asset)");
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_studio_workspace(
    ui: &Ui,
    resources: &[ResourceEntry],
    selected: &mut Option<usize>,
    filter: &mut String,
    scene_tex: Option<dear_imgui_wgpu::ExternalTextureId>,
    scene_info: Option<(bool, f32, f32, f32)>,
    on_orbit: &dyn Fn(f32, f32),
    on_zoom: &dyn Fn(f32),
    _on_load_anim: &dyn Fn(),
    _on_load_texture: &dyn Fn(),
    on_toggle_play: &dyn Fn(),
    on_set_time: &dyn Fn(f32),
    project: Option<&PathBuf>,
    on_load_mesh: &dyn Fn(),
    _on_pack: &dyn Fn(),
    status: &str,
    bold_font: Option<dear_imgui_rs::FontId>,
    left_panel_visible: &mut bool,
    right_panel_visible: &mut bool,
    active_toolbox_tab: &mut usize,
    sidebar_width: &mut f32,
    inspector_width: &mut f32,
    log_height: &mut f32,
    is_busy: bool,
    progress_value: f32,
    progress_label: &str,
    log: &Rc<RefCell<LogBuffer>>,
    mono_font: Option<dear_imgui_rs::FontId>,
    viewport_settings: &mut ViewportSettings,
    on_view: &dyn Fn(u8),
    on_frame: &dyn Fn(),
    on_add: &dyn Fn(u8),
    on_reset_transform: &dyn Fn(),
    on_dup: &dyn Fn(),
    on_del: &dyn Fn(),
    on_select_object: &dyn Fn(),
    scene: Option<&scene::SceneRenderer>,
    actions: &Rc<RefCell<Vec<GuiAction>>>,
    tex_preview: &mut TexturePreview,
) {
    // ---- Progress bar (shown only while busy) -----------------------------
    if is_busy {
        let pct = progress_value.clamp(0.0, 1.0);
        let _bg = ui.push_style_color(
            dear_imgui_rs::StyleColor::PlotHistogram,
            [
                0x3e as f32 / 255.0,
                0x6a as f32 / 255.0,
                0x90 as f32 / 255.0,
                0.4,
            ],
        );
        let _frame = ui.push_style_color(
            dear_imgui_rs::StyleColor::FrameBg,
            [
                0x2b as f32 / 255.0,
                0x2d as f32 / 255.0,
                0x31 as f32 / 255.0,
                1.0,
            ],
        );
        let overlay = format!("{progress_label} ({}%)", (pct * 100.0).round() as i32);
        ui.progress_bar_with_overlay(pct, &overlay)
            .size([0.0, 24.0])
            .build();
        ui.separator();
    }

    // ---- Toolbox: 5 real category tabs + contextual action buttons ----------
    ui.text("Toolbox:");
    ui.same_line();
    const TABS: [(&str, u32); 5] = [
        ("Localization", 0x3e6a90),
        ("Lighting & Env", 0xd28e1b),
        ("3D & Maps", 0x23a55a),
        ("Collision & Fonts", 0x5865f2),
        ("Textures & Audio", 0xb57a16),
    ];
    const TAB_ICONS: [&str; 5] = [
        icons::LOCALIZATION,
        icons::LIGHTING,
        icons::MAPS_3D,
        icons::COLLISION,
        icons::TEXTURES,
    ];
    for (i, (label, col)) in TABS.iter().enumerate() {
        if i > 0 {
            ui.same_line();
        }
        let active = *active_toolbox_tab == i;
        let color = if active {
            [
                ((col >> 16) & 0xff) as f32 / 255.0,
                ((col >> 8) & 0xff) as f32 / 255.0,
                (col & 0xff) as f32 / 255.0,
                1.0,
            ]
        } else {
            [
                0x20 as f32 / 255.0,
                0x21 as f32 / 255.0,
                0x24 as f32 / 255.0,
                1.0,
            ]
        };
        let tab_text = format!("{} {}", TAB_ICONS[i], label);
        if accent_button(ui, &tab_text, color) {
            *active_toolbox_tab = i;
        }
    }
    ui.separator();
    // Exact action set from the original Slint toolbox.
    const ACTIONS: [[(&str, u32); 7]; 5] = [
        [
            ("8LD -> XML", 0xd28e1b),
            ("8LD -> XML (Batch)", 0xd28e1b),
            ("XML -> 8LD", 0x23a55a),
            ("XML -> 8LD (Batch)", 0x23a55a),
            ("VPK -> JSON", 0x3e6a90),
            ("JSON -> VPK", 0x1c8849),
            ("", 0),
        ],
        [
            ("DTA -> JSON", 0xd28e1b),
            ("JSON -> DTA", 0x23a55a),
            ("ENV -> JSON", 0x3e6a90),
            ("JSON -> ENV", 0x1c8849),
            ("", 0),
            ("", 0),
            ("", 0),
        ],
        [
            ("Unpack (PRP / OMP)...", 0x3e6a90),
            ("Pack Project", 0x23a55a),
            ("Pack Map (.omp)", 0xd28e1b),
            ("Mesh -> GLB", 0x5865f2),
            ("Mesh -> OBJ", 0x5865f2),
            ("Inject 3D", 0x9b59b6),
            ("Terrain 3D", 0x7f8c8d),
        ],
        [
            ("Collision -> 3D GLB", 0xd28e1b),
            ("Inject GLB into Collision", 0x23a55a),
            ("Font CLB -> JSON", 0x3e6a90),
            ("JSON -> Font CLB", 0x1c8849),
            ("", 0),
            ("", 0),
            ("", 0),
        ],
        [
            ("Texture -> DDS/TGA", 0xd28e1b),
            ("Inject DDS into Texture", 0x23a55a),
            ("Audio -> WAV", 0x3e6a90),
            ("Inject WAV into Audio", 0x1c8849),
            ("", 0),
            ("", 0),
            ("", 0),
        ],
    ];
    for (i, (label, col)) in ACTIONS[*active_toolbox_tab].iter().enumerate() {
        if label.is_empty() {
            continue;
        }
        if i > 0 {
            ui.same_line();
        }
        let r = ((col >> 16) & 0xff) as f32 / 255.0;
        let g = ((col >> 8) & 0xff) as f32 / 255.0;
        let b = (col & 0xff) as f32 / 255.0;
        if accent_button(ui, label, [r, g, b, 1.0]) {
            actions.borrow_mut().push(GuiAction::Convert {
                tab: *active_toolbox_tab,
                idx: i,
            });
        }
    }
    ui.separator();

    // ---- Three-column editor area (fills remaining height) ---------------
    let avail_h = ui.content_region_avail()[1] - 34.0; // reserve room for the status bar
    ui.child_window("##editor_area")
        .size([0.0, avail_h.max(120.0)])
        .flags(
            dear_imgui_rs::WindowFlags::NO_SCROLLBAR
                | dear_imgui_rs::WindowFlags::NO_SCROLL_WITH_MOUSE,
        )
        .build(ui, || {
            // Left: resource explorer â€” collapse/restore by dragging the splitter.
            // Note: draw_resources starts with a filter input. We keep margins aligned.
            if *left_panel_visible {
                ui.child_window("##resources_col")
                    .size([*sidebar_width, 0.0])
                    .border(true)
                    .build(ui, || draw_resources(ui, resources, selected, filter));
                ui.same_line();
                splitter_bar(
                    ui,
                    "##left_splitter",
                    sidebar_width,
                    300.0,
                    650.0,
                    false,
                    left_panel_visible,
                );
                ui.same_line();
            } else {
                restore_splitter(
                    ui,
                    "##left_restore",
                    sidebar_width,
                    300.0,
                    true,
                    left_panel_visible,
                );
                ui.same_line();
            }

            // Center: 3D viewport (CE5 / Blender style â€” fills available space)
            let center_w = ui.content_region_avail()[0]
                - if *right_panel_visible {
                    *inspector_width
                } else {
                    0.0
                };
            ui.child_window("##center_col")
                .size([center_w.max(120.0), 0.0])
                .border(true)
                .flags(
                    dear_imgui_rs::WindowFlags::NO_SCROLLBAR
                        | dear_imgui_rs::WindowFlags::NO_SCROLL_WITH_MOUSE,
                )
                .build(ui, || {
                    // Blender-style viewport header â€” right-aligned compact menus.
                    // Compute the total width of the header widgets and push the
                    // cursor to the right edge of the content region.
                    let hdr_w = ui.calc_text_size("User Perspective")[0]
                        + 8.0  // spacing before V
                        + 300.0 // V S A O (34px) + Ov Sh Gz (38px) + gaps
                        + 8.0;
                    // Right-align relative to the full child-window content width.
                    let win_w = ui.window_width();
                    if win_w > hdr_w {
                        ui.set_cursor_pos_x(win_w - hdr_w - 8.0);
                    }
                    ui.text_disabled("User Perspective");
                    ui.same_line();
                    if ui.button_with_size("V", [34.0, 24.0]) {
                        ui.open_popup("##view_menu");
                    }
                    if let Some(_p) = ui.begin_popup("##view_menu") {
                        let mut view = None;
                        let mut frame = false;
                        draw_view_menu(ui, &mut view, &mut frame);
                        if let Some(v) = view {
                            on_view(v);
                        }
                        if frame {
                            on_frame();
                        }
                    }
                    ui.same_line();
                    if ui.button_with_size("S", [34.0, 24.0]) {
                        ui.open_popup("##select_menu");
                    }
                    if let Some(_p) = ui.begin_popup("##select_menu") {
                        draw_select_menu(ui, selected, resources.len());
                    }
                    ui.same_line();
                    if ui.button_with_size("A", [34.0, 24.0]) {
                        ui.open_popup("##add_menu");
                    }
                    if let Some(_p) = ui.begin_popup("##add_menu") {
                        let mut add = None;
                        draw_add_menu(ui, &mut add);
                        if let Some(a) = add {
                            on_add(a);
                        }
                    }
                    ui.same_line();
                    if ui.button_with_size("O", [34.0, 24.0]) {
                        ui.open_popup("##object_menu");
                    }
                    if let Some(_p) = ui.begin_popup("##object_menu") {
                        let mut reset = false;
                        let mut dup = false;
                        let mut del = false;
                        draw_object_menu(ui, &mut reset, &mut dup, &mut del, *selected);
                        if reset {
                            on_reset_transform();
                        }
                        if dup {
                            on_dup();
                        }
                        if del {
                            on_del();
                        }
                    }
                    ui.same_line();
                    if ui.button_with_size("Ov", [38.0, 24.0]) {
                        ui.open_popup("##overlays_popup");
                    }
                    if let Some(_p) = ui.begin_popup("##overlays_popup") {
                        draw_overlays_popup(ui, viewport_settings);
                    }
                    ui.same_line();
                    if ui.button_with_size("Sh", [38.0, 24.0]) {
                        ui.open_popup("##shading_popup");
                    }
                    if let Some(_p) = ui.begin_popup("##shading_popup") {
                        draw_shading_popup(ui, viewport_settings);
                    }
                    ui.same_line();
                    if ui.button_with_size("Gz", [38.0, 24.0]) {
                        ui.open_popup("##gizmos_popup");
                    }
                    if let Some(_p) = ui.begin_popup("##gizmos_popup") {
                        draw_gizmos_popup(ui, viewport_settings);
                    }
                    ui.separator();

                    // The 3D view, with an animation bar and terminal log docked below.
                    let anim_h = if scene_info.is_some() { 30.0 } else { 0.0 };
                    let avail = ui.content_region_avail();
                    let view_h = (avail[1] - *log_height - anim_h - 6.0).max(64.0);
                    let view_size = [avail[0].max(64.0), view_h];
                    viewport_settings.view_size = view_size;
                    let view_pos = ui.cursor_screen_pos();
                    let view_local = ui.cursor_pos();
                    if let Some(tex) = scene_tex {
                        ui.image(tex.texture_id(), view_size);
                    } else {
                        ui.dummy(view_size);
                    }
                    // Orbit / zoom anywhere in the viewport.
                    let gizmo_active = false;
                    if ui.is_mouse_hovering_rect(
                        view_pos,
                        [view_pos[0] + view_size[0], view_pos[1] + view_size[1]],
                    ) {
                        if ui.is_mouse_dragging(dear_imgui_rs::MouseButton::Left) && !gizmo_active {
                            let d = ui.mouse_drag_delta(dear_imgui_rs::MouseButton::Left);
                            on_orbit(d[0], d[1]);
                            ui.reset_mouse_drag_delta(dear_imgui_rs::MouseButton::Left);
                        }
                        if ui.get_mouse_wheel() != 0.0 {
                            on_zoom(ui.get_mouse_wheel());
                        }
                        // Click near the cube's projected center to select it (Blender-style).
                        if ui.is_mouse_clicked(dear_imgui_rs::MouseButton::Left) {
                            let mp = ui.mouse_pos();
                            if let Some(s) = scene {
                                // Pick against the loaded mesh's projected bounds;
                                // fall back to the default cube centre.
                                let hit = if let Some((mn, mx)) = s.screen_bounds() {
                                    let x0 = view_pos[0] + (mn[0] * 0.5 + 0.5) * view_size[0];
                                    let x1 = view_pos[0] + (mx[0] * 0.5 + 0.5) * view_size[0];
                                    let y0 = view_pos[1] + (0.5 - mx[1] * 0.5) * view_size[1];
                                    let y1 = view_pos[1] + (0.5 - mn[1] * 0.5) * view_size[1];
                                    mp[0] >= x0 && mp[0] <= x1 && mp[1] >= y0 && mp[1] <= y1
                                } else {
                                    let ndc = s.world_to_ndc([0.0, 0.0, 0.0]);
                                    let cx = view_pos[0] + (ndc[0] * 0.5 + 0.5) * view_size[0];
                                    let cy = view_pos[1] + (0.5 - ndc[1] * 0.5) * view_size[1];
                                    ((mp[0] - cx).powi(2) + (mp[1] - cy).powi(2)).sqrt() < 70.0
                                };
                                viewport_settings.selected_object = hit;
                                if hit {
                                    on_select_object();
                                }
                            }
                        }
                    }

                    // Overlay hints drawn on top of the viewport.
                    dl_overlay(
                        ui,
                        view_pos,
                        view_size,
                        selected,
                        resources,
                        scene_tex.is_some(),
                    );
                    // Vertical tool shelf and axis gizmo (Blender-style).
                    viewport_tool_shelf(ui, view_local, &mut viewport_settings.active_tool);
                    // Axis gizmo and grid are drawn by the original treovl-render.

                    // Animation controls between the 3D view and the terminal log (Blender-style).
                    if let Some((playing, t, dur, fps)) = scene_info {
                        ui.child_window("##animation_bar")
                            .size([0.0, 30.0])
                            .border(false)
                            .build(ui, || {
                                if ui.button(if playing { "|| Pause" } else { "> Play" }) {
                                    on_toggle_play();
                                }
                                ui.same_line();
                                ui.text(format!("{t:.2}s / {dur:.2}s @ {fps:.0} fps"));
                                ui.same_line();
                                let mut scrub = t;
                                if ui.slider("##timeline", 0.0, dur, &mut scrub) {
                                    on_set_time(scrub);
                                }
                            });
                    }

                    // Terminal log docked under the viewport via horizontal splitter.
                    hsplitter_bar(ui, "##log_splitter", log_height, 60.0, 300.0);
                    ui.child_window("##docked_log")
                        .size([0.0, *log_height])
                        .border(true)
                        .build(ui, || draw_log(ui, log, mono_font));
                });
            if *right_panel_visible {
                ui.same_line();
                splitter_bar(
                    ui,
                    "##right_splitter",
                    inspector_width,
                    220.0,
                    480.0,
                    true,
                    right_panel_visible,
                );
                ui.same_line();

                // Right: inspector
                ui.child_window("##inspector_col")
                    .size([*inspector_width, 0.0])
                    .border(true)
                    .build(ui, || {
                        bold_text(ui, bold_font, theme::accent::GOLD, "INSPECTOR");
                        ui.separator();
                        if let Some(idx) = *selected {
                            if let Some(r) = resources.get(idx) {
                                ui.text(&r.display_name);
                            }
                        } else {
                            ui.text("No selection");
                        }
                        ui.separator();
                        ui.text_colored(theme::accent::MINT, "TRANSFORM");
                        ui.separator();
                        draw_transform_editor(ui, selected.and_then(|i| resources.get(i)), log);
                        ui.separator();
                        ui.text_colored(theme::accent::MINT, "PROPERTIES");
                        ui.separator();
                        draw_inspector(
                            ui,
                            resources,
                            *selected,
                            project,
                            on_load_mesh,
                            scene,
                            viewport_settings,
                            actions,
                            tex_preview,
                        );
                        ui.separator();
                        ui.text_colored(theme::accent::MINT, "PATH");
                        ui.separator();
                        if let Some(idx) = *selected {
                            if let Some(r) = resources.get(idx) {
                                ui.text_wrapped(&r.path);
                            }
                        } else {
                            ui.text("No resource selected");
                        }
                        ui.separator();
                        ui.text_colored(theme::accent::MINT, "LINKS");
                        ui.separator();
                        ui.child_window("##links")
                            .size([0.0, 120.0])
                            .border(true)
                            .build(ui, || {
                                ui.text("No links");
                            });
                        ui.text("FaceFX clips: 0");
                    });
            } else {
                ui.same_line();
                restore_splitter(
                    ui,
                    "##right_restore",
                    inspector_width,
                    260.0,
                    false,
                    right_panel_visible,
                );
            }
        });
    // ---- Status bar -------------------------------------------------------
    ui.separator();
    let status_color = if status.contains('!') || status.to_lowercase().contains("error") {
        theme::accent::RED
    } else {
        [
            0x4c as f32 / 255.0,
            0xaf as f32 / 255.0,
            0x50 as f32 / 255.0,
            1.0,
        ]
    };
    ui.text_colored(theme::accent::GOLD, "Project:");
    ui.same_line();
    ui.text_colored(status_color, status);
}

#[allow(clippy::too_many_arguments)]
fn draw_menu_bar(
    ui: &Ui,
    status: &str,
    on_pack: &dyn Fn(),
    on_open: &dyn Fn(),
    on_unpack: &dyn Fn(),
    show_new_project: &mut bool,
    show_authoring: &mut bool,
    show_mods: &mut bool,
    actions: &Rc<RefCell<Vec<GuiAction>>>,
    catalog: &i18n::Catalog,
    project: Option<&PathBuf>,
    item_count: usize,
) {
    if let Some(_bar) = ui.begin_main_menu_bar() {
        if let Some(menu) = ui.begin_menu(catalog.tr("menu.file")) {
            if ui.menu_item(catalog.tr("menu.new_project")) {
                *show_new_project = true;
            }
            if ui.menu_item(catalog.tr("menu.open_project")) {
                on_open();
            }
            if ui.menu_item(catalog.tr("menu.open_assets_folder")) {
                actions.borrow_mut().push(GuiAction::OpenAssetsFolder);
            }
            ui.separator();
            if ui.menu_item(catalog.tr("menu.pack")) {
                on_pack();
            }
            if ui.menu_item(catalog.tr("menu.clean_rebuild")) {
                actions.borrow_mut().push(GuiAction::CleanRebuild);
            }
            menu.end();
        }
        if let Some(menu) = ui.begin_menu(catalog.tr("menu.project")) {
            if ui.menu_item(catalog.tr("menu.unpack")) {
                on_unpack();
            }
            if ui.menu_item(catalog.tr("menu.mass_unpack")) {
                actions.borrow_mut().push(GuiAction::MassUnpack);
            }
            ui.separator();
            if ui.menu_item(catalog.tr("menu.add_leaf")) {
                *show_authoring = true;
            }
            if ui.menu_item(catalog.tr("menu.add_container")) {
                *show_authoring = true;
            }
            menu.end();
        }
        if let Some(menu) = ui.begin_menu("Mods") {
            if ui.menu_item(catalog.tr("menu.create_patch")) {
                actions.borrow_mut().push(GuiAction::CreatePatch);
            }
            if ui.menu_item(catalog.tr("menu.apply_patch")) {
                actions.borrow_mut().push(GuiAction::ApplyPatch);
            }
            ui.separator();
            if ui.menu_item(catalog.tr("menu.apply_mod")) {
                *show_mods = true;
            }
            if ui.menu_item(catalog.tr("menu.apply_profile")) {
                actions.borrow_mut().push(GuiAction::ApplyProfile);
            }
            if ui.menu_item(catalog.tr("menu.revert_mod")) {
                *show_mods = true;
            }
            ui.separator();
            if ui.menu_item(catalog.tr("menu.package_mod")) {
                actions.borrow_mut().push(GuiAction::PackageMod);
            }
            if ui.menu_item(catalog.tr("menu.install_mod_package")) {
                actions.borrow_mut().push(GuiAction::InstallModPackage);
            }
            menu.end();
        }
        if let Some(menu) = ui.begin_menu("Tools") {
            if ui.menu_item(catalog.tr("menu.generate_facefx_dumps")) {
                actions.borrow_mut().push(GuiAction::GenerateFaceFxDumps);
            }
            ui.separator();
            if ui.menu_item(catalog.tr("menu.validate_chunk")) {
                actions.borrow_mut().push(GuiAction::ValidateChunk);
            }
            if ui.menu_item(catalog.tr("menu.dump_tag_tree")) {
                actions.borrow_mut().push(GuiAction::DumpTagTree);
            }
            if ui.menu_item(catalog.tr("menu.reset_vanilla")) {
                actions.borrow_mut().push(GuiAction::ResetVanilla);
            }
            menu.end();
        }
        // Right-aligned project summary, as in the Slint screenshot.
        let info = if let Some(p) = project {
            format!("Project: {}   items: {}", p.display(), item_count)
        } else {
            "No project loaded".to_string()
        };
        let w = ui.calc_text_size(&info)[0];
        let bar_w = ui.content_region_avail()[0];
        ui.set_cursor_pos_x(bar_w - w - 8.0);
        ui.text_colored(theme::accent::GOLD, &info);
        let _ = status;
    }
}

fn draw_resources(
    ui: &Ui,
    resources: &[ResourceEntry],
    selected: &mut Option<usize>,
    filter: &mut String,
) {
    // Filter stays fixed above the scrollable list.
    ui.input_text("##filter", filter)
        .hint("(?) Filter resources by name, ID or type...")
        .build();
    ui.separator();
    let list_h = ui.content_region_avail()[1].max(60.0);
    ui.child_window("##resource_list")
        .size([0.0, list_h])
        .build(ui, || draw_resource_list(ui, resources, selected, filter));
}

fn draw_resource_list(
    ui: &Ui,
    resources: &[ResourceEntry],
    selected: &mut Option<usize>,
    filter: &str,
) {
    let f = filter.to_lowercase();
    for (idx, r) in resources.iter().enumerate() {
        if !f.is_empty()
            && !r.display_name.to_lowercase().contains(&f)
            && !r.kind_name.to_lowercase().contains(&f)
        {
            continue;
        }
        let kind = r.kind_name.to_lowercase();
        let icon = if kind.contains("particle") || kind.contains("fire") {
            icons::KIND_PARTICLE
        } else if kind.contains("mesh") {
            icons::KIND_MESH
        } else if kind.contains("texture") {
            icons::KIND_TEXTURE
        } else if kind.contains("shader") {
            icons::KIND_SHADER
        } else {
            icons::KIND_DEFAULT
        };
        let label = format!(
            "[{}] {}\n       {} | {}",
            icon, r.display_name, r.kind_name, r.size
        );
        if ui
            .selectable_config(&label)
            .selected(*selected == Some(idx))
            .build()
        {
            *selected = Some(idx);
        }
    }
}

fn collect_props(v: &serde_json::Value, prefix: &str, out: &mut Vec<PropertyRow>) {
    match v {
        serde_json::Value::Object(map) => {
            for (k, val) in map {
                let key = if prefix.is_empty() {
                    k.clone()
                } else {
                    format!("{prefix}.{k}")
                };
                if val.is_object() || val.is_array() {
                    collect_props(val, &key, out);
                } else {
                    out.push(PropertyRow {
                        key,
                        value: val.to_string(),
                    });
                }
            }
        }
        serde_json::Value::Array(arr) => {
            for (i, val) in arr.iter().take(64).enumerate() {
                let key = format!("{prefix}[{i}]");
                if val.is_object() || val.is_array() {
                    collect_props(val, &key, out);
                } else {
                    out.push(PropertyRow {
                        key,
                        value: val.to_string(),
                    });
                }
            }
        }
        _ => {}
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_inspector(
    ui: &Ui,
    resources: &[ResourceEntry],
    selected: Option<usize>,
    project: Option<&PathBuf>,
    on_load_mesh: &dyn Fn(),
    _scene: Option<&scene::SceneRenderer>,
    vp: &mut ViewportSettings,
    actions: &Rc<RefCell<Vec<GuiAction>>>,
    tex_preview: &mut TexturePreview,
) {
    let Some(idx) = selected else {
        ui.text("No resource selected");
        return;
    };
    let Some(r) = resources.get(idx) else {
        return;
    };
    let kind = r.kind_name.to_lowercase();

    ui.text(&r.display_name);
    ui.separator();
    ui.text(format!("Kind: {}", r.kind_name));
    ui.text(format!("Size: {}", r.size));
    if r.is_modified {
        ui.text_colored(theme::accent::GOLD, "[MODIFIED]");
    }
    ui.text_wrapped(format!("Chunk: {}", r.path));
    if kind.contains("mesh") && ui.button("Load into Viewport") {
        on_load_mesh();
    }
    ui.separator();

    // Texture inspector: actions + live preview + resolution/format.
    if kind.contains("texture") || r.display_name.to_lowercase().ends_with(".dds") {
        draw_texture_inspector(ui, r, actions, tex_preview);
        return;
    }

    // 3D Object Entity Editor panels.
    if kind.contains("mesh") {
        draw_object_editor(ui, r, resources, project, vp, actions);
        return;
    }

    if !r.edit_path.is_empty() {
        let full = project.map(|p| p.join(&r.edit_path)).unwrap_or_default();
        ui.text_wrapped(format!("Edit: {}", full.display()));
        if let Ok(text) = std::fs::read_to_string(&full) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) {
                let mut rows = Vec::new();
                collect_props(&v, "", &mut rows);
                ui.text(format!("Properties: {}", rows.len()));
                ui.separator();
                ui.child_window("Props")
                    .size([0.0, 260.0])
                    .border(true)
                    .build(ui, || {
                        for row in rows.iter().take(300) {
                            ui.text(format!("{}: {}", row.key, row.value));
                        }
                    });
            } else {
                ui.text_wrapped(text.chars().take(500).collect::<String>());
            }
        }
    } else {
        ui.text("No editable asset (binary-only leaf)");
    }
}

fn draw_texture_inspector(
    ui: &Ui,
    r: &ResourceEntry,
    actions: &Rc<RefCell<Vec<GuiAction>>>,
    preview: &mut TexturePreview,
) {
    use treovl_core::engine::assets::texture::parse_texture_chunk;
    use treovl_core::utils::dds_decoder::decode_to_rgba;

    if preview.path != r.path {
        preview.path = r.path.clone();
        preview.pending = None;
        preview.id = None;
        if let Ok(bytes) = std::fs::read(&r.path)
            && let Ok(tex) = parse_texture_chunk(&bytes)
        {
            preview.width = tex.width;
            preview.height = tex.height;
            preview.format = format!("{:?}", tex.format);
            let rgba = decode_to_rgba(tex.width, tex.height, tex.format, &tex.pixel_data);
            preview.pending = Some((rgba, tex.width, tex.height));
        }
    }

    if accent_button(ui, "Validate Chunk", [0xd2 as f32 / 255.0, 0x8e as f32 / 255.0, 0x1b as f32 / 255.0, 1.0]) {
        actions.borrow_mut().push(GuiAction::ValidateChunk);
    }
    ui.same_line();
    if accent_button(ui, "Dump Tag Tree", [0x3e as f32 / 255.0, 0x6a as f32 / 255.0, 0x90 as f32 / 255.0, 1.0]) {
        actions.borrow_mut().push(GuiAction::DumpTagTree);
    }
    if accent_button(ui, "Export to Image", [0x3e as f32 / 255.0, 0x6a as f32 / 255.0, 0x90 as f32 / 255.0, 1.0]) {
        actions.borrow_mut().push(GuiAction::ExportImage);
    }
    ui.same_line();
    if accent_button(ui, "Replace from Image", [0x23 as f32 / 255.0, 0xa5 as f32 / 255.0, 0x5a as f32 / 255.0, 1.0]) {
        actions.borrow_mut().push(GuiAction::ReplaceImage);
    }
    ui.text(format!(
        "Resolution: {}x{} | Format: {}",
        preview.width, preview.height, preview.format
    ));
    if accent_button(ui, "Reset to Vanilla", [0xa5 as f32 / 255.0, 0x32 as f32 / 255.0, 0x32 as f32 / 255.0, 1.0]) {
        actions.borrow_mut().push(GuiAction::ResetVanilla);
    }
    ui.separator();
    if let Some(id) = preview.id {
        let max_w = ui.content_region_avail()[0].max(64.0);
        let scale = (max_w / preview.width.max(1) as f32).min(1.0);
        ui.image(id.texture_id(), [
            (preview.width as f32 * scale).max(1.0),
            (preview.height as f32 * scale).max(1.0),
        ]);
    } else {
        ui.text("Preview unavailable");
    }
}

fn draw_object_editor(
    ui: &Ui,
    r: &ResourceEntry,
    resources: &[ResourceEntry],
    project: Option<&PathBuf>,
    vp: &mut ViewportSettings,
    actions: &Rc<RefCell<Vec<GuiAction>>>,
) {
    use treovl_core::engine::assets::mesh::extract_mesh_geometry;
    use treovl_core::engine::project::clips::discover_facefx_animations;

    // Object toolbar (mirrors the original Slint toggles).
    let toggles: [(&str, &mut bool); 9] = [
        ("Skin", &mut vp.skinning),
        ("Root", &mut vp.root_motion),
        ("Mesh", &mut vp.show_mesh),
        ("Skel", &mut vp.show_skeleton),
        ("X-Ray", &mut vp.xray),
        ("Names", &mut vp.names),
        ("Wire", &mut vp.wireframe),
        ("VL", &mut vp.vertex_labels),
        ("SurfW", &mut vp.surface_wire),
    ];
    for (i, (label, value)) in toggles.into_iter().enumerate() {
        if i % 5 != 0 {
            ui.same_line();
        }
        let suffix = if *value { ":ON" } else { ":OFF" };
        if ui.small_button(format!("{label}{suffix}")) {
            *value = !*value;
        }
    }
    if ui.small_button("RigW") {
        vp.skin_weights = !vp.skin_weights;
    }
    ui.same_line();
    if ui.small_button(if vp.smooth_weights { "SmoothW:ON" } else { "SmoothW:OFF" }) {
        vp.smooth_weights = !vp.smooth_weights;
    }
    ui.same_line();
    if ui.small_button(if vp.together { "Together:ON" } else { "Together:OFF" }) {
        vp.together = !vp.together;
    }
    ui.separator();
    ui.text("FOV");
    ui.same_line();
    ui.slider("##fov", 20.0, 120.0, &mut vp.fov);
    ui.text("Bright");
    ui.same_line();
    ui.slider("##bright", 0.0, 1.5, &mut vp.brightness);
    let sets = ["Ground (Default)", "Underground", "Town", "Sky", "Custom"];
    ui.combo("Lighting set", &mut vp.light_set, &sets, |s| {
        std::borrow::Cow::Borrowed(*s)
    });
    ui.separator();

    // Geometry stats from the real chunk bytes.
    if let Ok(bytes) = std::fs::read(&r.path)
        && let Ok(mesh) = extract_mesh_geometry(&bytes)
    {
        let bounds = treovl_core::engine::project::mesh::mesh_bounds(&mesh.positions);
            ui.text_colored(theme::accent::GOLD, "Geometry Stats");
            ui.text(format!("Vertices: {}", mesh.positions.len()));
            ui.text(format!("Triangles: {}", mesh.indices.len() / 3));
            ui.text(format!("Submeshes: {}", mesh.aux_blocks.len().max(1)));
            ui.text(format!("Skinned: {}", mesh.is_skinned));
            if let Some((min, max)) = bounds {
                ui.text(format!(
                    "Bounds: [{:.2},{:.2},{:.2}] .. [{:.2},{:.2},{:.2}]",
                    min.x, min.y, min.z, max.x, max.y, max.z
                ));
            }
            ui.text(format!("Bones: {}", mesh.bones.len()));
            ui.text(format!("Palette: {} names", mesh.palette_names.len()));

            // Bone weight palette (average weight per joint).
            if !mesh.weights.is_empty() {
                let mut sums: std::collections::HashMap<usize, f32> =
                    std::collections::HashMap::new();
                for (i, w) in mesh.weights.iter().enumerate() {
                    let Some(js) = mesh.joints.get(i) else {
                        break;
                    };
                    let components = [w.x, w.y, w.z, w.w];
                    for k in 0..4 {
                        let joint = js[k] as usize;
                        *sums.entry(joint).or_default() += components[k];
                    }
                }
                let mut bones: Vec<(usize, f32)> = sums.into_iter().collect();
                bones.sort_by(|a, b| b.1.total_cmp(&a.1));
                if !bones.is_empty() {
                    ui.text_colored(theme::accent::GOLD, "ALL BONES");
                    ui.child_window("##bone_palette")
                        .size([0.0, 120.0])
                        .border(true)
                        .build(ui, || {
                            let max = bones[0].1.max(1e-5);
                            for (joint, weight) in bones.iter().take(40) {
                                let name = mesh
                                    .palette_names
                                    .get(*joint)
                                    .cloned()
                                    .unwrap_or_else(|| format!("joint_{joint}"));
                                let cells = ((weight / max) * 16.0).round() as usize;
                                let bar = format!("{}{}", "#".repeat(cells), "-".repeat(16 - cells));
                                ui.text(format!("{name}: [{bar}]"));
                            }
                        });
            }
        }
    }

    // Body animations from the project resource list.
    let anims: Vec<&ResourceEntry> = resources
        .iter()
        .filter(|e| {
            let k = e.kind_name.to_lowercase();
            k.contains("animation") || k.contains("clip")
        })
        .collect();
    ui.text_colored(theme::accent::GOLD, format!("Body Animations ({})", anims.len()));
    ui.child_window("##body_anims")
        .size([0.0, 110.0])
        .border(true)
        .build(ui, || {
            for (i, a) in anims.iter().take(40).enumerate() {
                if ui.selectable_config(&format!("{}: {}", i, a.display_name))
                    .selected(vp.body_anim == i)
                    .build()
                {
                    vp.body_anim = i;
                    actions.borrow_mut().push(GuiAction::LoadAnim(PathBuf::from(&a.path)));
                }
            }
        });

    // FaceFX animations discovered for this mesh.
    let stem = r.display_name.split('.').next().unwrap_or(&r.display_name);
    let facefx = project
        .map(|p| discover_facefx_animations(&r.display_name, stem, Some(p)))
        .unwrap_or_default();
    ui.text_colored(theme::accent::GOLD, format!("FaceFX Animations ({})", facefx.len()));
    ui.child_window("##facefx_anims")
        .size([0.0, 110.0])
        .border(true)
        .build(ui, || {
            for (i, clip) in facefx.iter().take(40).enumerate() {
                if ui.selectable_config(&format!(
                    "{}: {} ({:.2}s)",
                    i, clip.name, clip.duration_seconds
                ))
                .selected(vp.facefx_anim == i)
                .build()
                {
                    actions.borrow_mut().push(GuiAction::LoadFaceFx {
                        index: i,
                        name: clip.name.clone(),
                    });
                }
            }
        });
}

#[allow(clippy::too_many_arguments)]
fn draw_native_editor(
    ui: &Ui,
    leaves: &[NativeLeaf],
    filter: &mut String,
    leaf: Option<&treovl_core::engine::container::native_edit::NativeLeaf>,
    selected_native: &mut Option<usize>,
    element_hex: &mut String,
    element_msg: &mut String,
    mono_font: Option<dear_imgui_rs::FontId>,
    on_open_leaf: &dyn Fn(usize),
    on_apply_element: &dyn Fn(usize, String),
    on_restore_element: &dyn Fn(usize),
) {
    // Tree (top half)
    ui.text("Leaves (click to open):");
    ui.input_text("##native_filter", filter).build();
    ui.child_window("NativeTree")
        .size([0.0, 180.0])
        .border(true)
        .build(ui, || {
            let f = filter.to_lowercase();
            for (idx, leaf_entry) in leaves.iter().enumerate() {
                if !f.is_empty()
                    && !leaf_entry.name.to_lowercase().contains(&f)
                    && !leaf_entry.path.to_lowercase().contains(&f)
                {
                    continue;
                }
                let indent = "  ".repeat(leaf_entry.depth.min(10));
                if ui
                    .selectable_config(&format!("{}{}", indent, leaf_entry.name))
                    .selected(*selected_native == Some(idx))
                    .build()
                {
                    *selected_native = Some(idx);
                    on_open_leaf(idx);
                }
            }
        });

    ui.separator();
    if let Some(leaf) = leaf {
        ui.text(format!(
            "{} ({} bytes)",
            leaf.chunk_rel_path.rsplit('/').next().unwrap_or(""),
            leaf.bytes.len()
        ));
        ui.text(format!(
            "type={:?} container={}",
            leaf.type_id
                .map(|t| format!("0x{t:08X}"))
                .unwrap_or_default(),
            leaf.is_container
        ));
        if !element_msg.is_empty() {
            ui.text_colored(theme::accent::GREEN, element_msg);
        }
        ui.separator();
        for (eidx, el) in leaf.elements.iter().enumerate() {
            let label = format!("[{}] id=0x{:02X} size={}", eidx, el.id, el.raw.len());
            if ui
                .selectable_config(&label)
                .selected(*selected_native == Some(eidx) && !element_hex.is_empty())
                .build()
            {
                // Show raw hex in the editor box without re-opening a leaf.
                *element_hex = el
                    .raw
                    .iter()
                    .map(|b| format!("{b:02X}"))
                    .collect::<Vec<_>>()
                    .join(" ");
            }
        }
        ui.separator();
        ui.text("Element hex (space-separated bytes):");
        let _font = mono_font.map(|f| ui.push_font(f));
        ui.input_text_multiline("##element_hex", element_hex, [0.0, 80.0])
            .build();
        drop(_font);
        if let Some(sel) = *selected_native {
            if ui.button("Apply element") {
                on_apply_element(sel, element_hex.clone());
            }
            ui.same_line();
            if ui.button("Restore element") {
                on_restore_element(sel);
            }
        }
    } else {
        ui.text("No leaf opened. Click a leaf in the tree above.");
    }
}

fn draw_log(ui: &Ui, log: &Rc<RefCell<LogBuffer>>, mono_font: Option<dear_imgui_rs::FontId>) {
    let _font = mono_font.map(|f| ui.push_font(f));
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
    }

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
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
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

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(w) = self.app.window.as_ref() {
            w.request_redraw();
        }
    }
}

impl AppHandler {
    #[allow(clippy::collapsible_if)]
    fn render(&mut self) {
        let app = &mut self.app;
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
                if let Some(out_dir) = rfd::FileDialog::new().pick_folder() {
                    use treovl_core::engine::container::project::unpack_archive;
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
        if let Some(path) = app.pending_mesh.take()
            && let Ok(bytes) = std::fs::read(&path)
        {
            let loaded = app
                .scene
                .as_mut()
                .and_then(|s| s.load_mesh(device, queue, &bytes).ok());
            load_msg = Some(match loaded {
                Some(v) => format!("[+] Loaded mesh: {} vertices from {}", v, path.display()),
                None => "[!] Mesh load failed".to_string(),
            });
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
        let vp = app.viewport.clone();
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
                    vp.skin_weights,
                    (vp.skin_debug_bone >= 0).then_some(vp.skin_debug_bone as u32),
                );
                s.set_fov(vp.fov);
                s.set_selected(vp.selected_object);
                // Keep the offscreen texture (and thus camera aspect ratio) in
                // sync with the actual ImGui viewport rectangle.
                s.resize(
                    device,
                    surface_format,
                    vp.view_size[0].max(64.0) as u32,
                    vp.view_size[1].max(64.0) as u32,
                );
                s.render(device, queue, 1.0 / 60.0);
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
        let mut left_panel_visible = app.left_panel_visible;
        let mut right_panel_visible = app.right_panel_visible;
        let mut active_toolbox_tab = app.active_toolbox_tab;
        let mut sidebar_width = app.sidebar_width;
        let mut inspector_width = app.inspector_width;
        let mut log_height = app.log_height;
        let is_busy = app.is_busy;
        let progress_value = app.progress_value;
        let progress_label = app.progress_label.clone();
        let log_pack = log_rc.clone();
        let log_new = log_rc.clone();
        let np_dir_new = np_dir.clone();
        let np_name_new = np_name.clone();

        let orbit_delta = Rc::new(RefCell::new((0.0f32, 0.0f32)));
        let zoom_delta = Rc::new(RefCell::new(0.0f32));
        let load_mesh_path = Rc::new(RefCell::new(None::<PathBuf>));
        let orbit_q = orbit_delta.clone();
        let zoom_q = zoom_delta.clone();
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
        let mut show_authoring = app.show_authoring;
        let mut author_parent = app.author_parent.clone();
        let mut author_id = app.author_id;
        let mut show_mods = app.show_mods;
        let mut mod_id = app.mod_id.clone();

        draw_ui(
            ui,
            &status,
            &log_rc,
            &resources_snapshot,
            &native_snapshot,
            &mut selected,
            &mut filter,
            &mut native_filter,
            &mut show_new_project,
            &mut show_authoring,
            &mut author_parent,
            &mut author_id,
            &mut show_mods,
            &mut mod_id,
            &mut np_dir,
            &mut np_name,
            &mut left_panel_visible,
            &mut right_panel_visible,
            &mut active_toolbox_tab,
            &mut sidebar_width,
            &mut inspector_width,
            &mut log_height,
            is_busy,
            progress_value,
            &progress_label,
            &app.catalog,
            &actions,
            app.fonts.mono,
            app.fonts.ui_bold,
            project_dir.as_ref(),
            scene_tex,
            scene_info,
            &mut app.tex_preview,
            &mut app.viewport,
            &on_view,
            &on_frame,
            &on_add,
            &on_reset_transform,
            &on_dup,
            &on_del,
            &on_select_object,
            app.scene.as_ref(),
            &on_orbit,
            &on_zoom,
            &on_load_mesh,
            &on_load_anim,
            &on_load_texture,
            &on_toggle_play,
            &on_set_time,
            &on_pack,
            &on_new,
            &on_open,
            &on_unpack,
            app.native_leaf.as_ref(),
            &mut sel_native,
            &mut elem_hex,
            &mut elem_msg,
            &on_open_leaf,
            &on_apply_element,
            &on_restore_element,
        );
        // Persist popup state and hand queued commands to the next frame.
        app.queued_actions = actions.borrow_mut().drain(..).collect();
        app.show_authoring = show_authoring;
        app.author_parent = author_parent;
        app.author_id = author_id;
        app.show_mods = show_mods;
        app.mod_id = mod_id;

        // Upload a decoded texture preview once per newly selected texture.
        if let Some((rgba, tw, th)) = app.tex_preview.pending.take() {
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
            app.tex_preview.texture = Some(texture);
            app.tex_preview.id = id;
        }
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
            match a {
                0 => {
                    // Add Cube: reset the default cube geometry in the scene.
                    if let (Some(d), Some(q)) = (app.device.as_ref(), app.queue.as_ref()) {
                        if let Some(s) = app.scene.as_mut() {
                            s.load_default_cube(d, q);
                        }
                    }
                    app.log("[+] Added Cube to scene");
                }
                1 => app.log("[+] Light added (visual only - no light entity yet)"),
                2 => app.log("[+] Camera added (uses the default viewport camera)"),
                _ => {}
            }
        }
        if *pending_reset_transform.borrow() {
            if let Some(s) = app.scene.as_mut() {
                s.reset_object();
            }
            app.log("[*] Transform reset (location=0, rotation=0, scale=1)");
        }
        if *pending_dup.borrow() {
            app.log("[*] Duplicate queued (mesh copy not yet implemented)");
        }
        if *pending_del.borrow() {
            app.log("[*] Delete queued (selection cleared)");
            app.selected = None;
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
            let mp = load_mesh_path.borrow();
            if mp.is_some() {
                app.pending_mesh = mp.clone();
            }
        }
        // Auto-load a mesh when a new Mesh Resource is selected in the explorer.
        if selected != app.last_loaded_selection {
            if let Some(idx) = selected {
                if let Some(r) = resources_snapshot.get(idx) {
                    if r.kind_name.to_lowercase().contains("mesh") {
                        app.pending_mesh = Some(PathBuf::from(&r.path));
                    }
                }
            }
            // Any selection marks the object as active → original renders gizmo.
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
        app.left_panel_visible = left_panel_visible;
        app.right_panel_visible = right_panel_visible;
        app.active_toolbox_tab = active_toolbox_tab;
        app.sidebar_width = sidebar_width;
        app.inspector_width = inspector_width;
        app.log_height = log_height;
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

fn main() {
    let event_loop = EventLoop::new().expect("event loop");
    let mut handler = AppHandler { app: App::new() };
    event_loop.run_app(&mut handler).expect("run");
}
