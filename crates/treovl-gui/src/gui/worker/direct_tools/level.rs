use std::fs;
use std::path::PathBuf;

use crate::AppWindow;
use treovl_core::utils::logger::UiLogger;

use super::run_direct_action;
pub fn handle_direct_assemble_level(
    ui_handle: &slint::Weak<AppWindow>,
    logger: &UiLogger,
    omp_path: PathBuf,
    assets_dir: PathBuf,
    dst: PathBuf,
) {
    run_direct_action(
        ui_handle,
        logger,
        &format!(
            "Assembling full 3D scene from {:?} using assets {:?}",
            omp_path, assets_dir
        ),
        "Level scene successfully assembled with PBR textures.",
        || {
            let data = fs::read(&omp_path)?;
            let glb =
                treovl_core::engine::assets::map::assemble_level_scene_glb(&data, &assets_dir)?;
            fs::write(&dst, glb)?;
            Ok(dst)
        },
        |out_file, log| log.log(&format!("[+] Level scene assembled into: {:?}", out_file)),
    );
}
