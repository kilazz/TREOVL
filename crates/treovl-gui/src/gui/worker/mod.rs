pub mod archive;
pub mod asset;
pub mod direct;
pub mod direct_tools;
pub mod inspectors;
pub mod mods;
pub mod native;
pub mod project_ops;
pub mod render;
pub mod stats;
pub mod system;
pub mod viewport;

pub use treovl_core::engine::project::ResolvedTexture;

use parking_lot::Mutex;
use std::sync::{Arc, mpsc::Receiver};

use crate::AppWindow;
use crate::gui::AppState;
use crate::gui::commands::{ViewportCmd, WorkerCommand};
use treovl_core::utils::logger::UiLogger;
use treovl_render::WgpuRenderer;

pub struct BackgroundWorker {
    ui_handle: slint::Weak<AppWindow>,
    logger: UiLogger,
    state: Arc<Mutex<AppState>>,
    gpu_renderer: Option<WgpuRenderer>,
    pub(crate) native_tree: Vec<crate::TreeRow>,
    pub(crate) native_tree_all: Vec<crate::TreeRow>,
    pub(crate) native_leaf: Option<treovl_core::engine::container::native_edit::NativeLeaf>,
}

impl BackgroundWorker {
    pub fn new(
        ui_handle: slint::Weak<AppWindow>,
        logger: UiLogger,
        state: Arc<Mutex<AppState>>,
    ) -> Self {
        let gpu_renderer = match WgpuRenderer::new() {
            Ok(renderer) => {
                logger.log("[+] 3D Graphics: WGPU hardware renderer initialized successfully.");
                Some(renderer)
            }
            Err(e) => {
                logger.log(&format!(
                    "[!] Warning: 3D hardware graphics initialization failed: {}. 3D Viewport is disabled.",
                    e
                ));
                None
            }
        };

        Self {
            ui_handle,
            logger,
            state,
            gpu_renderer,
            native_tree: Vec::new(),
            native_tree_all: Vec::new(),
            native_leaf: None,
        }
    }

    pub fn run(mut self, rx: Receiver<WorkerCommand>) {
        while let Ok(cmd) = rx.recv() {
            let (cmd, deferred) = coalesce_viewport_command(cmd, &rx);
            self.handle_command(cmd);
            for cmd in deferred {
                self.handle_command(cmd);
            }
        }
    }

    pub fn handle_command(&mut self, cmd: WorkerCommand) {
        match cmd {
            WorkerCommand::System(c) => c.execute(self),
            WorkerCommand::Archive(c) => c.execute(self),
            WorkerCommand::Mod(c) => c.execute(self),
            WorkerCommand::Viewport(c) => c.execute(self),
            WorkerCommand::Asset(c) => c.execute(self),
            WorkerCommand::DirectTool(c) => c.execute(self),
            WorkerCommand::Native(c) => c.execute(self),
        }
    }

    /// Re-renders the active preview with the current camera and state.
    ///
    /// Almost every viewport command ends in a re-render, so this keeps the
    /// "clone the preview, hand it to the renderer" dance in one place.
    pub(crate) fn render_active_preview(&mut self) {
        let (preview_opt, cam) = {
            let st = self.state.lock();
            (st.selection.active_mesh.clone(), st.viewport.camera)
        };

        if let Some(mut preview) = preview_opt {
            render::evaluate_and_render_animated_frame(
                &self.ui_handle,
                &self.state,
                &mut self.gpu_renderer,
                &mut preview,
                &cam,
            );
        }
    }
}

/// Merges the high frequency viewport commands so that a mouse drag does not queue up
/// hundreds of intermediate frames.
///
/// Returns the merged command plus the commands that were pulled off the queue in the
/// process and still have to be executed.
fn coalesce_viewport_command(
    cmd: WorkerCommand,
    rx: &Receiver<WorkerCommand>,
) -> (WorkerCommand, Vec<WorkerCommand>) {
    let mut deferred = Vec::new();

    let cmd = match cmd {
        WorkerCommand::Viewport(ViewportCmd::RotateMesh {
            delta_yaw,
            delta_pitch,
        }) => {
            let (mut yaw, mut pitch) = (delta_yaw, delta_pitch);
            while let Ok(next) = rx.try_recv() {
                match next {
                    WorkerCommand::Viewport(ViewportCmd::RotateMesh {
                        delta_yaw: dy,
                        delta_pitch: dp,
                    }) => {
                        yaw += dy;
                        pitch += dp;
                    }
                    other => {
                        deferred.push(other);
                        break;
                    }
                }
            }
            WorkerCommand::Viewport(ViewportCmd::RotateMesh {
                delta_yaw: yaw,
                delta_pitch: pitch,
            })
        }

        WorkerCommand::Viewport(ViewportCmd::ZoomMesh { delta_zoom }) => {
            let mut zoom = delta_zoom;
            while let Ok(next) = rx.try_recv() {
                match next {
                    WorkerCommand::Viewport(ViewportCmd::ZoomMesh { delta_zoom: dz }) => zoom += dz,
                    other => {
                        deferred.push(other);
                        break;
                    }
                }
            }
            WorkerCommand::Viewport(ViewportCmd::ZoomMesh { delta_zoom: zoom })
        }

        WorkerCommand::Viewport(ViewportCmd::SetAnimationTime { time_seconds }) => {
            let mut time = time_seconds;
            while let Ok(next) = rx.try_recv() {
                match next {
                    WorkerCommand::Viewport(ViewportCmd::SetAnimationTime { time_seconds: t }) => {
                        time = t
                    }
                    other => {
                        deferred.push(other);
                        break;
                    }
                }
            }
            WorkerCommand::Viewport(ViewportCmd::SetAnimationTime { time_seconds: time })
        }

        WorkerCommand::Viewport(ViewportCmd::TickAnimationPlayback { delta_seconds }) => {
            let mut delta = delta_seconds;
            while let Ok(next) = rx.try_recv() {
                match next {
                    WorkerCommand::Viewport(ViewportCmd::TickAnimationPlayback {
                        delta_seconds: dt,
                    }) => delta += dt,
                    other => {
                        deferred.push(other);
                        break;
                    }
                }
            }
            WorkerCommand::Viewport(ViewportCmd::TickAnimationPlayback {
                delta_seconds: delta,
            })
        }

        other => other,
    };

    (cmd, deferred)
}
