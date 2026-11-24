//! Thin wrappers around native file dialogs.
//! All dialogs are opened from the main thread before an ImGui frame starts.
use std::path::PathBuf;

pub(crate) fn pick_folder() -> Option<PathBuf> {
    rfd::FileDialog::new().pick_folder()
}

pub(crate) fn pick_file(name: &str, exts: &[&str]) -> Option<PathBuf> {
    rfd::FileDialog::new().add_filter(name, exts).pick_file()
}

pub(crate) fn pick_file_in(
    dir: Option<&std::path::Path>,
    name: &str,
    exts: &[&str],
) -> Option<PathBuf> {
    let mut d = rfd::FileDialog::new();
    if let Some(dir) = dir {
        d = d.set_directory(dir);
    }
    d.add_filter(name, exts).pick_file()
}

pub(crate) fn save_file(name: &str, ext: &str) -> Option<PathBuf> {
    rfd::FileDialog::new()
        .set_file_name(name)
        .add_filter(ext, &[ext])
        .save_file()
}
