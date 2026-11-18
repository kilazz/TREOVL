use std::fs;
use std::path::PathBuf;

use crate::AppWindow;
use treovl_core::utils::logger::UiLogger;

use super::run_direct_action;
pub fn handle_direct_vpk_to_json(
    ui_handle: &slint::Weak<AppWindow>,
    logger: &UiLogger,
    src: PathBuf,
    dst: PathBuf,
) {
    run_direct_action(
        ui_handle,
        logger,
        &format!("Converting VPK to JSON: {:?}", src),
        "Voice Package converted to JSON successfully.",
        || {
            let data = fs::read(&src)?;
            let json = treovl_core::engine::assets::vpk::export_vpk_to_json(&data)?;
            fs::write(&dst, json.as_bytes())?;
            Ok(dst)
        },
        |out_file, log| {
            log.log(&format!(
                "[+] Converted Voice Package (.debug-vpk) to JSON: {:?}",
                out_file
            ))
        },
    );
}

pub fn handle_direct_json_to_vpk(
    ui_handle: &slint::Weak<AppWindow>,
    logger: &UiLogger,
    src_json: PathBuf,
    baseline_vpk: PathBuf,
    dst: PathBuf,
) {
    run_direct_action(
        ui_handle,
        logger,
        &format!("Compiling JSON to VPK: {:?}", src_json),
        "Voice Package built successfully.",
        || {
            let json = fs::read_to_string(&src_json)?;
            let base = fs::read(&baseline_vpk)?;
            let bin = treovl_core::engine::assets::vpk::import_vpk_from_json(&json, &base)?;
            fs::write(&dst, bin)?;
            Ok(dst)
        },
        |out_file, log| {
            log.log(&format!(
                "[+] Rebuilt Voice Package (.debug-vpk) from JSON: {:?}",
                out_file
            ))
        },
    );
}

pub fn handle_direct_dta_to_json(
    ui_handle: &slint::Weak<AppWindow>,
    logger: &UiLogger,
    src: PathBuf,
    dst: PathBuf,
) {
    run_direct_action(
        ui_handle,
        logger,
        &format!("Converting DTA to JSON: {:?}", src),
        "Successfully converted DTA to JSON.",
        || {
            let data = fs::read(&src)?;
            let stem = src.file_stem().unwrap_or_default().to_string_lossy();
            let json = treovl_core::engine::assets::dta::export_dta_to_json(&data, &stem)?;
            fs::write(&dst, json.as_bytes())?;
            Ok(dst)
        },
        |out_file, log| log.log(&format!("[+] Converted DTA to JSON: {:?}", out_file)),
    );
}

pub fn handle_direct_json_to_dta(
    ui_handle: &slint::Weak<AppWindow>,
    logger: &UiLogger,
    src_json: PathBuf,
    baseline_dta: PathBuf,
    dst: PathBuf,
) {
    run_direct_action(
        ui_handle,
        logger,
        &format!("Compiling JSON to DTA: {:?}", src_json),
        "Successfully built DTA.",
        || {
            let json = fs::read_to_string(&src_json)?;
            let base = fs::read(&baseline_dta)?;
            let bin = treovl_core::engine::assets::dta::import_dta_from_json(&json, &base)?;
            fs::write(&dst, bin)?;
            Ok(dst)
        },
        |out_file, log| log.log(&format!("[+] Rebuilt DTA from JSON: {:?}", out_file)),
    );
}

pub fn handle_direct_env_to_json(
    ui_handle: &slint::Weak<AppWindow>,
    logger: &UiLogger,
    src: PathBuf,
    dst: PathBuf,
) {
    run_direct_action(
        ui_handle,
        logger,
        &format!("Converting ENV to JSON: {:?}", src),
        "Successfully converted ENV to JSON.",
        || {
            let data = fs::read(&src)?;
            let json = treovl_core::engine::assets::environment::export_environment_to_json(&data)?;
            fs::write(&dst, json.as_bytes())?;
            Ok(dst)
        },
        |out_file, log| log.log(&format!("[+] Converted ENV to JSON: {:?}", out_file)),
    );
}

pub fn handle_direct_json_to_env(
    ui_handle: &slint::Weak<AppWindow>,
    logger: &UiLogger,
    src_json: PathBuf,
    baseline_env: PathBuf,
    dst: PathBuf,
) {
    run_direct_action(
        ui_handle,
        logger,
        &format!("Compiling JSON to ENV: {:?}", src_json),
        "Successfully built ENV profile.",
        || {
            let json = fs::read_to_string(&src_json)?;
            let base = fs::read(&baseline_env)?;
            let bin = treovl_core::engine::assets::environment::import_environment_from_json(
                &json, &base,
            )?;
            fs::write(&dst, bin)?;
            Ok(dst)
        },
        |out_file, log| log.log(&format!("[+] Rebuilt ENV from JSON: {:?}", out_file)),
    );
}

pub fn handle_direct_font_to_json(
    ui_handle: &slint::Weak<AppWindow>,
    logger: &UiLogger,
    src: PathBuf,
    dst: PathBuf,
) {
    run_direct_action(
        ui_handle,
        logger,
        &format!("Converting Font CLB to JSON: {:?}", src),
        "Font collection exported to JSON.",
        || {
            let data = fs::read(&src)?;
            let json = treovl_core::engine::assets::ui_sprite::export_ui_sprite_collection(&data)?;
            fs::write(&dst, json.as_bytes())?;
            Ok(dst)
        },
        |out_file, log| {
            log.log(&format!(
                "[+] Exported UI Font / Sprite collection to JSON: {:?}",
                out_file
            ))
        },
    );
}

pub fn handle_direct_json_to_font(
    ui_handle: &slint::Weak<AppWindow>,
    logger: &UiLogger,
    src_json: PathBuf,
    dst: PathBuf,
) {
    run_direct_action(
        ui_handle,
        logger,
        &format!("Compiling JSON to Font CLB: {:?}", src_json),
        "Font collection built.",
        || {
            let json = fs::read_to_string(&src_json)?;
            let bin = treovl_core::engine::assets::ui_sprite::import_ui_sprite_collection(&json)?;
            fs::write(&dst, bin)?;
            Ok(dst)
        },
        |out_file, log| log.log(&format!("[+] Rebuilt Font CLB collection: {:?}", out_file)),
    );
}
