//! Give the GUI main thread a larger stack.
//!
//! Level loading walks the whole-game asset index and decodes meshes; in debug
//! builds the default 1 MiB Windows stack is not enough. winit must stay on the
//! main thread, so the stack is widened in the PE header instead of moving the
//! event loop to a worker thread.

fn main() {
    #[cfg(windows)]
    println!("cargo:rustc-link-arg=/STACK:16777216");
}
