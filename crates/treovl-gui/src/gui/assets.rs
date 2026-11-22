use parking_lot::Mutex;
use slint::ComponentHandle;
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc::Sender};

use crate::AppWindow;
use crate::gui::commands::{
    ArchiveCmd, AssetCmd, DirectToolCmd, NativeCmd, ViewportCmd, WorkerCommand,
};
use crate::gui::{AppState, resolve_project_dir};
use treovl_core::utils::logger::UiLogger;

pub fn register(
    ui: &AppWindow,
    tx: Sender<WorkerCommand>,
    _logger: UiLogger,
    state: Arc<Mutex<AppState>>,
) {
    let tx_select = tx.clone();
    let state_sel = state.clone();

    ui.on_select_asset(move |filtered_index| {
        if filtered_index < 0 {
            return;
        }

        let st = state_sel.lock();
        if let Some(&real_index) = st.project.visible_indices.get(filtered_index as usize)
            && let Some(target) = st.project.all_cached_assets.get(real_index)
        {
            let path = target.path.clone();
            let kind = target.kind;
            let _ = tx_select.send(WorkerCommand::Asset(AssetCmd::SelectAsset {
                filtered_index,
                path,
                kind,
            }));
        }
    });

    // Native container editor (tree + raw element/byte editing).
    let tx_tree = tx.clone();
    ui.on_open_native_editor(move || {
        let _ = tx_tree.send(WorkerCommand::Native(NativeCmd::RefreshTree));
    });

    let tx_tree = tx.clone();
    ui.on_native_refresh_tree(move || {
        let _ = tx_tree.send(WorkerCommand::Native(NativeCmd::RefreshTree));
    });

    let tx_tree = tx.clone();
    ui.on_native_filter_tree(move |text| {
        let _ = tx_tree.send(WorkerCommand::Native(NativeCmd::FilterTree {
            query: text.to_string(),
        }));
    });

    let tx_tree = tx.clone();
    ui.on_native_select_tree(move |index| {
        if index < 0 {
            return;
        }
        let _ = tx_tree.send(WorkerCommand::Native(NativeCmd::SelectTreeRow {
            index: index as usize,
        }));
    });

    let tx_tree = tx.clone();
    ui.on_native_select_element(move |index| {
        if index < 0 {
            return;
        }
        let _ = tx_tree.send(WorkerCommand::Native(NativeCmd::SelectElement {
            index: index as usize,
        }));
    });

    let tx_tree = tx.clone();
    let weak_editor = ui.as_weak();
    ui.on_native_apply_element(move || {
        let hex = weak_editor
            .upgrade()
            .map(|u| u.get_native_element_hex().to_string())
            .unwrap_or_default();
        let _ = tx_tree.send(WorkerCommand::Native(NativeCmd::ApplyElement { hex }));
    });

    let tx_tree = tx.clone();
    ui.on_native_restore_element(move || {
        let _ = tx_tree.send(WorkerCommand::Native(NativeCmd::RestoreElement));
    });

    let tx_tree = tx.clone();
    let weak_editor_leaf = ui.as_weak();
    ui.on_native_apply_leaf(move || {
        let hex = weak_editor_leaf
            .upgrade()
            .map(|u| u.get_native_leaf_hex().to_string())
            .unwrap_or_default();
        let _ = tx_tree.send(WorkerCommand::Native(NativeCmd::ApplyLeaf { hex }));
    });

    let tx_nav = tx.clone();
    let state_nav = state.clone();
    ui.on_navigate_to_asset(move |target_name| {
        let target_str = target_name.trim().to_lowercase();
        if target_str.is_empty() {
            return;
        }

        let st = state_nav.lock();
        let found = st
            .project
            .all_ui_items
            .iter()
            .enumerate()
            .find(|(_, item)| {
                let name = item.display_name.to_lowercase();
                let path = item.file_path.to_lowercase();
                name.contains(&target_str)
                    || path.contains(&target_str)
                    || target_str.contains(&name)
            });

        if let Some((idx, _)) = found {
            let path = st.project.all_cached_assets[idx].path.clone();
            let kind = st.project.all_cached_assets[idx].kind;
            let _ = tx_nav.send(WorkerCommand::Asset(AssetCmd::SelectAsset {
                filtered_index: idx as i32,
                path,
                kind,
            }));
        }
    });

    let tx_rig_sel = tx.clone();
    ui.on_select_active_rig(move |rig_idx| {
        let _ = tx_rig_sel.send(WorkerCommand::Viewport(ViewportCmd::SelectRig {
            rig_index: rig_idx,
        }));
    });

    let tx_char_form = tx.clone();
    ui.on_save_character_form(move || {
        let _ = tx_char_form.send(WorkerCommand::Asset(AssetCmd::SaveCharacterFromForm));
    });

    let tx_att_form = tx.clone();
    ui.on_save_attachment_form(move || {
        let _ = tx_att_form.send(WorkerCommand::Asset(AssetCmd::SaveAttachmentFromForm));
    });

    let tx_rotate = tx.clone();
    ui.on_rotate_mesh_viewport(move |delta_yaw, delta_pitch| {
        let _ = tx_rotate.send(WorkerCommand::Viewport(ViewportCmd::RotateMesh {
            delta_yaw,
            delta_pitch,
        }));
    });

    let tx_zoom = tx.clone();
    ui.on_zoom_mesh_viewport(move |delta_zoom| {
        let _ = tx_zoom.send(WorkerCommand::Viewport(ViewportCmd::ZoomMesh {
            delta_zoom,
        }));
    });

    let tx_fov = tx.clone();
    ui.on_set_viewport_fov(move |fov_val| {
        let _ = tx_fov.send(WorkerCommand::Viewport(ViewportCmd::SetFov {
            fov_degrees: fov_val,
        }));
    });

    let tx_light = tx.clone();
    ui.on_set_viewport_lighting(move |mode_idx| {
        let _ = tx_light.send(WorkerCommand::Viewport(ViewportCmd::SetLighting {
            mode: mode_idx as u32,
        }));
    });

    let tx_axis = tx.clone();
    ui.on_set_viewport_up_axis(move |mode_idx| {
        let _ = tx_axis.send(WorkerCommand::Viewport(ViewportCmd::SetUpAxis {
            mode: mode_idx as u32,
        }));
    });

    let tx_interact = tx.clone();
    ui.on_set_viewport_interacting(move |is_active| {
        let _ = tx_interact.send(WorkerCommand::Viewport(ViewportCmd::SetInteracting {
            is_active,
        }));
    });

    let tx_reset_cam = tx.clone();
    ui.on_reset_viewport_camera(move || {
        let _ = tx_reset_cam.send(WorkerCommand::Viewport(ViewportCmd::ResetCamera));
    });

    let tx_comp = tx.clone();
    ui.on_toggle_composite_view(move || {
        let _ = tx_comp.send(WorkerCommand::Viewport(ViewportCmd::ToggleCompositeView));
    });

    let tx_skin = tx.clone();
    ui.on_toggle_skinning(move || {
        let _ = tx_skin.send(WorkerCommand::Viewport(ViewportCmd::ToggleSkinning));
    });

    let tx_root_motion = tx.clone();
    ui.on_toggle_root_motion(move || {
        let _ = tx_root_motion.send(WorkerCommand::Viewport(ViewportCmd::ToggleRootMotion));
    });

    let tx_m_vis = tx.clone();
    ui.on_toggle_mesh_vis(move || {
        let _ = tx_m_vis.send(WorkerCommand::Viewport(ViewportCmd::ToggleMeshVis));
    });

    let tx_s_vis = tx.clone();
    ui.on_toggle_skeleton_vis(move || {
        let _ = tx_s_vis.send(WorkerCommand::Viewport(ViewportCmd::ToggleSkeletonVis));
    });

    let tx_xray = tx.clone();
    ui.on_toggle_xray(move || {
        let _ = tx_xray.send(WorkerCommand::Viewport(ViewportCmd::ToggleXRay));
    });

    let tx_b_names = tx.clone();
    ui.on_toggle_bone_names(move || {
        let _ = tx_b_names.send(WorkerCommand::Viewport(ViewportCmd::ToggleBoneNames));
    });

    let tx_wire = tx.clone();
    ui.on_toggle_wireframe(move || {
        let _ = tx_wire.send(WorkerCommand::Viewport(ViewportCmd::ToggleWireframe));
    });

    let tx_grid = tx.clone();
    ui.on_toggle_grid(move || {
        let _ = tx_grid.send(WorkerCommand::Viewport(ViewportCmd::ToggleGrid));
    });

    let tx_skin_dbg = tx.clone();
    ui.on_toggle_skin_debug(move || {
        let _ = tx_skin_dbg.send(WorkerCommand::Viewport(ViewportCmd::ToggleSkinDebug));
    });

    let tx_surface_wire = tx.clone();
    ui.on_toggle_surface_wire(move || {
        let _ = tx_surface_wire.send(WorkerCommand::Viewport(ViewportCmd::ToggleSurfaceWire));
    });

    let tx_deform = tx.clone();
    ui.on_toggle_deform_clusters(move || {
        let _ = tx_deform.send(WorkerCommand::Viewport(ViewportCmd::ToggleDeformClusters));
    });

    let tx_smooth_w = tx.clone();
    ui.on_toggle_smooth_weights(move || {
        let _ = tx_smooth_w.send(WorkerCommand::Viewport(ViewportCmd::ToggleSmoothWeights));
    });

    let tx_skin_bone = tx.clone();
    ui.on_set_skin_debug_bone(move |slot| {
        let _ = tx_skin_bone.send(WorkerCommand::Viewport(ViewportCmd::SetSkinDebugBone {
            slot,
        }));
    });

    let tx_wire_op = tx.clone();
    ui.on_set_wire_opacity(move |value| {
        let _ = tx_wire_op.send(WorkerCommand::Viewport(ViewportCmd::SetWireOpacity {
            value,
        }));
    });

    let tx_anim_sel = tx.clone();
    ui.on_select_active_animation(move |clip_idx| {
        let _ = tx_anim_sel.send(WorkerCommand::Viewport(ViewportCmd::SelectAnimation {
            clip_index: clip_idx,
        }));
    });

    let tx_facefx_anim_sel = tx.clone();
    ui.on_select_active_facefx_animation(move |clip_idx| {
        let _ = tx_facefx_anim_sel.send(WorkerCommand::Viewport(
            ViewportCmd::SelectFaceFxAnimation {
                clip_index: clip_idx,
            },
        ));
    });

    let tx_facefx_with_body = tx.clone();
    ui.on_toggle_facefx_with_body(move || {
        let _ =
            tx_facefx_with_body.send(WorkerCommand::Viewport(ViewportCmd::ToggleFaceFxWithBody));
    });

    let tx_gen_dumps = tx.clone();
    ui.on_generate_facefx_dumps_active(move || {
        let _ = tx_gen_dumps.send(WorkerCommand::Viewport(ViewportCmd::GenerateFaceFxDumps));
    });

    let tx_anim_scrub = tx.clone();
    ui.on_scrub_animation_timeline(move |time_sec| {
        let _ = tx_anim_scrub.send(WorkerCommand::Viewport(ViewportCmd::SetAnimationTime {
            time_seconds: time_sec,
        }));
    });

    let tx_anim_tick = tx.clone();
    ui.on_tick_animation_frame(move |dt| {
        let _ = tx_anim_tick.send(WorkerCommand::Viewport(
            ViewportCmd::TickAnimationPlayback { delta_seconds: dt },
        ));
    });

    let tx_revert = tx.clone();
    let state_revert = state;
    ui.on_revert_asset(move |chunk_str| {
        let st = state_revert.lock();
        let resolved_proj_dir = st.project.current_proj_dir.clone().or_else(|| {
            let p = Path::new(chunk_str.as_str());
            Some(resolve_project_dir(p))
        });

        if let Some(proj_dir) = resolved_proj_dir {
            let _ = tx_revert.send(WorkerCommand::Archive(ArchiveCmd::RevertAsset {
                proj_dir,
                chunk_path: chunk_str.to_string(),
            }));
        }
    });

    let tx_vpk_dir_exp = tx.clone();
    ui.on_direct_vpk_to_json(move |src, dst| {
        let _ = tx_vpk_dir_exp.send(WorkerCommand::DirectTool(DirectToolCmd::DirectVpkToJson {
            src: PathBuf::from(src.as_str()),
            dst: PathBuf::from(dst.as_str()),
        }));
    });

    let tx_vpk_dir_imp = tx.clone();
    ui.on_direct_json_to_vpk(move |json, base, dst| {
        let _ = tx_vpk_dir_imp.send(WorkerCommand::DirectTool(DirectToolCmd::DirectJsonToVpk {
            src_json: PathBuf::from(json.as_str()),
            baseline_vpk: PathBuf::from(base.as_str()),
            dst: PathBuf::from(dst.as_str()),
        }));
    });

    let tx_dta_exp = tx.clone();
    ui.on_direct_dta_to_json(move |src, dst| {
        let _ = tx_dta_exp.send(WorkerCommand::DirectTool(DirectToolCmd::DirectDtaToJson {
            src: PathBuf::from(src.as_str()),
            dst: PathBuf::from(dst.as_str()),
        }));
    });

    let tx_dta_imp = tx.clone();
    ui.on_direct_json_to_dta(move |json, base, dst| {
        let _ = tx_dta_imp.send(WorkerCommand::DirectTool(DirectToolCmd::DirectJsonToDta {
            src_json: PathBuf::from(json.as_str()),
            baseline_dta: PathBuf::from(base.as_str()),
            dst: PathBuf::from(dst.as_str()),
        }));
    });

    let tx_env_exp = tx.clone();
    ui.on_direct_env_to_json(move |src, dst| {
        let _ = tx_env_exp.send(WorkerCommand::DirectTool(DirectToolCmd::DirectEnvToJson {
            src: PathBuf::from(src.as_str()),
            dst: PathBuf::from(dst.as_str()),
        }));
    });

    let tx_env_imp = tx.clone();
    ui.on_direct_json_to_env(move |json, base, dst| {
        let _ = tx_env_imp.send(WorkerCommand::DirectTool(DirectToolCmd::DirectJsonToEnv {
            src_json: PathBuf::from(json.as_str()),
            baseline_env: PathBuf::from(base.as_str()),
            dst: PathBuf::from(dst.as_str()),
        }));
    });

    let tx_mesh_dir_exp = tx.clone();
    ui.on_direct_mesh_export(move |src, dst| {
        let dst_path = PathBuf::from(dst.as_str());
        let is_glb = dst_path.extension().is_some_and(|e| e == "glb");
        let _ = tx_mesh_dir_exp.send(WorkerCommand::DirectTool(DirectToolCmd::DirectMeshExport {
            src: PathBuf::from(src.as_str()),
            dst: dst_path,
            is_glb,
        }));
    });

    let tx_mesh_dir_imp = tx.clone();
    ui.on_direct_mesh_import(move |chunk, model| {
        let model_path = PathBuf::from(model.as_str());
        let is_glb = model_path.extension().is_some_and(|e| e == "glb");
        let _ = tx_mesh_dir_imp.send(WorkerCommand::DirectTool(DirectToolCmd::DirectMeshImport {
            chunk_target: PathBuf::from(chunk.as_str()),
            model_src: model_path,
            is_glb,
        }));
    });

    let tx_assemble = tx.clone();
    ui.on_direct_assemble_level(move |omp, assets, dst| {
        let _ = tx_assemble.send(WorkerCommand::DirectTool(
            DirectToolCmd::DirectAssembleLevel {
                omp_path: PathBuf::from(omp.as_str()),
                assets_dir: PathBuf::from(assets.as_str()),
                dst: PathBuf::from(dst.as_str()),
            },
        ));
    });

    let tx_terr_dir_exp = tx.clone();
    ui.on_direct_terrain_export(move |src, dst| {
        let dst_path = PathBuf::from(dst.as_str());
        let is_glb = dst_path.extension().is_some_and(|e| e == "glb");
        let _ = tx_terr_dir_exp.send(WorkerCommand::DirectTool(
            DirectToolCmd::DirectTerrainExport {
                src: PathBuf::from(src.as_str()),
                dst: dst_path,
                is_glb,
            },
        ));
    });

    let tx_col_dir_exp = tx.clone();
    ui.on_direct_collision_export(move |src, dst| {
        let _ = tx_col_dir_exp.send(WorkerCommand::DirectTool(
            DirectToolCmd::DirectCollisionExport {
                src: PathBuf::from(src.as_str()),
                dst: PathBuf::from(dst.as_str()),
            },
        ));
    });

    let tx_col_dir_imp = tx.clone();
    ui.on_direct_collision_import(move |chunk, glb| {
        let _ = tx_col_dir_imp.send(WorkerCommand::DirectTool(
            DirectToolCmd::DirectCollisionImport {
                chunk_target: PathBuf::from(chunk.as_str()),
                glb_src: PathBuf::from(glb.as_str()),
            },
        ));
    });

    let tx_font_dir_exp = tx.clone();
    ui.on_direct_font_to_json(move |src, dst| {
        let _ = tx_font_dir_exp.send(WorkerCommand::DirectTool(DirectToolCmd::DirectFontToJson {
            src: PathBuf::from(src.as_str()),
            dst: PathBuf::from(dst.as_str()),
        }));
    });

    let tx_font_dir_imp = tx.clone();
    ui.on_direct_json_to_font(move |json, dst| {
        let _ = tx_font_dir_imp.send(WorkerCommand::DirectTool(DirectToolCmd::DirectJsonToFont {
            src_json: PathBuf::from(json.as_str()),
            dst: PathBuf::from(dst.as_str()),
        }));
    });

    let tx_tex_dir_exp = tx.clone();
    ui.on_direct_texture_export(move |src, dst| {
        let _ = tx_tex_dir_exp.send(WorkerCommand::DirectTool(
            DirectToolCmd::DirectTextureExport {
                src: PathBuf::from(src.as_str()),
                dst: PathBuf::from(dst.as_str()),
            },
        ));
    });

    let tx_tex_dir_imp = tx.clone();
    ui.on_direct_texture_import(move |chunk, img| {
        let _ = tx_tex_dir_imp.send(WorkerCommand::DirectTool(
            DirectToolCmd::DirectTextureImport {
                chunk_target: PathBuf::from(chunk.as_str()),
                img_src: PathBuf::from(img.as_str()),
            },
        ));
    });

    let tx_aud_dir_exp = tx.clone();
    ui.on_direct_audio_export(move |src, dst| {
        let _ = tx_aud_dir_exp.send(WorkerCommand::DirectTool(
            DirectToolCmd::DirectAudioExport {
                src: PathBuf::from(src.as_str()),
                dst: PathBuf::from(dst.as_str()),
            },
        ));
    });

    let tx_aud_dir_imp = tx.clone();
    ui.on_direct_audio_import(move |chunk, wav| {
        let _ = tx_aud_dir_imp.send(WorkerCommand::DirectTool(
            DirectToolCmd::DirectAudioImport {
                chunk_target: PathBuf::from(chunk.as_str()),
                wav_src: PathBuf::from(wav.as_str()),
            },
        ));
    });

    let tx_wav_exp = tx.clone();
    ui.on_export_wav(move |chunk_str, out_str| {
        let _ = tx_wav_exp.send(WorkerCommand::Asset(AssetCmd::ExportWav {
            chunk_path: PathBuf::from(chunk_str.as_str()),
            out_path: PathBuf::from(out_str.as_str()),
        }));
    });

    let tx_wav_imp = tx.clone();
    ui.on_import_wav(move |chunk_str, wav_str| {
        let _ = tx_wav_imp.send(WorkerCommand::Asset(AssetCmd::ImportWav {
            chunk_path: PathBuf::from(chunk_str.as_str()),
            in_path: PathBuf::from(wav_str.as_str()),
        }));
    });

    let tx_mat = tx.clone();
    ui.on_save_material(move |chunk_str, json_str| {
        let _ = tx_mat.send(WorkerCommand::Asset(AssetCmd::SaveMaterial {
            chunk_path: PathBuf::from(chunk_str.as_str()),
            json_data: json_str.to_string(),
        }));
    });

    let tx_ui = tx.clone();
    ui.on_save_ui(move |chunk_str, json_str| {
        let _ = tx_ui.send(WorkerCommand::Asset(AssetCmd::SaveUI {
            chunk_path: PathBuf::from(chunk_str.as_str()),
            json_data: json_str.to_string(),
        }));
    });

    let tx_obj = tx.clone();
    ui.on_save_object(move |chunk_str, json_str| {
        let _ = tx_obj.send(WorkerCommand::Asset(AssetCmd::SaveObject {
            chunk_path: PathBuf::from(chunk_str.as_str()),
            json_data: json_str.to_string(),
        }));
    });

    let tx_char = tx.clone();
    ui.on_save_character(move |chunk_str, json_str| {
        let _ = tx_char.send(WorkerCommand::Asset(AssetCmd::SaveCharacter {
            chunk_path: PathBuf::from(chunk_str.as_str()),
            json_data: json_str.to_string(),
        }));
    });

    let tx_attach = tx.clone();
    ui.on_save_attachment(move |chunk_str, json_str| {
        let _ = tx_attach.send(WorkerCommand::Asset(AssetCmd::SaveAttachment {
            chunk_path: PathBuf::from(chunk_str.as_str()),
            json_data: json_str.to_string(),
        }));
    });

    let tx_tp = tx.clone();
    ui.on_save_terrain_palette(move |chunk_str, json_str| {
        let _ = tx_tp.send(WorkerCommand::Asset(AssetCmd::SaveTerrainPalette {
            chunk_path: PathBuf::from(chunk_str.as_str()),
            json_data: json_str.to_string(),
        }));
    });

    let tx_env = tx.clone();
    ui.on_save_environment(move |chunk_str, json_str| {
        let _ = tx_env.send(WorkerCommand::Asset(AssetCmd::SaveEnvironment {
            chunk_path: PathBuf::from(chunk_str.as_str()),
            json_data: json_str.to_string(),
        }));
    });

    let tx_m8ld = tx.clone();
    ui.on_save_m8ld(move |chunk_str, json_str| {
        let _ = tx_m8ld.send(WorkerCommand::Asset(AssetCmd::SaveM8ld {
            chunk_path: PathBuf::from(chunk_str.as_str()),
            json_data: json_str.to_string(),
        }));
    });

    let tx_uisp = tx.clone();
    ui.on_save_ui_sprite(move |chunk_str, json_str| {
        let _ = tx_uisp.send(WorkerCommand::Asset(AssetCmd::SaveUiSprite {
            chunk_path: PathBuf::from(chunk_str.as_str()),
            json_data: json_str.to_string(),
        }));
    });

    let tx_dta = tx.clone();
    ui.on_save_dta(move |chunk_str, json_str| {
        let _ = tx_dta.send(WorkerCommand::Asset(AssetCmd::SaveDta {
            chunk_path: PathBuf::from(chunk_str.as_str()),
            json_data: json_str.to_string(),
        }));
    });

    let tx_vpk = tx.clone();
    ui.on_save_vpk(move |chunk_str, json_str| {
        let _ = tx_vpk.send(WorkerCommand::Asset(AssetCmd::SaveVpk {
            chunk_path: PathBuf::from(chunk_str.as_str()),
            json_data: json_str.to_string(),
        }));
    });

    let tx_dec_8ld = tx.clone();
    ui.on_decompile_8ld(move |src_str, dst_str| {
        let _ = tx_dec_8ld.send(WorkerCommand::DirectTool(
            DirectToolCmd::Decompile8ldDirect {
                src: PathBuf::from(src_str.as_str()),
                dst: PathBuf::from(dst_str.as_str()),
            },
        ));
    });

    let tx_dec_8ld_batch = tx.clone();
    ui.on_decompile_8ld_batch(move |src_str, dst_str| {
        let _ = tx_dec_8ld_batch.send(WorkerCommand::DirectTool(
            DirectToolCmd::Decompile8ldBatch {
                src_dir: PathBuf::from(src_str.as_str()),
                dst_dir: PathBuf::from(dst_str.as_str()),
            },
        ));
    });

    let tx_comp_8ld = tx.clone();
    ui.on_compile_8ld(move |src_str, dst_str| {
        let _ = tx_comp_8ld.send(WorkerCommand::DirectTool(DirectToolCmd::Compile8ldDirect {
            src: PathBuf::from(src_str.as_str()),
            dst: PathBuf::from(dst_str.as_str()),
        }));
    });

    let tx_comp_8ld_batch = tx.clone();
    ui.on_compile_8ld_batch(move |src_str, dst_str| {
        let _ = tx_comp_8ld_batch.send(WorkerCommand::DirectTool(DirectToolCmd::Compile8ldBatch {
            src_dir: PathBuf::from(src_str.as_str()),
            dst_dir: PathBuf::from(dst_str.as_str()),
        }));
    });

    let tx_mesh_exp = tx.clone();
    ui.on_export_mesh_obj(move |chunk_str, out_str| {
        let out_path = PathBuf::from(out_str.as_str());
        let is_glb = out_path.extension().is_some_and(|ext| ext == "glb");
        let _ = tx_mesh_exp.send(WorkerCommand::Asset(AssetCmd::ExportMesh {
            chunk_path: PathBuf::from(chunk_str.as_str()),
            out_path,
            is_glb,
        }));
    });

    let tx_mesh_imp = tx.clone();
    ui.on_import_mesh_obj(move |chunk_str, obj_str| {
        let in_path = PathBuf::from(obj_str.as_str());
        let is_glb = in_path.extension().is_some_and(|ext| ext == "glb");
        let _ = tx_mesh_imp.send(WorkerCommand::Asset(AssetCmd::ImportMesh {
            chunk_path: PathBuf::from(chunk_str.as_str()),
            in_path,
            is_glb,
        }));
    });

    let tx_terr_exp = tx.clone();
    ui.on_export_terrain_obj(move |chunk_str, out_str| {
        let out_path = PathBuf::from(out_str.as_str());
        let is_glb = out_path.extension().is_some_and(|ext| ext == "glb");
        let _ = tx_terr_exp.send(WorkerCommand::Asset(AssetCmd::ExportTerrain {
            chunk_path: PathBuf::from(chunk_str.as_str()),
            out_path,
            is_glb,
        }));
    });

    let tx_col_exp = tx.clone();
    ui.on_export_collision_glb(move |chunk_str, out_str| {
        let _ = tx_col_exp.send(WorkerCommand::Asset(AssetCmd::ExportCollisionGlb {
            chunk_path: PathBuf::from(chunk_str.as_str()),
            out_path: PathBuf::from(out_str.as_str()),
        }));
    });

    let tx_col_imp = tx.clone();
    ui.on_import_collision_glb(move |chunk_str, in_str| {
        let _ = tx_col_imp.send(WorkerCommand::Asset(AssetCmd::ImportCollisionGlb {
            chunk_path: PathBuf::from(chunk_str.as_str()),
            in_path: PathBuf::from(in_str.as_str()),
        }));
    });

    let tx_lua_exp = tx.clone();
    ui.on_export_lua(move |chunk_str, out_str| {
        let _ = tx_lua_exp.send(WorkerCommand::Asset(AssetCmd::ExportLua {
            chunk_path: PathBuf::from(chunk_str.as_str()),
            out_path: PathBuf::from(out_str.as_str()),
        }));
    });

    let tx_lua_imp = tx.clone();
    ui.on_import_lua(move |chunk_str, lua_str| {
        let _ = tx_lua_imp.send(WorkerCommand::Asset(AssetCmd::ImportLua {
            chunk_path: PathBuf::from(chunk_str.as_str()),
            in_path: PathBuf::from(lua_str.as_str()),
        }));
    });

    let tx_anim_glb = tx.clone();
    ui.on_export_anim_glb(move |chunk_str, out_str| {
        let _ = tx_anim_glb.send(WorkerCommand::Asset(AssetCmd::ExportAnimGlb {
            chunk_path: PathBuf::from(chunk_str.as_str()),
            out_path: PathBuf::from(out_str.as_str()),
        }));
    });

    let tx_anim_json = tx.clone();
    ui.on_export_anim_json(move |chunk_str, out_str| {
        let _ = tx_anim_json.send(WorkerCommand::Asset(AssetCmd::ExportAnimJson {
            chunk_path: PathBuf::from(chunk_str.as_str()),
            out_path: PathBuf::from(out_str.as_str()),
        }));
    });

    let tx_validate = tx.clone();
    ui.on_validate_chunk(move |chunk_str| {
        let _ = tx_validate.send(WorkerCommand::Asset(AssetCmd::ValidateChunk {
            chunk_path: PathBuf::from(chunk_str.as_str()),
        }));
    });

    let tx_tag_tree = tx;
    ui.on_dump_tag_tree(move |chunk_str, out_str| {
        let _ = tx_tag_tree.send(WorkerCommand::Asset(AssetCmd::DumpTagTree {
            chunk_path: PathBuf::from(chunk_str.as_str()),
            out_path: PathBuf::from(out_str.as_str()),
        }));
    });

    let ui_weak = ui.as_weak();
    ui.on_apply_semantic_edits(move || {
        let Some(ui) = ui_weak.upgrade() else { return };
        let text = ui.get_mat_json_text();
        let fields = treovl_core::engine::assets::codec::EntityV2Fields {
            model_object_path: Some(ui.get_form_model_object_path().to_string()),
            model_name: Some(ui.get_form_model_name().to_string()),
            socket_offsets: vec![
                treovl_core::engine::assets::character::actor::types::ActorSocketOffsetJson {
                    socket_name: ui.get_form_socket_name().to_string(),
                    translation: [
                        ui.get_form_socket_tx(),
                        ui.get_form_socket_ty(),
                        ui.get_form_socket_tz(),
                    ],
                    rotation_quat: [
                        ui.get_form_socket_qx(),
                        ui.get_form_socket_qy(),
                        ui.get_form_socket_qz(),
                        ui.get_form_socket_qw(),
                    ],
                },
            ],
            ..Default::default()
        };
        let updated = treovl_core::engine::assets::codec::entity_fields_to_v2(&text, &fields);
        ui.set_mat_json_text(updated.into());
    });
}
