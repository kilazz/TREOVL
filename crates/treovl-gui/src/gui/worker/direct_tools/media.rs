use std::path::PathBuf;

use crate::AppWindow;
use treovl_core::engine::service;
use treovl_core::utils::logger::UiLogger;

use super::run_direct_action;
pub fn handle_direct_texture_export(
    ui_handle: &slint::Weak<AppWindow>,
    logger: &UiLogger,
    src: PathBuf,
    dst: PathBuf,
) {
    run_direct_action(
        ui_handle,
        logger,
        &format!("Exporting texture from {:?}", src),
        "Texture exported successfully.",
        || service::export_texture(&src, &dst),
        |_, log| log.log(&format!("[+] Exported texture chunk to: {:?}", dst)),
    );
}

pub fn handle_direct_texture_import(
    ui_handle: &slint::Weak<AppWindow>,
    logger: &UiLogger,
    chunk_target: PathBuf,
    img_src: PathBuf,
) {
    run_direct_action(
        ui_handle,
        logger,
        &format!("Injecting texture {:?} into {:?}", img_src, chunk_target),
        "Texture chunk updated.",
        || service::import_texture(&chunk_target, &img_src),
        |_, log| {
            log.log(&format!(
                "[+] Updated texture chunk {:?} from {:?}",
                chunk_target, img_src
            ))
        },
    );
}

pub fn handle_direct_audio_export(
    ui_handle: &slint::Weak<AppWindow>,
    logger: &UiLogger,
    src: PathBuf,
    dst: PathBuf,
) {
    run_direct_action(
        ui_handle,
        logger,
        &format!("Exporting audio from {:?}", src),
        "Audio exported successfully.",
        || service::export_audio(&src, &dst),
        |_, log| log.log(&format!("[+] Exported audio chunk to WAV: {:?}", dst)),
    );
}

pub fn handle_direct_audio_import(
    ui_handle: &slint::Weak<AppWindow>,
    logger: &UiLogger,
    chunk_target: PathBuf,
    wav_src: PathBuf,
) {
    run_direct_action(
        ui_handle,
        logger,
        &format!("Injecting audio {:?} into {:?}", wav_src, chunk_target),
        "Audio chunk updated.",
        || service::import_audio(&chunk_target, &wav_src),
        |_, log| {
            log.log(&format!(
                "[+] Updated audio chunk {:?} from {:?}",
                chunk_target, wav_src
            ))
        },
    );
}
