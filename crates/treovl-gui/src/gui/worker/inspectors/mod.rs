//! Inspection of the assets in the detail pane.
//!
//! Every asset kind ends up in one of the inspectors below. The ones that simply show
//! the decoded payload share [`show_json`] / [`show_plain`], so adding a format is
//! usually a single line.

mod animation;
mod data;
mod entity;
mod media;
mod mesh;

use std::fs;
use std::path::Path;
use std::sync::Arc;

use parking_lot::Mutex;
use slint::{ModelRc, VecModel};

use crate::AppWindow;
use crate::gui::AppState;
use treovl_core::engine::assets::sniffer::AssetKind;
use treovl_core::utils::logger::UiLogger;
use treovl_render::WgpuRenderer;

pub struct InspectorContext<'a> {
    pub ui_handle: &'a slint::Weak<AppWindow>,
    pub state: &'a Arc<Mutex<AppState>>,
    pub logger: &'a UiLogger,
    pub gpu_renderer: &'a mut Option<WgpuRenderer>,
    pub filtered_index: i32,
    pub path: &'a Path,
    pub path_str: &'a str,
    pub bytes: &'a [u8],
}

/// Shows a decoded payload in the generic JSON editor.
fn show_json(ctx: &InspectorContext, kind: AssetKind, payload: String) {
    let ui_h = ctx.ui_handle.clone();
    let p_str = ctx.path_str.to_string();
    let filtered_index = ctx.filtered_index;
    let kind_id = kind.to_ui_kind_id();
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(ui) = ui_h.upgrade() {
            ui.set_selected_index(filtered_index);
            ui.set_active_file_path(p_str.into());
            ui.set_active_kind_id(kind_id);
            ui.set_mat_json_text(payload.into());
            ui.set_has_animations(false);
            ui.set_has_rigs(false);
        }
    });
}

/// Switches to an inspector that has no payload of its own.
fn show_plain(ctx: &InspectorContext, kind: AssetKind) {
    let ui_h = ctx.ui_handle.clone();
    let p_str = ctx.path_str.to_string();
    let filtered_index = ctx.filtered_index;
    let kind_id = kind.to_ui_kind_id();
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(ui) = ui_h.upgrade() {
            ui.set_selected_index(filtered_index);
            ui.set_active_file_path(p_str.into());
            ui.set_active_kind_id(kind_id);
            ui.set_has_animations(false);
            ui.set_has_rigs(false);
        }
    });
}

pub fn handle_select_asset(
    ui_handle: &slint::Weak<AppWindow>,
    state: &Arc<Mutex<AppState>>,
    logger: &UiLogger,
    gpu_renderer: &mut Option<WgpuRenderer>,
    filtered_index: i32,
    path: &Path,
    kind: AssetKind,
) {
    let bytes = fs::read(path).unwrap_or_default();
    let path_str = path.to_string_lossy().to_string();

    if kind != AssetKind::Mesh && kind != AssetKind::Object && kind != AssetKind::Character {
        let mut st = state.lock();
        st.selection.active_mesh = None;
    }

    // Resolve and populate interactive Asset Links from dependency graph
    let links: Vec<crate::AssetLinkItem> = {
        let mut st = state.lock();
        if st.project.dependency_graph.is_none()
            && let Some(ref proj) = st.project.current_proj_dir
        {
            let graph_path = proj.join("assets").join("dependency_graph.json");
            if graph_path.exists()
                && let Ok(content) = fs::read_to_string(&graph_path)
                && let Ok(g) = serde_json::from_str(&content)
            {
                st.project.dependency_graph = Some(g);
            }
        }

        if let Some(ref graph) = st.project.dependency_graph {
            let stem = path.file_stem().unwrap_or_default().to_string_lossy();
            graph
                .find_links_for_asset(&stem)
                .into_iter()
                .map(|l| crate::AssetLinkItem {
                    label: l.label.into(),
                    target_name: l.target_name.into(),
                    category: l.category.into(),
                    icon: l.icon.into(),
                })
                .collect()
        } else {
            Vec::new()
        }
    };

    let ui_links = ui_handle.clone();
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(ui) = ui_links.upgrade() {
            ui.set_active_asset_links(ModelRc::from(std::rc::Rc::new(VecModel::from(links))));
        }
    });

    let mut ctx = InspectorContext {
        ui_handle,
        state,
        logger,
        gpu_renderer,
        filtered_index,
        path,
        path_str: &path_str,
        bytes: &bytes,
    };

    match kind {
        AssetKind::Texture => media::inspect_texture(&ctx),
        AssetKind::Audio => media::inspect_audio(&ctx),
        AssetKind::Mesh => mesh::inspect_mesh(&mut ctx),
        AssetKind::Object | AssetKind::Character => {
            entity::inspect_object_or_character(&mut ctx, kind)
        }
        AssetKind::Attachment => entity::inspect_attachment(&ctx),
        AssetKind::Animation => animation::inspect_animation(&ctx),
        _ => data::inspect_data(&ctx, kind),
    }
}
