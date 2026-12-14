//! Runtime data-file overrides.
//!
//! Format tables are embedded with `include_str!` so the shipped binary is
//! self-contained. Setting `TREOVL_DATA_DIR` to a folder containing the same
//! filenames lets an operator replace them without rebuilding. Missing or
//! unreadable files silently fall back to the embedded copy. Each successful
//! override is reported once on stderr so a modified table is never silent.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Names already reported as overridden, so each table is announced once.
static OVERRIDDEN: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Game installation used by optional integration tests.
///
/// Resolution order: `TREOVL_TEST_GAME`, then a gitignored
/// `.treovl-test-game` file searched from the current directory upwards (so
/// every workspace crate finds the same workspace-root file), then an empty
/// path. Tests must return early when the resulting directory is absent
/// instead of silently using empty data. No machine-specific path is baked
/// into the binary.
pub fn test_game_root() -> PathBuf {
    if let Ok(path) = std::env::var("TREOVL_TEST_GAME") {
        return PathBuf::from(path);
    }
    let mut dir = std::env::current_dir().unwrap_or_default();
    loop {
        if let Ok(text) = std::fs::read_to_string(dir.join(".treovl-test-game")) {
            let path = text.trim();
            if !path.is_empty() {
                return PathBuf::from(path);
            }
        }
        if !dir.pop() {
            break;
        }
    }
    PathBuf::new()
}

/// Returns the JSON/text for `name`, preferring `TREOVL_DATA_DIR/<name>`.
pub fn load_data(name: &str, embedded: &str) -> String {
    if let Ok(dir) = std::env::var("TREOVL_DATA_DIR") {
        let path = Path::new(&dir).join(name);
        if let Ok(text) = std::fs::read_to_string(&path) {
            let mut seen = OVERRIDDEN.lock().unwrap_or_else(|p| p.into_inner());
            if !seen.iter().any(|entry| entry == name) {
                seen.push(name.to_string());
                drop(seen);
                eprintln!("[TREOVL] data override: {name} <- {}", path.display());
            }
            return text;
        }
    }
    embedded.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_fallback_for_unknown_name() {
        assert_eq!(
            load_data("treovl_no_such_override.json", "embedded"),
            "embedded"
        );
    }
}
