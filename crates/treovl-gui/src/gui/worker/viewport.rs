//! Execution of the viewport commands.

use slint::{ModelRc, VecModel};

use crate::gui::commands::ViewportCmd;
use crate::gui::worker::BackgroundWorker;
use crate::gui::worker::project_ops;
use crate::gui::worker::render;
use crate::gui::worker::stats;
use treovl_core::engine::assets::animation::map_rigs_by_name;
use treovl_core::engine::project;

/// The rig whose bones cover most of every composite submesh. A composite assembly has
/// body, cloth and face submeshes with different bone sets; only the character's master
/// skeleton reaches all of them, so it must be the shared skinning palette. Picking the
/// mesh-embedded rig (usually the cloth one) leaves most body/face bones unmapped.
fn best_composite_rig_index(preview: &crate::gui::ActiveMeshPreview) -> Option<usize> {
    let mut best: Option<(usize, usize)> = None;
    for (idx, rig) in preview.available_rigs.iter().enumerate() {
        let mapped: usize = preview
            .submeshes
            .iter()
            .map(|sm| map_rigs_by_name(&rig.bones, &sm.bones).matched)
            .sum();
        match best {
            Some((_, m)) if mapped > m => best = Some((idx, mapped)),
            None => best = Some((idx, mapped)),
            _ => {}
        }
    }
    best.map(|(i, _)| i)
}
// ============================================================================
// COMMAND EXECUTION
// ============================================================================

impl ViewportCmd {
    pub(crate) fn execute(self, worker: &mut BackgroundWorker) {
        match self {
            ViewportCmd::RotateMesh {
                delta_yaw,
                delta_pitch,
            } => worker.rotate_mesh(delta_yaw, delta_pitch),
            ViewportCmd::ZoomMesh { delta_zoom } => worker.zoom_mesh(delta_zoom),
            ViewportCmd::SetFov { fov_degrees } => worker.set_fov(fov_degrees),
            ViewportCmd::SetLighting { mode } => worker.set_lighting(mode),
            ViewportCmd::SetUpAxis { mode } => worker.set_up_axis(mode),
            ViewportCmd::SetInteracting { is_active } => worker.set_interacting(is_active),
            ViewportCmd::ResetCamera => worker.reset_camera(),
            ViewportCmd::ToggleCompositeView => worker.toggle_composite_view(),
            ViewportCmd::ToggleSkinning => worker.toggle_skinning(),
            ViewportCmd::ToggleRootMotion => worker.toggle_root_motion(),
            ViewportCmd::ToggleMeshVis => worker.toggle_mesh_vis(),
            ViewportCmd::ToggleSkeletonVis => worker.toggle_skeleton_vis(),
            ViewportCmd::ToggleXRay => worker.toggle_xray(),
            ViewportCmd::ToggleBoneNames => worker.toggle_bone_names(),
            ViewportCmd::ToggleWireframe => worker.toggle_wireframe(),
            ViewportCmd::ToggleGrid => worker.toggle_grid(),
            ViewportCmd::ToggleSkinDebug => worker.toggle_skin_debug(),
            ViewportCmd::ToggleSmoothWeights => worker.toggle_smooth_weights(),
            ViewportCmd::ToggleDeformClusters => worker.toggle_deform_clusters(),
            ViewportCmd::SetSkinDebugBone { slot } => worker.set_skin_debug_bone(slot),
            ViewportCmd::ToggleSurfaceWire => worker.toggle_surface_wire(),
            ViewportCmd::SetWireOpacity { value } => worker.set_wire_opacity(value),
            ViewportCmd::SelectRig { rig_index } => worker.select_rig(rig_index),
            ViewportCmd::SelectAnimation { clip_index } => worker.select_animation(clip_index),
            ViewportCmd::SelectFaceFxAnimation { clip_index } => {
                worker.select_facefx_animation(clip_index)
            }
            ViewportCmd::ToggleFaceFxWithBody => worker.toggle_facefx_with_body(),
            ViewportCmd::GenerateFaceFxDumps => {
                let proj_dir = worker.state.lock().project.current_proj_dir.clone();
                if let Some(proj_dir) = proj_dir {
                    project_ops::handle_generate_facefx_dumps(
                        &worker.ui_handle,
                        &worker.logger,
                        &proj_dir,
                    );
                }
            }
            ViewportCmd::SetAnimationTime { time_seconds } => {
                worker.set_animation_time(time_seconds)
            }
            ViewportCmd::TickAnimationPlayback { delta_seconds } => {
                worker.tick_animation_playback(delta_seconds)
            }
        }
    }
}

