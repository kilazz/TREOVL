//! Execution of the archive and project level commands.

use crate::gui::commands::ArchiveCmd;
use crate::gui::worker::BackgroundWorker;
use crate::gui::worker::project_ops;

impl ArchiveCmd {
    pub(crate) fn execute(self, worker: &mut BackgroundWorker) {
        match self {
            ArchiveCmd::NewProject { dir, name } => {
                project_ops::handle_new_project(
                    &worker.ui_handle,
                    &worker.logger,
                    &worker.state,
                    dir,
                    name,
                );
            }
            ArchiveCmd::AddLeaf {
                proj_dir,
                bin_file,
                parent,
            } => {
                project_ops::handle_add_leaf(
                    &worker.ui_handle,
                    &worker.logger,
                    &worker.state,
                    proj_dir,
                    bin_file,
                    parent,
                );
            }
            ArchiveCmd::AddContainer { proj_dir, parent } => {
                project_ops::handle_add_container(
                    &worker.ui_handle,
                    &worker.logger,
                    &worker.state,
                    proj_dir,
                    parent,
                );
            }
            ArchiveCmd::Unpack { src, dst } => {
                project_ops::handle_unpack_archive(
                    &worker.ui_handle,
                    &worker.logger,
                    &worker.state,
                    src,
                    dst,
                );
            }
            ArchiveCmd::UnpackAll { src_dir, dst_dir } => {
                project_ops::handle_unpack_all_archives(
                    &worker.ui_handle,
                    &worker.logger,
                    &worker.state,
                    src_dir,
                    dst_dir,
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
            ArchiveCmd::GenerateFaceFxDumps { project_dir } => {
                project_ops::handle_generate_facefx_dumps(
                    &worker.ui_handle,
                    &worker.logger,
                    &project_dir,
                );
            }
        }
    }
}
