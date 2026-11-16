//! Execution of the archive and project level commands.

use crate::gui::commands::ArchiveCmd;
use crate::gui::worker::BackgroundWorker;
use crate::gui::worker::project_ops;

impl ArchiveCmd {
    pub(crate) fn execute(self, worker: &mut BackgroundWorker) {
        match self {
            ArchiveCmd::Unpack { src, dst } => {
                project_ops::handle_unpack_archive(
                    &worker.ui_handle,
                    &worker.logger,
                    &worker.state,
                    src,
                    dst,
                );
            }
            ArchiveCmd::Pack { proj_dir } => {
                project_ops::handle_pack_archive(&worker.ui_handle, &worker.logger, proj_dir);
            }
            ArchiveCmd::Load { proj_dir } => {
                project_ops::handle_load_project(
                    &worker.ui_handle,
                    &worker.logger,
                    &worker.state,
                    proj_dir,
                );
            }
            ArchiveCmd::CleanRebuild { proj_dir } => {
                project_ops::handle_clean_rebuild(
                    &worker.ui_handle,
                    &worker.logger,
                    &worker.state,
                    proj_dir,
                );
            }
            ArchiveCmd::RevertAsset {
                proj_dir,
                chunk_path,
            } => {
                project_ops::handle_revert_asset(
                    &worker.ui_handle,
                    &worker.logger,
                    &worker.state,
                    proj_dir,
                    chunk_path,
                );
            }
            ArchiveCmd::CreatePatch {
                base_dir,
                mod_dir,
                out_file,
            } => {
                project_ops::handle_create_patch(&worker.logger, base_dir, mod_dir, out_file);
            }
            ArchiveCmd::ApplyPatch {
                target_dir,
                patch_file,
            } => {
                project_ops::handle_apply_patch(&worker.logger, target_dir, patch_file);
            }
        }
    }
}
