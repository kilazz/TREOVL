//! The standalone conversion tools that can be run without opening a project.

pub mod level;
pub mod media;
pub mod mesh;
pub mod packages;
pub mod script_map;

pub use level::*;
pub use media::*;
pub use mesh::*;
pub use packages::*;
pub use script_map::*;

use crate::AppWindow;
use crate::gui::worker::project_ops::{set_ui_error, set_ui_status};
use treovl_core::utils::logger::UiLogger;

/// Generic wrapper to handle direct asset operations, abstracting away the boilerplate
/// of error handling, logging, and UI status updates.
fn run_direct_action<T, F, S>(
    ui_handle: &slint::Weak<AppWindow>,
    logger: &UiLogger,
    action_desc: &str,
    success_status: &'static str,
    operation: F,
    on_success: S,
) where
    F: FnOnce() -> anyhow::Result<T>,
    S: FnOnce(T, &UiLogger),
{
    logger.log(&format!("[*] {}", action_desc));
    match operation() {
        Ok(res) => {
            on_success(res, logger);
            set_ui_status(ui_handle, success_status, false);
        }
        Err(e) => {
            logger.log(&format!("[!] Error ({}): {:#}", action_desc, e));
            set_ui_error(ui_handle, format!("Error: {}", e));
        }
    }
}
