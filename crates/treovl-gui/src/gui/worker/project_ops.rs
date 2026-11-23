use parking_lot::Mutex;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use slint::{ModelRc, VecModel};

use crate::AppWindow;
use crate::gui::{AppState, resolve_project_dir, scan_project_folder};
use treovl_core::engine::assets::media::facefx_animation::{
    parse_facefx_animation_set, split_animation_set,
};
use treovl_core::engine::assets::media::facefx_type_map::generate_embedded_type_maps;
use treovl_core::utils::logger::UiLogger;

pub fn set_ui_busy(ui_handle: &slint::Weak<AppWindow>, busy: bool, progress: f32, label: &str) {
    let ui_h = ui_handle.clone();
    let lbl = label.to_string();
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(ui) = ui_h.upgrade() {
            ui.set_is_busy(busy);
            ui.set_progress_value(progress);
            ui.set_progress_label(lbl.into());
        }
    });
}

pub fn set_ui_status(ui_handle: &slint::Weak<AppWindow>, status_msg: &'static str, is_error: bool) {
    let ui_h = ui_handle.clone();
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(ui) = ui_h.upgrade() {
            ui.set_is_busy(false);
            ui.set_status_is_error(is_error);
            ui.set_status_msg(status_msg.into());
        }
    });
}

pub fn set_ui_error(ui_handle: &slint::Weak<AppWindow>, err_msg: String) {
    let ui_h = ui_handle.clone();
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(ui) = ui_h.upgrade() {
            ui.set_is_busy(false);
            ui.set_status_is_error(true);
            ui.set_status_msg(err_msg.into());
        }
    });
}

pub fn refresh_project_state(
    ui_handle: &slint::Weak<AppWindow>,
    state: &Arc<Mutex<AppState>>,
    project_dir: &Path,
    status_msg: &'static str,
) {
    let (items, cached, haystacks) = scan_project_folder(project_dir);
    {
        let mut st = state.lock();
        st.project.visible_indices = (0..items.len()).collect();
        st.project.all_cached_assets = cached;
        st.project.all_ui_items = items.clone();
        st.project.all_search_haystack = haystacks;
    }
    let ui_h = ui_handle.clone();
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(ui) = ui_h.upgrade() {
            ui.set_is_busy(false);
            ui.set_asset_list(ModelRc::from(std::rc::Rc::new(VecModel::from(items))));
            ui.set_status_is_error(false);
            ui.set_status_msg(status_msg.into());
        }
    });
}

pub fn handle_unpack_all_archives(
    ui_handle: &slint::Weak<AppWindow>,
    logger: &UiLogger,
    state: &Arc<Mutex<AppState>>,
    src_dir: PathBuf,
    dst_dir: PathBuf,
) {
    set_ui_busy(ui_handle, true, 0.0, "Scanning archives...");
    let mut archives: Vec<PathBuf> = Vec::new();
    if let Ok(entries) = std::fs::read_dir(&src_dir) {
        for e in entries.flatten() {
            let p = e.path();
            if p.is_file() {
                let ext = p
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("")
                    .to_lowercase();
                if ext == "prp" || ext == "zip" {
                    archives.push(p);
                }
            } else if p.is_dir() {
                // recurse one level
                if let Ok(sub) = std::fs::read_dir(&p) {
                    for se in sub.flatten() {
                        let sp = se.path();
                        if sp.is_file() {
                            let ext = sp
                                .extension()
                                .and_then(|e| e.to_str())
                                .unwrap_or("")
                                .to_lowercase();
                            if ext == "prp" || ext == "zip" {
                                archives.push(sp);
                            }
                        }
                    }
                }
            }
        }
    }
    archives.sort();
    logger.log(&format!("[*] Found {} archives to unpack.", archives.len()));
    let total = archives.len().max(1) as f32;
    for (i, src) in archives.iter().enumerate() {
        let name = src.file_stem().unwrap_or_default().to_string_lossy();
        let dst = dst_dir.join(&*name);
        let _ = std::fs::create_dir_all(&dst);
        set_ui_busy(
            ui_handle,
            true,
            i as f32 / total,
            &format!("Unpacking {}...", name),
        );
        match treovl_core::engine::container::project::unpack_archive_with_progress(src, &dst, None)
        {
            Ok((count, info)) => {
                logger.log(&info);
                logger.log(&format!("[+] {} : {} chunks", name, count));
            }
            Err(e) => {
                logger.log(&format!("[!] {} : {}", name, e));
            }
        }
    }
    set_ui_busy(ui_handle, false, 1.0, "Done");
    let _ = state;
}