impl BackgroundWorker {
    fn rotate_mesh(&mut self, delta_yaw: f32, delta_pitch: f32) {
        {
            let mut st = self.state.lock();
            st.viewport.camera.yaw += delta_yaw;
            st.viewport.camera.pitch = (st.viewport.camera.pitch + delta_pitch).clamp(-1.45, 1.45);
        }
        self.render_active_preview();
    }

    fn zoom_mesh(&mut self, delta_zoom: f32) {
        let factor = if delta_zoom > 0.0 { 0.88 } else { 1.14 };
        self.state.lock().viewport.camera.zoom(factor);
        self.render_active_preview();
    }

    fn set_fov(&mut self, fov_degrees: f32) {
        self.state.lock().viewport.camera.fov_degrees = fov_degrees.clamp(20.0, 90.0);
        self.render_active_preview();
    }

    fn set_lighting(&mut self, mode: u32) {
        self.state.lock().viewport.camera.lighting_mode = mode;
        self.render_active_preview();
    }

    fn set_up_axis(&mut self, mode: u32) {
        self.state.lock().viewport.camera.up_axis = mode;
        self.render_active_preview();
    }

    fn set_interacting(&mut self, is_active: bool) {
        {
            let mut st = self.state.lock();
            if st.viewport.is_interacting == is_active {
                return;
            }
            st.viewport.is_interacting = is_active;
        }
        self.render_active_preview();
    }

    fn reset_camera(&mut self) {
        {
            let mut st = self.state.lock();
            st.viewport.camera.yaw = 0.785;
            st.viewport.camera.pitch = 0.35;
            st.viewport.camera.fov_degrees = 45.0;
        }
        self.render_active_preview();
    }

