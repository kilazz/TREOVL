use std::path::PathBuf;

use crate::AppWindow;
use treovl_core::engine::service;
use treovl_core::utils::logger::UiLogger;

use super::run_direct_action;
pub fn handle_direct_mesh_export(
    ui_handle: &slint::Weak<AppWindow>,
    logger: &UiLogger,
    src: PathBuf,
    dst: PathBuf,
    is_glb: bool,
) {
    let kind = if is_glb { "glTF" } else { "OBJ" };
    run_direct_action(
        ui_handle,
        logger,
        &format!("Exporting {} mesh from {:?}", kind, src),
        "Mesh exported successfully.",
        || service::export_mesh(&src, &dst, is_glb),
        |stats, log| {
            log.log(&format!(
                "[+] Exported {} mesh: {:?} ({} verts, {} tris)",
                kind, dst, stats.vertex_count, stats.triangle_count
            ))
        },
    );
}

pub fn handle_direct_mesh_import(
    ui_handle: &slint::Weak<AppWindow>,
    logger: &UiLogger,
    chunk_target: PathBuf,
    model_src: PathBuf,
    is_glb: bool,
) {
    run_direct_action(
        ui_handle,
        logger,
        &format!("Injecting 3D model {:?} into {:?}", model_src, chunk_target),
        "Mesh chunk successfully updated.",
        || service::import_mesh(&chunk_target, &model_src, is_glb),
        |_, log| log.log(&format!("[+] Injected 3D model into {:?}", chunk_target)),
    );
}

pub fn handle_direct_terrain_export(
    ui_handle: &slint::Weak<AppWindow>,
    logger: &UiLogger,
    src: PathBuf,
    dst: PathBuf,
    is_glb: bool,
) {
    run_direct_action(
        ui_handle,
        logger,
        &format!("Exporting terrain from {:?}", src),
        "Terrain exported successfully.",
        || service::export_terrain(&src, &dst, is_glb),
        |(v, t), log| {
            log.log(&format!(
                "[+] Exported terrain heightmap: {:?} ({} vertices, {} triangles)",
                dst, v, t
            ))
        },
    );
}

pub fn handle_direct_collision_export(
    ui_handle: &slint::Weak<AppWindow>,
    logger: &UiLogger,
    src: PathBuf,
    dst: PathBuf,
) {
    run_direct_action(
        ui_handle,
        logger,
        &format!("Exporting collision from {:?}", src),
        "Collision exported to 3D GLB successfully.",
        || service::export_collision_glb(&src, &dst),
        |size, log| {
            log.log(&format!(
                "[+] Exported 3D collision boxes: {:?} ({} bytes)",
                dst, size
            ))
        },
    );
}

pub fn handle_direct_collision_import(
    ui_handle: &slint::Weak<AppWindow>,
    logger: &UiLogger,
    chunk_target: PathBuf,
    glb_src: PathBuf,
) {
    run_direct_action(
        ui_handle,
        logger,
        &format!(
            "Injecting GLB collision {:?} into {:?}",
            glb_src, chunk_target
        ),
        "Collision chunk updated.",
        || service::import_collision_glb(&chunk_target, &glb_src),
        |_, log| {
            log.log(&format!(
                "[+] Updated collision chunk {:?} from {:?}",
                chunk_target, glb_src
            ))
        },
    );
}