/// Runs the differential FaceFX probe for one rig so the editor gets a
/// `<rig>.types.json` map without the user invoking the helper by hand.
///
/// The probe script patches one curve weight at a time, dumps the resulting
/// bone poses with `facefx_dump.exe` and derives both the bone mapping and the
/// `type → curve` table. It is non-fatal: if Python or the script is missing the
/// embedded tables for the shipped rigs are still used.
struct ProbeArgs<'a> {
    script: &'a Path,
    python: &'a Path,
    dll: &'a Path,
    helper: &'a Path,
    actor: &'a Path,
    set: &'a Path,
    rig: &'a str,
    out: &'a Path,
    types_out: &'a Path,
}

fn generate_facefx_type_map(logger: &UiLogger, args: &ProbeArgs<'_>) {
    let status = std::process::Command::new(args.python)
        .arg(args.script)
        .arg("--actor")
        .arg(args.actor)
        .arg("--set")
        .arg(args.set)
        .arg("--rig")
        .arg(args.rig)
        .arg("--helper")
        .arg(args.helper)
        .arg("--dll")
        .arg(args.dll)
        .arg("--out")
        .arg(args.out)
        .arg("--types-out")
        .arg(args.types_out)
        .status();
    match status {
        Ok(s) if s.success() => logger.log(&format!("[+] probed type map for {}", args.rig)),
        Ok(s) => logger.log(&format!(
            "[!] type probe failed ({}) for {}",
            s.code().unwrap_or(-1),
            args.rig
        )),
        Err(e) => logger.log(&format!("[!] could not run type probe: {e}")),
    }
}

pub fn handle_generate_facefx_dumps(
    ui_handle: &slint::Weak<AppWindow>,
    logger: &UiLogger,
    project_dir: &Path,
) {
    set_ui_busy(ui_handle, true, 0.0, "Generating FaceFX dumps...");
    let dll_candidates = [
        project_dir.join("bin/FaceFXDLL.dll"),
        PathBuf::from("F:/Dev/Edit/TREOVL/bin/FaceFXDLL.dll"),
    ];
    let dll = dll_candidates.iter().find(|p| p.exists());
    let helper_candidates = [
        PathBuf::from("F:/Dev/Edit/TREOVL/target/i686-pc-windows-msvc/release/facefx_dump.exe"),
        PathBuf::from("F:/Dev/Edit/TREOVL/target/i686-pc-windows-msvc/debug/facefx_dump.exe"),
        PathBuf::from("F:/Dev/Edit/TREOVL/target/debug/facefx_dump.exe"),
    ];
    let helper = helper_candidates.iter().find(|p| p.exists());

    let Some(dll) = dll else {
        logger.log("[!] FaceFXDLL.dll not found.");
        set_ui_error(ui_handle, "FaceFXDLL.dll not found".into());
        return;
    };
    let Some(helper) = helper else {
        logger.log("[!] facefx_dump.exe not found (build for i686 target).");
        set_ui_error(ui_handle, "facefx_dump.exe not found".into());
        return;
    };

    // Optional differential-probe automation: the Python script and interpreter.
    // When both exist, each rig gets a `<rig>.types.json` map automatically.
    let script_candidates = [
        PathBuf::from("F:/Dev/Edit/TREOVL/python/facefx_mapping_probe.py"),
        project_dir.join("python/facefx_mapping_probe.py"),
    ];
    let script = script_candidates.iter().find(|p| p.exists()).cloned();
    let python = ["python", "python3"]
        .iter()
        .find(|p| {
            std::process::Command::new(p)
                .arg("--version")
                .status()
                .is_ok_and(|s| s.success())
        })
        .map(PathBuf::from);

    let face_dir = project_dir.join("edit/facefx");
    let _ = std::fs::create_dir_all(&face_dir);

    // Pair face graphs with animation sets in the same folder.
    let mut face_graphs: Vec<PathBuf> = Vec::new();
    let mut sets: Vec<PathBuf> = Vec::new();
    if let Ok(entries) = std::fs::read_dir(&face_dir) {
        for e in entries.flatten() {
            let p = e.path();
            if p.extension().and_then(|e| e.to_str()) == Some("fxe") {
                let name = p.file_name().unwrap_or_default().to_string_lossy();
                if name.contains("_face") || name.contains("face") {
                    face_graphs.push(p);
                } else {
                    sets.push(p);
                }
            }
        }
    }

    let total = sets.len().max(1) as f32;
    for (i, set) in sets.iter().enumerate() {
        let actor = face_graphs.first().cloned().unwrap_or_else(|| set.clone());
        let out_name = format!(
            "{}.facefx.json",
            set.file_stem().unwrap_or_default().to_string_lossy()
        );
        let out_path = face_dir.join(out_name);
        set_ui_busy(
            ui_handle,
            true,
            i as f32 / total,
            &format!("Dumping {}...", set.display()),
        );
        let status = std::process::Command::new(helper)
            .arg(dll)
            .arg(&actor)
            .arg(set)
            .arg(&out_path)
            .arg("30")
            .status();
        match status {
            Ok(s) if s.success() => {
                logger.log(&format!("[+] dumped {}", out_path.display()));
                // Automatically derive the type → curve map for this rig when the
                // probe toolchain is available (new rigs need no manual step).
                if let (Some(script), Some(python)) = (&script, &python) {
                    let rig = set
                        .file_stem()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned();
                    let mapping_out = face_dir.join(format!("{rig}.mapping.json"));
                    let types_out = face_dir.join(format!("{rig}.types.json"));
                    generate_facefx_type_map(
                        logger,
                        &ProbeArgs {
                            script,
                            python,
                            dll,
                            helper,
                            actor: &actor,
                            set,
                            rig: &rig,
                            out: &mapping_out,
                            types_out: &types_out,
                        },
                    );
                }
                // One JSON per clip keeps the GUI from reparsing a ~100 MB file on every
                // mesh load. The full dump is renamed to `.full` so it is not discovered
                // as a second copy of every clip.
                let split = std::fs::read(&out_path)
                    .map_err(anyhow::Error::from)
                    .and_then(|bytes| parse_facefx_animation_set(&bytes))
                    .and_then(|set| {
                        let mut stem = out_path
                            .file_stem()
                            .map(|s| s.to_string_lossy().into_owned())
                            .unwrap_or_else(|| "facefx".into());
                        if let Some(base) = stem.strip_suffix(".facefx") {
                            stem = base.to_string();
                        }
                        split_animation_set(&set, &face_dir, &stem)
                    });
                match split {
                    Ok(paths) => {
                        logger.log(&format!(
                            "[+] split {} FaceFX clips into {}",
                            paths.len(),
                            face_dir.display()
                        ));
                        let full = out_path.with_extension("full");
                        if let Err(e) = std::fs::rename(&out_path, &full) {
                            logger.log(&format!("[!] could not archive full dump: {e}"));
                        }
                    }
                    Err(e) => {
                        logger.log(&format!("[!] could not split {}: {e}", out_path.display()));
                    }
                }
            }
            Ok(s) => logger.log(&format!(
                "[!] dump failed (code {}) for {}",
                s.code().unwrap_or(-1),
                set.display()
            )),
            Err(e) => logger.log(&format!("[!] failed to run helper: {}", e)),
        }
    }
    set_ui_busy(ui_handle, false, 1.0, "Done");
    logger.log("[*] FaceFX dump generation finished.");
}