    fn toggle_composite_view(&mut self) {
        let (proj_dir, active_preview_opt) = {
            let st = self.state.lock();
            (
                st.project.current_proj_dir.clone(),
                st.selection.active_mesh.clone(),
            )
        };

        let Some(mut preview) = active_preview_opt else {
            return;
        };

        let stem = preview.composite_name.clone();
        let (composite_submeshes, has_composite) =
            project::build_composite_mesh_assembly(&stem, proj_dir.as_deref());

        if !has_composite || composite_submeshes.is_empty() {
            return;
        }

        preview.is_composite = !preview.is_composite;
        if preview.is_composite {
            preview.submeshes = composite_submeshes;
        } else {
            preview.submeshes.truncate(1);
        }

        let cam = render::center_camera_for_preview(&self.state, &preview);
        let is_comp_active = preview.is_composite;
        let stats_lines = stats::build_stats_lines(&preview.submeshes);
        let auto_rig = if is_comp_active {
            best_composite_rig_index(&preview)
        } else {
            None
        };

        {
            let mut st = self.state.lock();
            st.selection.active_mesh = Some(preview.clone());
        }

        // A composite needs the common master skeleton as its palette. Selecting it
        // also refreshes the clip list for that rig through the normal rig path.
        if let Some(idx) = auto_rig {
            self.select_rig(idx as i32);
        } else {
            render::evaluate_and_render_animated_frame(
                &self.ui_handle,
                &self.state,
                &mut self.gpu_renderer,
                &mut preview,
                &cam,
            );
        }

        let ui_h = self.ui_handle.clone();
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(ui) = ui_h.upgrade() {
                ui.set_is_composite_active(is_comp_active);
                ui.set_mesh_stats_lines(ModelRc::from(std::rc::Rc::new(VecModel::from(
                    stats_lines,
                ))));
            }
        });
    }

    fn toggle_skinning(&mut self) {
        let is_enabled = {
            let mut st = self.state.lock();
            st.viewport.is_skinning_enabled = !st.viewport.is_skinning_enabled;
            st.viewport.is_skinning_enabled
        };

        let ui_h = self.ui_handle.clone();
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(ui) = ui_h.upgrade() {
                ui.set_is_skinning_enabled(is_enabled);
            }
        });

        self.render_active_preview();
    }

    fn toggle_facefx_with_body(&mut self) {
        let enabled = {
            let mut st = self.state.lock();
            if let Some(ref mut preview) = st.selection.active_mesh {
                preview.play_facefx_with_body = !preview.play_facefx_with_body;
                // Turning the blend off returns to the body clip when one is selected;
                // a face-only session keeps its face clip.
                if !preview.play_facefx_with_body && preview.current_clip_index.is_some() {
                    preview.current_facefx_clip_index = None;
                }
                preview.play_facefx_with_body
            } else {
                false
            }
        };
        let ui_h = self.ui_handle.clone();
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(ui) = ui_h.upgrade() {
                ui.set_play_facefx_with_body(enabled);
            }
        });

        // Toggling the mode changes which clip drives the pose, so redraw immediately.
        self.render_active_preview();
    }

    fn toggle_root_motion(&mut self) {
        let is_enabled = {
            let mut st = self.state.lock();
            st.viewport.is_root_motion_enabled = !st.viewport.is_root_motion_enabled;
            st.viewport.is_root_motion_enabled
        };

        let ui_h = self.ui_handle.clone();
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(ui) = ui_h.upgrade() {
                ui.set_is_root_motion_enabled(is_enabled);
            }
        });

        self.render_active_preview();
    }

    fn toggle_mesh_vis(&mut self) {
        let val = {
            let mut st = self.state.lock();
            st.viewport.show_mesh = !st.viewport.show_mesh;
            st.viewport.show_mesh
        };
        self.push_toggle_to_ui(val, |ui, v| ui.set_show_mesh(v));
        self.render_active_preview();
    }

    fn toggle_skeleton_vis(&mut self) {
        let val = {
            let mut st = self.state.lock();
            st.viewport.show_skeleton = !st.viewport.show_skeleton;
            st.viewport.show_skeleton
        };
        self.push_toggle_to_ui(val, |ui, v| ui.set_show_skeleton(v));
        self.render_active_preview();
    }

    fn toggle_xray(&mut self) {
        let val = {
            let mut st = self.state.lock();
            st.viewport.show_xray = !st.viewport.show_xray;
            st.viewport.show_xray
        };
        self.push_toggle_to_ui(val, |ui, v| ui.set_show_xray(v));
        self.render_active_preview();
    }

    fn toggle_bone_names(&mut self) {
        let val = {
            let mut st = self.state.lock();
            st.viewport.show_bone_names = !st.viewport.show_bone_names;
            st.viewport.show_bone_names
        };
        self.push_toggle_to_ui(val, |ui, v| ui.set_show_bone_names(v));
        self.render_active_preview();
    }

    fn toggle_wireframe(&mut self) {
        let val = {
            let mut st = self.state.lock();
            st.viewport.show_wireframe = !st.viewport.show_wireframe;
            st.viewport.show_wireframe
        };
        self.push_toggle_to_ui(val, |ui, v| ui.set_show_wireframe(v));
        self.render_active_preview();
    }

    fn toggle_grid(&mut self) {
        let val = {
            let mut st = self.state.lock();
            st.viewport.show_grid = !st.viewport.show_grid;
            st.viewport.show_grid
        };
        self.push_toggle_to_ui(val, |ui, v| ui.set_show_grid(v));
        self.render_active_preview();
    }

    fn toggle_skin_debug(&mut self) {
        let val = {
            let mut st = self.state.lock();
            st.viewport.skin_debug = !st.viewport.skin_debug;
            st.viewport.skin_debug
        };
        self.push_toggle_to_ui(val, |ui, v| ui.set_skin_debug(v));
        self.render_active_preview();
    }

    fn toggle_deform_clusters(&mut self) {
        let val = {
            let mut st = self.state.lock();
            st.viewport.show_deform_clusters = !st.viewport.show_deform_clusters;
            st.viewport.show_deform_clusters
        };
        self.push_toggle_to_ui(val, |ui, v| ui.set_show_deform_clusters(v));
        self.render_active_preview();
    }

    fn toggle_smooth_weights(&mut self) {
        let val = {
            let mut st = self.state.lock();
            st.viewport.smooth_weights = !st.viewport.smooth_weights;
            st.viewport.smooth_weights
        };
        self.push_toggle_to_ui(val, |ui, v| ui.set_smooth_weights(v));
        self.render_active_preview();
    }

    fn set_skin_debug_bone(&mut self, slot: i32) {
        self.state.lock().viewport.skin_debug_bone =
            if slot < 0 { None } else { Some(slot as u32) };
        self.render_active_preview();
    }

    fn toggle_surface_wire(&mut self) {
        let val = {
            let mut st = self.state.lock();
            st.viewport.surface_wire = !st.viewport.surface_wire;
            st.viewport.surface_wire
        };
        self.push_toggle_to_ui(val, |ui, v| ui.set_surface_wire(v));
        self.render_active_preview();
    }

    fn set_wire_opacity(&mut self, value: f32) {
        self.state.lock().viewport.wire_opacity = value.clamp(0.0, 1.0);
        self.render_active_preview();
    }

    /// Pushes a boolean viewport toggle back to the UI thread.
    fn push_toggle_to_ui(&self, value: bool, apply: fn(&crate::AppWindow, bool)) {
        let ui_h = self.ui_handle.clone();
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(ui) = ui_h.upgrade() {
                apply(&ui, value);
            }
        });
    }

    fn select_rig(&mut self, rig_index: i32) {
        let (proj_dir, active_preview_opt) = {
            let st = self.state.lock();
            (
                st.project.current_proj_dir.clone(),
                st.selection.active_mesh.clone(),
            )
        };

        let Some(mut preview) = active_preview_opt else {
            return;
        };
        if (rig_index as usize) >= preview.available_rigs.len() {
            return;
        }

        let actual_idx = rig_index as usize;
        preview.current_rig_index = Some(actual_idx);
        let selected_rig = &preview.available_rigs[actual_idx];

        // The bones embedded in the mesh are NOT replaced here. They define the index
        // space the mesh's joint indices address; the selected rig is applied as the
        // animation rig and matched by bone name.

        let clips = project::discover_body_animations(
            &selected_rig.name,
            &selected_rig.source_file,
            proj_dir.as_deref(),
        );

        let mut anim_names: Vec<slint::SharedString> = vec!["0: [REST POSE / BIND POSE]".into()];
        for (i, c) in clips.iter().enumerate() {
            anim_names.push(format!("{}: {} ({:.2}s)", i + 1, c.name, c.duration_seconds).into());
        }

        preview.available_clips = clips;
        preview.current_clip_index = None;
        preview.current_time_seconds = 0.0;
        preview.is_playing = false;

        let cam = self.state.lock().viewport.camera;
        self.state.lock().selection.active_mesh = Some(preview.clone());

        render::evaluate_and_render_animated_frame(
            &self.ui_handle,
            &self.state,
            &mut self.gpu_renderer,
            &mut preview,
            &cam,
        );

        let ui_h = self.ui_handle.clone();
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(ui) = ui_h.upgrade() {
                ui.set_selected_rig_idx(rig_index);
                ui.set_has_animations(!anim_names.is_empty());
                ui.set_available_animations(ModelRc::from(std::rc::Rc::new(VecModel::from(
                    anim_names,
                ))));
                ui.set_selected_anim_idx(0);
                ui.set_anim_duration(0.0);
                ui.set_anim_current_time(0.0);
                ui.set_is_anim_playing(false);
            }
        });
    }

    fn select_animation(&mut self, clip_index: i32) {
        let mut changed = false;

        {
            let mut st = self.state.lock();
            if let Some(ref mut preview) = st.selection.active_mesh {
                if clip_index == 0 {
                    preview.current_clip_index = None;
                    preview.current_facefx_clip_index = None;
                    preview.current_time_seconds = 0.0;
                    changed = true;

                    let ui_h = self.ui_handle.clone();
                    let _ = slint::invoke_from_event_loop(move || {
                        if let Some(ui) = ui_h.upgrade() {
                            ui.set_anim_duration(0.0);
                            ui.set_anim_current_time(0.0);
                            ui.set_is_anim_playing(false);
                        }
                    });
                } else if clip_index > 0
                    && ((clip_index - 1) as usize) < preview.available_clips.len()
                {
                    let actual_clip_idx = (clip_index - 1) as usize;
                    preview.current_clip_index = Some(actual_clip_idx);
                    // With "FaceFX Together" on, keep the face clip so both play at once.
                    if !preview.play_facefx_with_body {
                        preview.current_facefx_clip_index = None;
                    }
                    preview.current_time_seconds = 0.0;
                    let duration = preview.available_clips[actual_clip_idx].duration_seconds;
                    changed = true;

                    let ui_h = self.ui_handle.clone();
                    let _ = slint::invoke_from_event_loop(move || {
                        if let Some(ui) = ui_h.upgrade() {
                            ui.set_anim_duration(duration);
                            ui.set_anim_current_time(0.0);
                        }
                    });
                }
            }
        }

        if changed {
            self.render_active_preview();
        }
    }

    fn select_facefx_animation(&mut self, clip_index: i32) {
        let mut changed = false;
        {
            let mut st = self.state.lock();
            if let Some(ref mut preview) = st.selection.active_mesh {
                if clip_index == 0 {
                    preview.current_facefx_clip_index = None;
                    preview.current_time_seconds = 0.0;
                    changed = true;
                    let ui_h = self.ui_handle.clone();
                    let _ = slint::invoke_from_event_loop(move || {
                        if let Some(ui) = ui_h.upgrade() {
                            ui.set_anim_duration(0.0);
                            ui.set_anim_current_time(0.0);
                            ui.set_is_anim_playing(false);
                        }
                    });
                } else if clip_index > 0
                    && ((clip_index - 1) as usize) < preview.available_facefx_clips.len()
                {
                    let actual_clip_idx = (clip_index - 1) as usize;
                    preview.current_facefx_clip_index = Some(actual_clip_idx);
                    // Auto-select the rig that actually contains this clip's
                    // bones. The mesh's embedded rig is usually a small subset
                    // and leaves most FaceFX tracks unmapped, which looks like
                    // a distorted face. Pick the candidate with the best name
                    // overlap (ties → the larger rig).
                    let track_names: std::collections::HashSet<&str> = preview
                        .available_facefx_clips[actual_clip_idx]
                        .bone_tracks
                        .iter()
                        .map(|t| t.bone_name.as_str())
                        .collect();
                    let best = preview
                        .available_rigs
                        .iter()
                        .enumerate()
                        .map(|(i, r)| {
                            let hits = r
                                .bones
                                .iter()
                                .filter(|b| track_names.contains(b.name.as_str()))
                                .count();
                            (i, hits, r.bones.len())
                        })
                        .max_by_key(|&(_, hits, count)| (hits, count));
                    if let Some((best_idx, hits, _)) = best
                        && hits > 0
                    {
                        preview.current_rig_index = Some(best_idx);
                        let ui_h = self.ui_handle.clone();
                        let _ = slint::invoke_from_event_loop(move || {
                            if let Some(ui) = ui_h.upgrade() {
                                ui.set_selected_rig_idx(best_idx as i32);
                            }
                        });
                    }
                    // With "FaceFX Together" on, keep the body clip so both play at once.
                    if !preview.play_facefx_with_body {
                        preview.current_clip_index = None;
                    }
                    preview.current_time_seconds = 0.0;
                    let duration = preview.available_facefx_clips[actual_clip_idx].duration_seconds;
                    changed = true;
                    let ui_h = self.ui_handle.clone();
                    let _ = slint::invoke_from_event_loop(move || {
                        if let Some(ui) = ui_h.upgrade() {
                            ui.set_anim_duration(duration);
                            ui.set_anim_current_time(0.0);
                        }
                    });
                }
            }
        }
        if changed {
            self.render_active_preview();
        }
    }

    fn set_animation_time(&mut self, time_seconds: f32) {
        {
            let mut st = self.state.lock();
            if let Some(ref mut preview) = st.selection.active_mesh {
                preview.current_time_seconds = time_seconds;
            }
        }
        self.render_active_preview();
    }

    fn tick_animation_playback(&mut self, delta_seconds: f32) {
        let mut time_ui = 0.0f32;
        let mut has_preview = false;

        {
            let mut st = self.state.lock();
            if let Some(ref mut preview) = st.selection.active_mesh {
                let duration = if let Some(c_idx) = preview.current_facefx_clip_index {
                    let face_dur = preview.available_facefx_clips[c_idx].duration_seconds;
                    let body_dur = if preview.play_facefx_with_body {
                        preview
                            .current_clip_index
                            .and_then(|i| preview.available_clips.get(i))
                            .map(|c| c.duration_seconds)
                            .unwrap_or(0.0)
                    } else {
                        0.0
                    };
                    face_dur.max(body_dur).max(0.01)
                } else if let Some(c_idx) = preview.current_clip_index {
                    preview.available_clips[c_idx].duration_seconds.max(0.01)
                } else {
                    0.0
                };
                if duration > 0.0 {
                    preview.current_time_seconds = (preview.current_time_seconds
                        + delta_seconds * preview.playback_speed)
                        % duration;
                    time_ui = preview.current_time_seconds;
                    has_preview = true;
                }
            }
        }

        let ui_h = self.ui_handle.clone();
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(ui) = ui_h.upgrade() {
                ui.set_anim_current_time(time_ui);
            }
        });

        if has_preview {
            self.render_active_preview();
        }
    }
}
