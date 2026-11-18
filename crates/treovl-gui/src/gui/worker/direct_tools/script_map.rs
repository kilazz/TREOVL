use std::path::PathBuf;

use crate::AppWindow;
use treovl_core::engine::service;
use treovl_core::utils::logger::UiLogger;

use super::run_direct_action;
pub fn handle_decompile_8ld_direct(
    ui_handle: &slint::Weak<AppWindow>,
    logger: &UiLogger,
    src: PathBuf,
    dst: PathBuf,
) {
    run_direct_action(
        ui_handle,
        logger,
        &format!("Extracting XML from .8ld: {:?}", src),
        "XML extracted successfully.",
        || service::decompile_8ld_file(&src, &dst),
        |out_file, log| {
            log.log(&format!(
                "[+] Successfully extracted XML to: {:?}",
                out_file
            ))
        },
    );
}

pub fn handle_compile_8ld_direct(
    ui_handle: &slint::Weak<AppWindow>,
    logger: &UiLogger,
    src: PathBuf,
    dst: PathBuf,
) {
    run_direct_action(
        ui_handle,
        logger,
        &format!("Compiling XML to .8ld: {:?}", src),
        "XML compiled to .8ld successfully.",
        || service::compile_8ld_file(&src, &dst),
        |out_file, log| {
            log.log(&format!(
                "[+] Successfully compiled to .8ld: {:?}",
                out_file
            ))
        },
    );
}

pub fn handle_decompile_8ld_batch(
    ui_handle: &slint::Weak<AppWindow>,
    logger: &UiLogger,
    src_dir: PathBuf,
    dst_dir: PathBuf,
) {
    run_direct_action(
        ui_handle,
        logger,
        &format!("Batch extracting .8ld files from: {:?}", src_dir),
        "Batch XML extraction complete.",
        || service::batch_decompile_8ld(&src_dir, &dst_dir),
        |count, log| {
            log.log(&format!(
                "[+] Successfully converted {} files to XML in {:?}",
                count, dst_dir
            ))
        },
    );
}

pub fn handle_compile_8ld_batch(
    ui_handle: &slint::Weak<AppWindow>,
    logger: &UiLogger,
    src_dir: PathBuf,
    dst_dir: PathBuf,
) {
    run_direct_action(
        ui_handle,
        logger,
        &format!("Batch compiling XML files from: {:?}", src_dir),
        "Batch 8LD compilation complete.",
        || service::batch_compile_8ld(&src_dir, &dst_dir),
        |count, log| {
            log.log(&format!(
                "[+] Successfully converted {} files to .8ld in {:?}",
                count, dst_dir
            ))
        },
    );
}
