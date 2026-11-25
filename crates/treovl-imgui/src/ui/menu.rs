//! Main menu bar.
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use dear_imgui_rs::Ui;

use super::*;
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_menu_bar(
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
    vp: &mut ViewportSettings,
    left_panel_visible: &mut bool,
    right_panel_visible: &mut bool,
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
        if let Some(menu) = ui.begin_menu("Layout") {
            if ui.menu_item("Docks") {
                vp.flags.docks = !vp.flags.docks;
            }
            if ui.menu_item("Left Panel") {
                *left_panel_visible = !*left_panel_visible;
            }
            if ui.menu_item("Right Panel") {
                *right_panel_visible = !*right_panel_visible;
            }
            ui.separator();
            if ui.menu_item("Show Grid") {
                vp.flags.show_grid = !vp.flags.show_grid;
            }
            if ui.menu_item("Show Axes") {
                vp.flags.show_axes = !vp.flags.show_axes;
            }
            if ui.menu_item("Show Gizmo") {
                vp.flags.show_gizmos = !vp.flags.show_gizmos;
            }
            if ui.menu_item("Show Stats") {
                vp.flags.show_stats = !vp.flags.show_stats;
            }
            ui.separator();
            if ui.menu_item("Preset: CE") {
                vp.flags.docks = true;
                vp.flags.show_grid = true;
                vp.flags.show_axes = true;
                vp.flags.show_gizmos = true;
                vp.flags.show_stats = false;
                *left_panel_visible = false;
                *right_panel_visible = false;
            }
            if ui.menu_item("Preset: Studio") {
                vp.flags.docks = false;
                vp.flags.show_grid = true;
                vp.flags.show_axes = true;
                vp.flags.show_gizmos = true;
                vp.flags.show_stats = true;
                *left_panel_visible = true;
                *right_panel_visible = true;
            }
            if ui.menu_item("Preset: Minimal") {
                vp.flags.docks = false;
                vp.flags.show_grid = false;
                vp.flags.show_axes = false;
                vp.flags.show_gizmos = false;
                vp.flags.show_stats = false;
                *left_panel_visible = false;
                *right_panel_visible = false;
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