pub fn handle_unpack_archive(
    ui_handle: &slint::Weak<AppWindow>,
    logger: &UiLogger,
    state: &Arc<Mutex<AppState>>,
    src: PathBuf,
    dst: PathBuf,
) {
    logger.log(&format!("[*] Unpacking archive: {:?}", src));
    set_ui_busy(ui_handle, true, 0.05, "Opening archive...");

    let ui_prog = ui_handle.clone();
    let progress_cb = move |val: f32, msg: &str| {
        set_ui_busy(&ui_prog, true, val, msg);
    };

    match treovl_core::engine::container::project::unpack_archive_with_progress(
        &src,
        &dst,
        Some(&progress_cb),
    ) {
        Ok((count, info)) => {
            logger.log(&info);
            logger.log(&format!("[+] Unpack complete: {} chunks extracted.", count));
            // Make FaceFX type maps appear automatically for known rigs. This
            // writes <rig>.types.json from the embedded tables without running
            // the expensive differential probe.
            let face_dir = dst.join("edit").join("facefx");
            let maps = generate_embedded_type_maps(&face_dir);
            if !maps.is_empty() {
                logger.log(&format!(
                    "[+] generated FaceFX type maps for: {}",
                    maps.join(", ")
                ));
            }
            let (items, cached, haystacks) = scan_project_folder(&dst);
            {
                let mut st = state.lock();
                st.project.visible_indices = (0..items.len()).collect();
                st.project.all_cached_assets = cached;
                st.project.all_ui_items = items.clone();
                st.project.all_search_haystack = haystacks;
                st.project.current_proj_dir = Some(dst.clone());
            }

            let ui_h = ui_handle.clone();
            let dst_str = dst.to_string_lossy().to_string();
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(ui) = ui_h.upgrade() {
                    ui.set_is_busy(false);
                    ui.set_active_project_dir(dst_str.into());
                    ui.set_asset_list(ModelRc::from(std::rc::Rc::new(VecModel::from(items))));
                    ui.set_status_is_error(false);
                    ui.set_status_msg(format!("Extracted {} items into workspace.", count).into());
                }
            });
        }
        Err(e) => {
            logger.log(&format!("[!] Unpack error: {}", e));
            set_ui_error(ui_handle, format!("Unpack Error: {}", e));
        }
    }
}

