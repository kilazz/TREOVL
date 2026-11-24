//! Domain-specific GUI action handlers.
use super::*;

impl App {
            pub(crate) fn generate_facefx_dumps(&mut self) {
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
}
