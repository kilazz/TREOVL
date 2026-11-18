//! Execution of the direct (standalone) tool commands.
//!
//! These are the one-shot conversions that can be run without opening a project.

use crate::gui::commands::DirectToolCmd;
use crate::gui::worker::BackgroundWorker;
use crate::gui::worker::direct_tools;

impl DirectToolCmd {
    pub(crate) fn execute(self, worker: &mut BackgroundWorker) {
        let ui = &worker.ui_handle;
        let logger = &worker.logger;

        match self {
            DirectToolCmd::Decompile8ldDirect { src, dst } => {
                direct_tools::handle_decompile_8ld_direct(ui, logger, src, dst)
            }
            DirectToolCmd::Compile8ldDirect { src, dst } => {
                direct_tools::handle_compile_8ld_direct(ui, logger, src, dst)
            }
            DirectToolCmd::Decompile8ldBatch { src_dir, dst_dir } => {
                direct_tools::handle_decompile_8ld_batch(ui, logger, src_dir, dst_dir)
            }
            DirectToolCmd::Compile8ldBatch { src_dir, dst_dir } => {
                direct_tools::handle_compile_8ld_batch(ui, logger, src_dir, dst_dir)
            }
            DirectToolCmd::DirectVpkToJson { src, dst } => {
                direct_tools::handle_direct_vpk_to_json(ui, logger, src, dst)
            }
            DirectToolCmd::DirectJsonToVpk {
                src_json,
                baseline_vpk,
                dst,
            } => direct_tools::handle_direct_json_to_vpk(ui, logger, src_json, baseline_vpk, dst),
            DirectToolCmd::DirectDtaToJson { src, dst } => {
                direct_tools::handle_direct_dta_to_json(ui, logger, src, dst)
            }
            DirectToolCmd::DirectJsonToDta {
                src_json,
                baseline_dta,
                dst,
            } => direct_tools::handle_direct_json_to_dta(ui, logger, src_json, baseline_dta, dst),
            DirectToolCmd::DirectEnvToJson { src, dst } => {
                direct_tools::handle_direct_env_to_json(ui, logger, src, dst)
            }
            DirectToolCmd::DirectJsonToEnv {
                src_json,
                baseline_env,
                dst,
            } => direct_tools::handle_direct_json_to_env(ui, logger, src_json, baseline_env, dst),
            DirectToolCmd::DirectMeshExport { src, dst, is_glb } => {
                direct_tools::handle_direct_mesh_export(ui, logger, src, dst, is_glb)
            }
            DirectToolCmd::DirectMeshImport {
                chunk_target,
                model_src,
                is_glb,
            } => {
                direct_tools::handle_direct_mesh_import(ui, logger, chunk_target, model_src, is_glb)
            }
            DirectToolCmd::DirectAssembleLevel {
                omp_path,
                assets_dir,
                dst,
            } => direct_tools::handle_direct_assemble_level(ui, logger, omp_path, assets_dir, dst),
            DirectToolCmd::DirectTerrainExport { src, dst, is_glb } => {
                direct_tools::handle_direct_terrain_export(ui, logger, src, dst, is_glb)
            }
            DirectToolCmd::DirectCollisionExport { src, dst } => {
                direct_tools::handle_direct_collision_export(ui, logger, src, dst)
            }
            DirectToolCmd::DirectCollisionImport {
                chunk_target,
                glb_src,
            } => direct_tools::handle_direct_collision_import(ui, logger, chunk_target, glb_src),
            DirectToolCmd::DirectFontToJson { src, dst } => {
                direct_tools::handle_direct_font_to_json(ui, logger, src, dst)
            }
            DirectToolCmd::DirectJsonToFont { src_json, dst } => {
                direct_tools::handle_direct_json_to_font(ui, logger, src_json, dst)
            }
            DirectToolCmd::DirectTextureExport { src, dst } => {
                direct_tools::handle_direct_texture_export(ui, logger, src, dst)
            }
            DirectToolCmd::DirectTextureImport {
                chunk_target,
                img_src,
            } => direct_tools::handle_direct_texture_import(ui, logger, chunk_target, img_src),
            DirectToolCmd::DirectAudioExport { src, dst } => {
                direct_tools::handle_direct_audio_export(ui, logger, src, dst)
            }
            DirectToolCmd::DirectAudioImport {
                chunk_target,
                wav_src,
            } => direct_tools::handle_direct_audio_import(ui, logger, chunk_target, wav_src),
        }
    }
}
