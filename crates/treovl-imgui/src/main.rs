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
    // Level loading walks the whole-game asset index and decodes meshes;
    // in debug builds that needs more than the default 1 MiB stack.
    // On Windows winit's event loop can run on a worker thread.
    let worker = std::thread::Builder::new()
        .name("treovl-gui".into())
        .stack_size(16 * 1024 * 1024)
        .spawn(run)
        .expect("spawn GUI thread");
    worker.join().expect("GUI thread panicked");
}

fn run() {
    let event_loop = EventLoop::new().expect("event loop");
    let mut handler = AppHandler { app: App::new() };
    event_loop.run_app(&mut handler).expect("run");
}
