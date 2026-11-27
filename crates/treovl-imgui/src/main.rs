//! TREOVL - Dear ImGui frontend.
//!
//! Reuses `treovl-core` for all domain logic (unpack/pack, scan, authoring).
mod actions;
mod dialogs;
mod i18n;
mod icons;
mod logs;
mod material_sphere;
mod png_decode;
mod runtime;
mod scene;
mod state;
mod theme;
mod ui;

use runtime::AppHandler;
use state::App;
use winit::event_loop::EventLoop;
fn main() {
    // Note: winit requires the event loop on the main thread on Windows.
    // The larger main-thread stack is set in build.rs via /STACK.
    let event_loop = EventLoop::new().expect("event loop");
    let mut handler = AppHandler { app: App::new() };
    event_loop.run_app(&mut handler).expect("run");
}
