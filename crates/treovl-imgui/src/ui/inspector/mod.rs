//! Inspector: texture preview, 3D Object Entity Editor, generic properties.
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use dear_imgui_rs::Ui;

use super::*;
mod entity;
mod texture;

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_inspector(
    ui: &Ui,
    resources: &[ResourceEntry],
    selected: Option<usize>,
    project: Option<&PathBuf>,
    on_load_mesh: &dyn Fn(),
    scene: Option<&scene::SceneRenderer>,
    vp: &mut ViewportSettings,
    actions: &Rc<RefCell<Vec<GuiAction>>>,
    tex_preview: &mut TexturePreview,
    mesh_stats: &mut MeshStatsCache,
    rig_cache: &mut RigCache,
    facefx_cache: &mut FaceFxCache,
    character_index: &treovl_core::engine::project::CharacterIndex,
    selected_character: &mut Option<usize>,
    entities: &[SceneEntity],
    active_entity: Option<usize>,
    catalog: &i18n::Catalog,
) {
    let _ = (entities, active_entity); // Outliner is drawn in the Properties panel header.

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
        texture::draw_texture_inspector(ui, r, actions, tex_preview);
        return;
    }

    // 3D Object Entity Editor panels.
    if kind.contains("mesh") {
        entity::draw_object_editor(
            ui,
            r,
            resources,
            project,
            vp,
            actions,
            catalog,
            mesh_stats,
            rig_cache,
            facefx_cache,
            character_index,
            selected_character,
            scene,
        );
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

