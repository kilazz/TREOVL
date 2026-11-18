use slint::{ModelRc, VecModel};
use treovl_core::engine::assets::sniffer::AssetKind;

use super::InspectorContext;
use crate::gui::ActiveMeshPreview;
use crate::gui::worker::render;
use crate::gui::worker::stats;
use treovl_core::engine::assets::animation::{
    ObjectBone, SkeletonDiagnostics, run_deep_skeleton_diagnostics,
};
use treovl_core::engine::project;
pub(super) fn inspect_mesh(ctx: &mut InspectorContext) {
    let (proj_dir, display_name) = {
        let st = ctx.state.lock();
        let dname = st
            .project
            .all_ui_items
            .get(ctx.filtered_index as usize)
            .map(|it| it.display_name.to_string())
            .unwrap_or_default();
        (st.project.current_proj_dir.clone(), dname)
    };

    let stem = ctx.path.file_stem().unwrap_or_default().to_string_lossy();
    if let Some(submesh) =
        project::load_mesh_with_smart_texture(ctx.bytes, &stem, proj_dir.as_deref())
    {
        let (_, has_composite) = project::build_composite_mesh_assembly(&stem, proj_dir.as_deref());

        // Discover all project rigs (embedded mesh rig, objects/*.json, and chunks/*.bin)
        let mut discovered_rigs =
            project::discover_all_project_rigs(&submesh.bones, proj_dir.as_deref());
        let has_rigs = !discovered_rigs.is_empty();

        // A rig that does not even overlap the mesh is not the rig the mesh was
        // authored against, so order the rigs by how well they fit. The best match
        // comes first because it is the one that gets selected by default.
        let mesh_bounds = project::mesh_bounds(&submesh.rest_positions);
        if let Some(bounds) = mesh_bounds {
            discovered_rigs.sort_by_key(|r| project::rig_fit(&r.bones, bounds));
        }

        // NOTE: the bones embedded in the mesh are deliberately left untouched. They
        // define the index space the mesh's joint indices address, so overwriting them
        // with a different rig is what used to tear the mesh apart. Picking a rig is
        // handled by the animation rig, which is matched by bone name.
        let selected_rig_bones: Vec<ObjectBone> = discovered_rigs
            .first()
            .map(|r| r.bones.clone())
            .unwrap_or_default();
        let mesh_bones: Vec<ObjectBone> = if submesh.bones.is_empty() {
            selected_rig_bones.clone()
        } else {
            submesh.bones.clone()
        };

        let mut rig_names: Vec<slint::SharedString> = Vec::new();
        for (i, r) in discovered_rigs.iter().enumerate() {
            let marker = match mesh_bounds {
                Some(bounds) => match project::rig_fit(&r.bones, bounds) {
                    project::RigFit::Contains => "",
                    project::RigFit::Overlaps => "  [partial fit]",
                    project::RigFit::Disjoint => "  [no overlap with mesh]",
                },
                None => "",
            };
            rig_names.push(format!("{}: {}{}", i + 1, r.name, marker).into());
        }

        // Report how the selected rig relates to the mesh. A disjoint rig is the
        // reason the skeleton appears next to the model instead of inside it.
        if let Some(bounds) = mesh_bounds
            && let Some(rig) = discovered_rigs.first()
        {
            let fit = project::rig_fit(&rig.bones, bounds);
            ctx.logger.log(&format!(
                "[*] Rig '{}' ({} bones): {}",
                rig.name,
                rig.bones.len(),
                project::describe_rig_fit(fit)
            ));
            if fit == project::RigFit::Disjoint {
                ctx.logger.log(
                    "[!] WARNING: this rig does not overlap the mesh. The skeleton drawn in \
                     the viewport cannot line up with the model - pick a matching rig from \
                     the 'Skeletons / Rigs' list, or load the mesh chunk that belongs to \
                     this rig.",
                );
            }
        }

        let stats_lines = stats::build_stats_lines(std::slice::from_ref(&submesh));
        let mesh_info = format!(
            "Verts: {} | Tris: {}",
            submesh.rest_positions.len(),
            submesh.indices.len() / 3
        );

        let body_clips =
            project::discover_body_animations(&display_name, &stem, proj_dir.as_deref());
        let facefx_clips =
            project::discover_facefx_animations(&display_name, &stem, proj_dir.as_deref());
        let has_clips = !body_clips.is_empty();
        let has_facefx = !facefx_clips.is_empty();

        let mut clip_names: Vec<slint::SharedString> = Vec::new();
        clip_names.push("0: [REST POSE / BIND POSE]".into());
        for (i, c) in body_clips.iter().enumerate() {
            clip_names.push(format!("{}: {} ({:.2}s)", i + 1, c.name, c.duration_seconds).into());
        }

        let mut facefx_names: Vec<slint::SharedString> = Vec::new();
        facefx_names.push("0: [REST POSE / BIND POSE]".into());
        for (i, c) in facefx_clips.iter().enumerate() {
            facefx_names.push(format!("{}: {} ({:.2}s)", i + 1, c.name, c.duration_seconds).into());
        }

        let mut preview = ActiveMeshPreview {
            submeshes: vec![submesh],
            is_composite: false,
            composite_name: stem.to_string(),
            available_clips: body_clips,
            available_facefx_clips: facefx_clips,
            current_clip_index: None,
            current_facefx_clip_index: None,
            play_facefx_with_body: false,
            available_rigs: discovered_rigs,
            current_rig_index: if has_rigs { Some(0) } else { None },
            current_time_seconds: 0.0,
            is_playing: false,
            playback_speed: 1.0,
        };

        if let Some(first_submesh) = preview.submeshes.first() {
            let active_clip_ref = preview.available_clips.first();
            let diag = SkeletonDiagnostics {
                mesh_bones: &mesh_bones,
                anim_bones: &selected_rig_bones,
                clip: active_clip_ref,
                mesh_positions: &first_submesh.rest_positions,
                joints: &first_submesh.joints,
                weights: &first_submesh.weights,
                mesh_stride: first_submesh.stride,
                mesh_attributes: &first_submesh.attribute_names,
                mesh_is_skinned: first_submesh.has_skin_data,
            };

            for line in run_deep_skeleton_diagnostics(&diag) {
                ctx.logger.log(&line);
            }
        }

        let cam = render::center_camera_for_preview(ctx.state, &preview);
        {
            let mut st = ctx.state.lock();
            st.selection.active_mesh = Some(preview.clone());
        }

        render::evaluate_and_render_animated_frame(
            ctx.ui_handle,
            ctx.state,
            ctx.gpu_renderer,
            &mut preview,
            &cam,
        );

        let ui_h = ctx.ui_handle.clone();
        let p_str = ctx.path_str.to_string();
        let filtered_index = ctx.filtered_index;
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(ui) = ui_h.upgrade() {
                ui.set_selected_index(filtered_index);
                ui.set_active_file_path(p_str.into());
                ui.set_active_kind_id(AssetKind::Mesh.to_ui_kind_id());
                ui.set_mesh_info(mesh_info.into());
                ui.set_has_composite_available(has_composite);
                ui.set_is_composite_active(false);
                ui.set_has_rigs(has_rigs);
                ui.set_available_rigs(ModelRc::from(std::rc::Rc::new(VecModel::from(rig_names))));
                ui.set_selected_rig_idx(0);
                ui.set_has_animations(has_clips);
                ui.set_has_facefx_animations(has_facefx);
                ui.set_is_anim_playing(false);
                ui.set_available_animations(ModelRc::from(std::rc::Rc::new(VecModel::from(
                    clip_names,
                ))));
                ui.set_available_facefx_animations(ModelRc::from(std::rc::Rc::new(
                    VecModel::from(facefx_names),
                )));
                ui.set_selected_anim_idx(0);
                ui.set_selected_facefx_anim_idx(0);
                ui.set_play_facefx_with_body(false);
                ui.set_anim_duration(0.0);
                ui.set_anim_current_time(0.0);
                ui.set_mesh_stats_lines(ModelRc::from(std::rc::Rc::new(VecModel::from(
                    stats_lines,
                ))));
                ui.set_has_mesh(true);
            }
        });
    }
}
