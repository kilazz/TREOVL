//! Runtime data-file overrides.
//!
//! Format tables are embedded with `include_str!` so the shipped binary is
//! self-contained. Setting `TREOVL_DATA_DIR` to a folder containing the same
//! filenames lets an operator replace them without rebuilding. Missing or
//! unreadable files silently fall back to the embedded copy.

use std::path::{Path, PathBuf};

/// Game installation used by optional integration tests.
///
/// `TREOVL_TEST_GAME` overrides the default path. Tests must call this and
/// return early when the directory is absent instead of silently using empty
/// data.
pub fn test_game_root() -> PathBuf {
    std::env::var("TREOVL_TEST_GAME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("E:/Games/SteamLibrary/steamapps/common/Overlord"))
}

/// Returns the JSON/text for `name`, preferring `TREOVL_DATA_DIR/<name>`.
pub fn load_data(name: &str, embedded: &str) -> String {
    if let Ok(dir) = std::env::var("TREOVL_DATA_DIR") {
        let path = Path::new(&dir).join(name);
        if let Ok(text) = std::fs::read_to_string(&path) {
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
