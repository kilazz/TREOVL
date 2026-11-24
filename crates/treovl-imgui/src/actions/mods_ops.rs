//! Domain-specific GUI action handlers.
use super::*;
use treovl_core::engine::mods::ModManager;

impl App {
    pub(crate) fn create_patch(&mut self) {
        let Some(base) = crate::dialogs::pick_folder() else {
            return;
        };
        let Some(mod_dir) = crate::dialogs::pick_folder() else {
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
    pub(crate) fn apply_patch(&mut self) {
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
    pub(crate) fn apply_mod(&mut self, id: String) {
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
    pub(crate) fn apply_profile(&mut self) {
        let Some(dir) = self.project_dir.clone() else {
            self.log("[!] No project loaded");
            return;
        };
        let profile = ModManager::load_profile(&dir);
        let mods_dir = dir.join("mods");
        match ModManager::new(mods_dir).apply_profile(&dir, &profile) {
            Ok(_) => {
                self.log(format!(
                    "[+] Applied mod profile ({} mods)",
                    profile.mods.len()
                ));
                self.refresh_after_edit();
            }
            Err(e) => self.log(format!("[!] Apply profile failed: {e}")),
        }
    }
    pub(crate) fn revert_mod(&mut self, id: String) {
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
    pub(crate) fn package_mod(&mut self) {
        let Some(mod_dir) = crate::dialogs::pick_folder() else {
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
    pub(crate) fn install_mod_package(&mut self) {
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
}
