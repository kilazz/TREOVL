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
) {
    if let Some(_bar) = ui.begin_main_menu_bar() {
        if let Some(menu) = ui.begin_menu(catalog.tr("menu.file")) {
            // New/open group, alphabetically inside it.
            if ui.menu_item(catalog.tr("menu.new_project")) {
                *show_new_project = true;
            }
            if ui.menu_item(catalog.tr("menu.open_assets_folder")) {
                actions.borrow_mut().push(GuiAction::OpenAssetsFolder);
            }
            if ui.menu_item("Open Level...")
                && let Some(path) = crate::dialogs::pick_file("Overlord Map", &["omp"])
            {
                actions.borrow_mut().push(GuiAction::LoadLevel { path });
            }
            if ui.menu_item(catalog.tr("menu.open_project")) {
                on_open();
            }
            ui.separator();
            // Write-back group.
            if ui.menu_item(catalog.tr("menu.clean_rebuild")) {
                actions.borrow_mut().push(GuiAction::CleanRebuild);
            }
            if ui.menu_item(catalog.tr("menu.pack")) {
                on_pack();
            }
            menu.end();
        }
        if let Some(menu) = ui.begin_menu(catalog.tr("menu.project")) {
            // Archive ingestion and indexing.
            if ui.menu_item(catalog.tr("menu.mass_unpack")) {
                actions.borrow_mut().push(GuiAction::MassUnpack);
            }
            if ui.menu_item("Scan Asset Library...")
                && let Some(root) = crate::dialogs::pick_folder()
            {
                actions
                    .borrow_mut()
                    .push(GuiAction::ScanAssetLibrary { root });
            }
            if ui.menu_item("Scan Game Packs...")
                && let Some(root) = crate::dialogs::pick_folder()
            {
                actions
                    .borrow_mut()
                    .push(GuiAction::ScanAssetPacks { root });
            }
            if ui.menu_item("Scan Unpacked Folder...")
                && let Some(root) = crate::dialogs::pick_folder()
            {
                actions
                    .borrow_mut()
                    .push(GuiAction::ScanUnpackedFolder { root });
            }
            if ui.menu_item(catalog.tr("menu.unpack")) {
                on_unpack();
            }
            ui.separator();
            // Authoring.
            if ui.menu_item(catalog.tr("menu.add_container")) {
                *show_authoring = true;
            }
            if ui.menu_item(catalog.tr("menu.add_leaf")) {
                *show_authoring = true;
            }
            menu.end();
        }
        if let Some(menu) = ui.begin_menu("Mods") {
            // Patch workflow.
            if ui.menu_item(catalog.tr("menu.apply_patch")) {
                actions.borrow_mut().push(GuiAction::ApplyPatch);
            }
            if ui.menu_item(catalog.tr("menu.create_patch")) {
                actions.borrow_mut().push(GuiAction::CreatePatch);
            }
            ui.separator();
            // Installed mods.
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
            // Distribution.
            if ui.menu_item(catalog.tr("menu.install_mod_package")) {
                actions.borrow_mut().push(GuiAction::InstallModPackage);
            }
            if ui.menu_item(catalog.tr("menu.package_mod")) {
                actions.borrow_mut().push(GuiAction::PackageMod);
            }
            menu.end();
        }
        if let Some(menu) = ui.begin_menu("Tools") {
            // Alphabetical: inspection first, generation, then destructive reset.
            if ui.menu_item(catalog.tr("menu.dump_tag_tree")) {
                actions.borrow_mut().push(GuiAction::DumpTagTree);
            }
            if ui.menu_item(catalog.tr("menu.generate_facefx_dumps")) {
                actions.borrow_mut().push(GuiAction::GenerateFaceFxDumps);
            }
            if ui.menu_item(catalog.tr("menu.reset_vanilla")) {
                actions.borrow_mut().push(GuiAction::ResetVanilla);
            }
            if ui.menu_item(catalog.tr("menu.validate_chunk")) {
                actions.borrow_mut().push(GuiAction::ValidateChunk);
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