pub fn handle_load_project(
    ui_handle: &slint::Weak<AppWindow>,
    logger: &UiLogger,
    state: &Arc<Mutex<AppState>>,
    proj_dir: PathBuf,
) {
    let actual_dir = resolve_project_dir(&proj_dir);
    logger.log(&format!("[*] Loading project from: {:?}", actual_dir));
    set_ui_busy(ui_handle, true, 0.2, "Scanning project resources...");

    if !actual_dir.exists()
        || (!actual_dir.join("data").exists()
            && !actual_dir.join("baseline.prp").exists()
            && !actual_dir.join("project.json").exists())
    {
        logger.log(&format!(
            "[!] Error: {:?} is not a valid project folder (missing project.json or data/)",
            actual_dir
        ));
        set_ui_error(
            ui_handle,
            "Error: Not a valid Overlord project folder!".into(),
        );
        return;
    }

    let (items, cached, haystacks) = scan_project_folder(&actual_dir);
    let total = items.len();
    {
        let mut st = state.lock();
        st.project.visible_indices = (0..items.len()).collect();
        st.project.all_cached_assets = cached;
        st.project.all_ui_items = items.clone();
        st.project.all_search_haystack = haystacks;
        st.project.current_proj_dir = Some(actual_dir.clone());
    }

    logger.log(&format!("[+] Project loaded: {} items found.", total));
    let ui_h = ui_handle.clone();
    let actual_dir_str = actual_dir.to_string_lossy().to_string();
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(ui) = ui_h.upgrade() {
            ui.set_is_busy(false);
            ui.set_active_project_dir(actual_dir_str.into());
            ui.set_selected_index(-1);
            ui.set_active_file_path("".into());
            ui.set_asset_list(ModelRc::from(std::rc::Rc::new(VecModel::from(items))));
            ui.set_status_is_error(false);
            ui.set_status_msg(format!("Loaded {} resources into workspace.", total).into());
        }
    });
}

pub fn handle_clean_rebuild(
    ui_handle: &slint::Weak<AppWindow>,
    logger: &UiLogger,
    state: &Arc<Mutex<AppState>>,
    proj_dir: PathBuf,
) {
    let actual_dir = resolve_project_dir(&proj_dir);
    logger.log(&format!(
        "[*] Performing clean rebuild from baseline.prp: {:?}",
        actual_dir
    ));
    set_ui_busy(ui_handle, true, 0.1, "Restoring baseline chunks...");

    let ui_prog = ui_handle.clone();
    let progress_cb = move |val: f32, msg: &str| {
        set_ui_busy(&ui_prog, true, val, msg);
    };

    match treovl_core::engine::container::sync::clean_rebuild_project_with_progress(
        &actual_dir,
        Some(&progress_cb),
    ) {
        Ok(synced) => {
            logger.log(&format!(
                "[+] Clean rebuild completed: {} assets re-synced.",
                synced
            ));
            refresh_project_state(ui_handle, state, &actual_dir, "Clean rebuild successful!");
        }
        Err(e) => {
            logger.log(&format!("[!] Clean rebuild error: {}", e));
            set_ui_error(ui_handle, format!("Rebuild Error: {}", e));
        }
    }
}

pub fn handle_revert_asset(
    ui_handle: &slint::Weak<AppWindow>,
    logger: &UiLogger,
    state: &Arc<Mutex<AppState>>,
    proj_dir: PathBuf,
    chunk_path: String,
) {
    let actual_dir = resolve_project_dir(&proj_dir);
    logger.log(&format!(
        "[*] Reverting asset to baseline: {:?}",
        chunk_path
    ));
    match treovl_core::engine::container::sync::revert_single_asset(&actual_dir, &chunk_path) {
        Ok(_) => {
            logger.log(&format!(
                "[+] Reverted {:?} to pristine baseline state.",
                chunk_path
            ));
            refresh_project_state(
                ui_handle,
                state,
                &actual_dir,
                "Asset restored from pristine baseline.",
            );
        }
        Err(e) => {
            logger.log(&format!("[!] Revert error: {}", e));
            set_ui_error(ui_handle, format!("Revert Error: {}", e));
        }
    }
}

