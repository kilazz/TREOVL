use std::path::PathBuf;
use std::sync::mpsc::Sender;

use crate::AppWindow;
use crate::gui::commands::{ArchiveCmd, ModCmd, WorkerCommand};
use treovl_core::utils::logger::UiLogger;

pub fn register(ui: &AppWindow, tx: Sender<WorkerCommand>, logger: UiLogger) {
    let tx_new = tx.clone();
    ui.on_new_project(move |dir_str, name_str| {
        let _ = tx_new.send(WorkerCommand::Archive(ArchiveCmd::NewProject {
            dir: PathBuf::from(dir_str.as_str()),
            name: name_str.to_string(),
        }));
    });

    let tx_add_leaf = tx.clone();
    ui.on_add_leaf(move |proj_str, bin_str, parent_str| {
        let _ = tx_add_leaf.send(WorkerCommand::Archive(ArchiveCmd::AddLeaf {
            proj_dir: PathBuf::from(proj_str.as_str()),
            bin_file: PathBuf::from(bin_str.as_str()),
            parent: parent_str.to_string(),
        }));
    });

    let tx_add_cont = tx.clone();
    ui.on_add_container(move |proj_str, parent_str| {
        let _ = tx_add_cont.send(WorkerCommand::Archive(ArchiveCmd::AddContainer {
            proj_dir: PathBuf::from(proj_str.as_str()),
            parent: parent_str.to_string(),
        }));
    });

    let tx_unpack = tx.clone();
    ui.on_unpack_prp(move |src_str, dst_str| {
        let _ = tx_unpack.send(WorkerCommand::Archive(ArchiveCmd::Unpack {
            src: PathBuf::from(src_str.as_str()),
            dst: PathBuf::from(dst_str.as_str()),
        }));
    });

    let tx_unpack_all = tx.clone();
    ui.on_unpack_all_prp(move |src_str, dst_str| {
        let _ = tx_unpack_all.send(WorkerCommand::Archive(ArchiveCmd::UnpackAll {
            src_dir: PathBuf::from(src_str.as_str()),
            dst_dir: PathBuf::from(dst_str.as_str()),
        }));
    });

    let tx_load = tx.clone();
    ui.on_load_project(move |proj_str| {
        let _ = tx_load.send(WorkerCommand::Archive(ArchiveCmd::Load {
            proj_dir: PathBuf::from(proj_str.as_str()),
        }));
    });

    let tx_clean = tx.clone();
    ui.on_clean_rebuild(move |proj_str| {
        let _ = tx_clean.send(WorkerCommand::Archive(ArchiveCmd::CleanRebuild {
            proj_dir: PathBuf::from(proj_str.as_str()),
        }));
    });

    let tx_pack = tx.clone();
    ui.on_pack_prp(move |proj_str| {
        let _ = tx_pack.send(WorkerCommand::Archive(ArchiveCmd::Pack {
            proj_dir: PathBuf::from(proj_str.as_str()),
        }));
    });

    let tx_create_patch = tx.clone();
    ui.on_create_patch(move |base_str, mod_str, out_str| {
        let _ = tx_create_patch.send(WorkerCommand::Archive(ArchiveCmd::CreatePatch {
            base_dir: PathBuf::from(base_str.as_str()),
            mod_dir: PathBuf::from(mod_str.as_str()),
            out_file: PathBuf::from(out_str.as_str()),
        }));
    });

    let tx_apply_patch = tx.clone();
    ui.on_apply_patch(move |target_str, patch_str| {
        let _ = tx_apply_patch.send(WorkerCommand::Archive(ArchiveCmd::ApplyPatch {
            target_dir: PathBuf::from(target_str.as_str()),
            patch_file: PathBuf::from(patch_str.as_str()),
        }));
    });

    let tx_gen_facefx = tx.clone();
    ui.on_generate_facefx_dumps(move |proj_str| {
        let _ = tx_gen_facefx.send(WorkerCommand::Archive(ArchiveCmd::GenerateFaceFxDumps {
            project_dir: PathBuf::from(proj_str.as_str()),
        }));
    });

    let tx_apply_mod = tx.clone();
    ui.on_apply_mod(move |mods_str, proj_str, mod_id| {
        let _ = tx_apply_mod.send(WorkerCommand::Mod(ModCmd::ApplyMod {
            mods_dir: PathBuf::from(mods_str.as_str()),
            project_dir: PathBuf::from(proj_str.as_str()),
            mod_id: mod_id.to_string(),
        }));
    });

    let tx_revert_mod = tx.clone();
    ui.on_revert_mod(move |mods_str, proj_str, mod_id| {
        let _ = tx_revert_mod.send(WorkerCommand::Mod(ModCmd::RevertMod {
            mods_dir: PathBuf::from(mods_str.as_str()),
            project_dir: PathBuf::from(proj_str.as_str()),
            mod_id: mod_id.to_string(),
        }));
    });

    let tx_package_mod = tx.clone();
    ui.on_package_mod(move |mod_str, out_str| {
        let _ = tx_package_mod.send(WorkerCommand::Mod(ModCmd::PackageMod {
            mod_dir: PathBuf::from(mod_str.as_str()),
            out_file: PathBuf::from(out_str.as_str()),
        }));
    });

    let tx_install_pkg = tx.clone();
    ui.on_install_mod_package(move |proj_str, archive_str| {
        let _ = tx_install_pkg.send(WorkerCommand::Mod(ModCmd::InstallModPackage {
            project_dir: PathBuf::from(proj_str.as_str()),
            archive: PathBuf::from(archive_str.as_str()),
        }));
    });

    let tx_apply_profile = tx.clone();
    ui.on_apply_mod_profile(move |mods_str, proj_str, profile_str| {
        let _ = tx_apply_profile.send(WorkerCommand::Mod(ModCmd::ApplyModProfile {
            mods_dir: PathBuf::from(mods_str.as_str()),
            project_dir: PathBuf::from(proj_str.as_str()),
            profile_file: PathBuf::from(profile_str.as_str()),
        }));
    });

    ui.on_open_assets_folder(move |proj_str| {
        let proj = PathBuf::from(proj_str.as_str());
        let target_dir = if proj.join("edit").exists() {
            proj.join("edit")
        } else {
            proj
        };

        #[cfg(target_os = "windows")]
        let _ = std::process::Command::new("explorer")
            .arg(&target_dir)
            .spawn();
        #[cfg(target_os = "macos")]
        let _ = std::process::Command::new("open").arg(&target_dir).spawn();
        #[cfg(target_os = "linux")]
        let _ = std::process::Command::new("xdg-open")
            .arg(&target_dir)
            .spawn();

        logger.log(&format!(
            "[*] Opened directory in system explorer: {:?}",
            target_dir
        ));
    });
}
