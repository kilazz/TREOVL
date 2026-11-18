use crate::gui::commands::ModCmd;
use crate::gui::worker::BackgroundWorker;
use treovl_core::engine::mods::ModManager;

impl ModCmd {
    pub(crate) fn execute(self, worker: &mut BackgroundWorker) {
        match self {
            ModCmd::ApplyMod {
                mods_dir,
                project_dir,
                mod_id,
            } => {
                let mm = ModManager::new(mods_dir);
                match mm.apply_mod(&project_dir, &mod_id) {
                    Ok(()) => worker.logger.log(&format!("[+] Applied mod {}", mod_id)),
                    Err(e) => worker.logger.log(&format!("[!] Apply mod failed: {}", e)),
                }
            }
            ModCmd::RevertMod {
                mods_dir,
                project_dir,
                mod_id,
            } => {
                let mm = ModManager::new(mods_dir);
                match mm.revert_mod(&project_dir, &mod_id) {
                    Ok(()) => worker.logger.log(&format!("[+] Reverted mod {}", mod_id)),
                    Err(e) => worker.logger.log(&format!("[!] Revert mod failed: {}", e)),
                }
            }
            ModCmd::PackageMod { mod_dir, out_file } => {
                let mods_dir = mod_dir.parent().unwrap_or(&mod_dir).to_path_buf();
                let mm = ModManager::new(mods_dir);
                let mod_id = mod_dir
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string();
                match mm.package_mod(&mod_dir, &out_file) {
                    Ok(()) => worker.logger.log(&format!(
                        "[+] Packaged mod {} to {}",
                        mod_id,
                        out_file.display()
                    )),
                    Err(e) => worker.logger.log(&format!("[!] Package mod failed: {}", e)),
                }
            }
            ModCmd::InstallModPackage {
                project_dir,
                archive,
            } => {
                let mm = ModManager::new(project_dir.join("mods"));
                match mm.install_mod_package(&project_dir, &archive) {
                    Ok(()) => worker
                        .logger
                        .log(&format!("[+] Installed mod package {}", archive.display())),
                    Err(e) => worker
                        .logger
                        .log(&format!("[!] Install mod package failed: {}", e)),
                }
            }
            ModCmd::ApplyModProfile {
                mods_dir,
                project_dir,
                profile_file,
            } => {
                let mm = ModManager::new(mods_dir);
                let profile = if let Ok(content) = std::fs::read_to_string(&profile_file) {
                    serde_json::from_str(&content).unwrap_or_default()
                } else {
                    ModManager::load_profile(&project_dir)
                };
                match mm.apply_profile(&project_dir, &profile) {
                    Ok(()) => worker.logger.log("[+] Applied mod profile"),
                    Err(e) => worker
                        .logger
                        .log(&format!("[!] Apply profile failed: {}", e)),
                }
            }
        }
    }
}
