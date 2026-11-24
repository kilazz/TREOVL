//! TREOVL - Dear ImGui frontend.
//!
//! Reuses `treovl-core` for all domain logic (unpack/pack, scan, authoring).
mod actions;
mod dialogs;
mod i18n;
mod icons;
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
    let event_loop = EventLoop::new().expect("event loop");
    let mut handler = AppHandler { app: App::new() };
    event_loop.run_app(&mut handler).expect("run");
}
