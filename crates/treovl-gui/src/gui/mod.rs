pub mod archive;
pub mod assets;
pub mod commands;
pub mod i18n;
pub mod textures;
pub mod worker;

use parking_lot::Mutex;
use slint::ComponentHandle;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, mpsc};
use std::thread;

use crate::{AppWindow, AssetItem};
use commands::{SystemCmd, WorkerCommand};
use treovl_core::engine::analysis::resource_graph::ResourceGraph;
use treovl_core::engine::assets::animation::AnimationClip;
use treovl_core::engine::project::scan::scan_project_assets;
use treovl_core::engine::project::types::{AvailableRig, CachedAsset, RenderSubmesh};
use treovl_core::utils::logger::UiLogger;
use treovl_render::ViewportCamera;
use worker::BackgroundWorker;

#[derive(Clone)]
pub struct ActiveMeshPreview {
    pub submeshes: Vec<RenderSubmesh>,
    pub is_composite: bool,
    pub composite_name: String,
    pub available_clips: Vec<AnimationClip>,
    pub available_facefx_clips: Vec<AnimationClip>,
    pub current_facefx_clip_index: Option<usize>,
    pub current_clip_index: Option<usize>,
    /// Play the selected FaceFX clip together with the selected body clip.
    pub play_facefx_with_body: bool,
    pub available_rigs: Vec<AvailableRig>,
    pub current_rig_index: Option<usize>,
    pub current_time_seconds: f32,
    pub is_playing: bool,
    pub playback_speed: f32,
}

#[derive(Default)]
pub struct ProjectState {
    pub all_ui_items: Vec<AssetItem>,
    pub all_cached_assets: Vec<CachedAsset>,
    pub all_search_haystack: Vec<String>,
    pub visible_indices: Vec<usize>,
    pub current_proj_dir: Option<PathBuf>,
    pub resource_graph: Option<ResourceGraph>,
    pub filter_generation: u64,
}

#[derive(Default)]
pub struct ViewportState {
    pub camera: ViewportCamera,
    pub is_skinning_enabled: bool,
    pub is_root_motion_enabled: bool,
    pub show_mesh: bool,
    pub show_skeleton: bool,
    pub show_xray: bool,
    pub show_bone_names: bool,
    pub show_wireframe: bool,
    pub show_grid: bool,
    pub skin_debug: bool,
    pub skin_debug_bone: Option<u32>,
    pub smooth_weights: bool,
    pub show_deform_clusters: bool,
    pub surface_wire: bool,
    pub wire_opacity: f32,
    pub is_interacting: bool,
}

#[derive(Default)]
pub struct SelectionState {
    pub active_mesh: Option<ActiveMeshPreview>,
}

#[derive(Default)]
pub struct AppState {
    pub project: ProjectState,
    pub viewport: ViewportState,
    pub selection: SelectionState,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            viewport: ViewportState {
                is_skinning_enabled: true,
                is_root_motion_enabled: false,
                show_mesh: true,
                show_skeleton: true,
                show_xray: true,
                show_bone_names: false,
                show_wireframe: false,
                show_grid: true,
                skin_debug: false,
                surface_wire: false,
                wire_opacity: 0.7,
                is_interacting: false,
                ..Default::default()
            },
            ..Default::default()
        }
    }
}

pub fn resolve_project_dir(path: &Path) -> PathBuf {
    if path.is_file() {
        path.parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| path.to_path_buf())
    } else {
        path.to_path_buf()
    }
}

/// Turns the scanned project chunks into the rows of the asset list.
pub fn scan_project_folder(project_dir: &Path) -> (Vec<AssetItem>, Vec<CachedAsset>, Vec<String>) {
    let mut ui_items = Vec::new();
    let mut cached = Vec::new();
    let mut haystacks = Vec::new();

    for asset in scan_project_assets(project_dir) {
        let path_str = asset.path.to_string_lossy().to_string();
        let size_str = format!("{:.1} KB", asset.size_bytes as f64 / 1024.0);

        ui_items.push(AssetItem {
            display_name: asset.display_name.into(),
            kind_name: asset.kind_name.into(),
            icon: asset.icon.into(),
            file_path: path_str.into(),
            size_str: size_str.into(),
            kind_id: i32::from(asset.kind),
            is_modified: asset.is_modified,
        });

        cached.push(CachedAsset {
            path: asset.path,
            kind: asset.kind,
        });

        haystacks.push(asset.search_token);
    }

    (ui_items, cached, haystacks)
}

pub fn run_gui() -> Result<(), slint::PlatformError> {
    let ui = AppWindow::new()?;

    // Load the UI catalog once. Slint asks for strings via the `tr` callback;
    // i18n/en.po is the single source of truth for GUI text and icons.
    let catalog = std::sync::Arc::new(i18n::Catalog::load(Path::new("i18n/en.po")));
    let tr_catalog = catalog.clone();
    ui.on_tr(move |msgid| tr_catalog.tr(msgid.as_str()).into());

    let ui_weak = ui.as_weak();
    let app_state = Arc::new(Mutex::new(AppState::new()));

    let (log_tx, log_rx) = mpsc::channel::<String>();
    let logger = UiLogger::new(log_tx);

    let ui_log_handle = ui_weak.clone();
    thread::spawn(move || {
        let mut logs = VecDeque::with_capacity(300);
        while let Ok(msg) = log_rx.recv() {
            logs.push_back(msg);
            while let Ok(m) = log_rx.try_recv() {
                logs.push_back(m);
            }
            while logs.len() > 250 {
                logs.pop_front();
            }

            let combined = logs.iter().cloned().collect::<String>();
            let ui_h = ui_log_handle.clone();
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(ui) = ui_h.upgrade() {
                    ui.set_log_text(combined.into());
                }
            });
        }
    });

    let (worker_tx, worker_rx) = mpsc::channel::<WorkerCommand>();
    let worker = BackgroundWorker::new(ui_weak.clone(), logger.clone(), app_state.clone());
    thread::spawn(move || worker.run(worker_rx));

    let filter_tx = worker_tx.clone();
    static FILTER_GEN: AtomicU64 = AtomicU64::new(0);

    ui.on_filter_changed(move |query| {
        let generation_id = FILTER_GEN.fetch_add(1, Ordering::Relaxed) + 1;
        let _ = filter_tx.send(WorkerCommand::System(SystemCmd::FilterAssets {
            query: query.to_string(),
            generation: generation_id,
        }));
    });

    ui.on_browse_file(|| {
        rfd::FileDialog::new()
            .pick_file()
            .map(|p| slint::SharedString::from(p.to_string_lossy().into_owned()))
            .unwrap_or_default()
    });
    ui.on_browse_folder(|| {
        rfd::FileDialog::new()
            .pick_folder()
            .map(|p| slint::SharedString::from(p.to_string_lossy().into_owned()))
            .unwrap_or_default()
    });
    ui.on_save_file(|| {
        rfd::FileDialog::new()
            .save_file()
            .map(|p| slint::SharedString::from(p.to_string_lossy().into_owned()))
            .unwrap_or_default()
    });

    archive::register(&ui, worker_tx.clone(), logger.clone());
    textures::register(&ui, worker_tx.clone(), logger.clone());
    assets::register(&ui, worker_tx, logger, app_state);

    ui.run()
}
