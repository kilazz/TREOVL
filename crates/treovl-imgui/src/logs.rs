//! Log files written next to the executable.

use std::path::PathBuf;

/// Directory containing the running executable.
pub(crate) fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(|dir| dir.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Append a line to `<exe_dir>/<name>`, creating it if needed.
pub(crate) fn append(name: &str, text: &str) {
    let path = exe_dir().join(name);
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
    {
        use std::io::Write;
        let seconds = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let _ = writeln!(file, "{seconds} {text}");
        let _ = file.flush();
    }
}

/// Log file for OMP level loading.
pub(crate) fn level_log_file() -> PathBuf {
    exe_dir().join("treovl_level_load.log")
}

/// Log file for mass unpacking.
pub(crate) fn mass_unpack_log_file() -> PathBuf {
    exe_dir().join("treovl_mass_unpack.log")
}

/// Log file for general application messages.
pub(crate) fn app_log_file() -> PathBuf {
    exe_dir().join("treovl_app.log")
}