pub fn handle_pack_archive(
    ui_handle: &slint::Weak<AppWindow>,
    logger: &UiLogger,
    proj_dir: PathBuf,
) {
    let actual_dir = resolve_project_dir(&proj_dir);
    logger.log(&format!("[*] Packing project: {:?}", actual_dir));
    set_ui_busy(ui_handle, true, 0.05, "Preparing package...");

    let ui_prog = ui_handle.clone();
    let progress_cb = move |val: f32, msg: &str| {
        set_ui_busy(&ui_prog, true, val, msg);
    };

    let out = actual_dir.join("rebuilt.prp");
    match treovl_core::engine::container::project::pack_archive_with_progress(
        &actual_dir,
        &out,
        0,
        Some(&progress_cb),
    ) {
        Ok(size) => {
            logger.log(&format!("[+] Pack complete: {:?} ({} bytes)", out, size));
            set_ui_status(
                ui_handle,
                "Archive successfully packed to rebuilt.prp!",
                false,
            );
        }
        Err(e) => {
            logger.log(&format!("[!] Pack error: {}", e));
            set_ui_error(ui_handle, format!("Pack Error: {}", e));
        }
    }
}

pub fn handle_create_patch(
    logger: &UiLogger,
    base_dir: PathBuf,
    mod_dir: PathBuf,
    out_file: PathBuf,
) {
    match treovl_core::utils::diff::create_diff(&base_dir, &mod_dir, &out_file) {
        Ok(count) => logger.log(&format!(
            "[+] Mod patch created: {} modified items tracked.",
            count
        )),
        Err(e) => logger.log(&format!("[!] Patch creation error: {}", e)),
    }
}

pub fn handle_apply_patch(logger: &UiLogger, target_dir: PathBuf, patch_file: PathBuf) {
    match treovl_core::utils::diff::apply_patch(&target_dir, &patch_file) {
        Ok(count) => logger.log(&format!("[+] Patch applied: {} files updated.", count)),
        Err(e) => logger.log(&format!("[!] Patch application error: {}", e)),
    }
}

// ---------------------------------------------------------------------------
// From-scratch project authoring (GUI wrappers over engine::container::authoring)
// ---------------------------------------------------------------------------

pub fn handle_new_project(
    ui_handle: &slint::Weak<AppWindow>,
    logger: &UiLogger,
    state: &Arc<Mutex<AppState>>,
    dir: PathBuf,
    name: String,
) {
    use treovl_core::engine::container::authoring::{NewProjectOptions, new_project};
    let opts = NewProjectOptions {
        name: name.clone(),
        ..Default::default()
    };
    match new_project(&dir, &opts) {
        Ok(_) => {
            logger.log(&format!(
                "[+] Created project '{}' at {}",
                name,
                dir.display()
            ));
            state.lock().project.current_proj_dir = Some(dir.clone());
            refresh_project_state(ui_handle, state, &dir, "New project created.");
        }
        Err(e) => set_ui_error(ui_handle, format!("New project failed: {e}")),
    }
}

pub fn handle_add_leaf(
    ui_handle: &slint::Weak<AppWindow>,
    logger: &UiLogger,
    state: &Arc<Mutex<AppState>>,
    proj_dir: PathBuf,
    bin_file: PathBuf,
    parent: String,
) {
    use treovl_core::engine::container::authoring::add_leaf;
    match add_leaf(&proj_dir, &bin_file, &parent, None) {
        Ok(path) => {
            logger.log(&format!(
                "[+] Added leaf {path} from {}",
                bin_file.display()
            ));
            refresh_project_state(ui_handle, state, &proj_dir, "Leaf added.");
        }
        Err(e) => set_ui_error(ui_handle, format!("Add leaf failed: {e}")),
    }
}

pub fn handle_add_container(
    ui_handle: &slint::Weak<AppWindow>,
    logger: &UiLogger,
    state: &Arc<Mutex<AppState>>,
    proj_dir: PathBuf,
    parent: String,
) {
    use treovl_core::engine::container::authoring::add_container;
    match add_container(&proj_dir, &parent, None) {
        Ok(path) => {
            logger.log(&format!("[+] Added container {path}"));
            refresh_project_state(ui_handle, state, &proj_dir, "Container added.");
        }
        Err(e) => set_ui_error(ui_handle, format!("Add container failed: {e}")),
    }
}
