//! Real GUI commands: file dialogs, conversions, validators and edits.
use std::path::{Path, PathBuf};

use crate::state::*;
pub(crate) fn chunk_rel_path(path: &Path, project_dir: &Path) -> Option<String> {
    let rel = path.strip_prefix(project_dir).unwrap_or(path);
    let parts: Vec<String> = rel
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect();
    parts
        .iter()
        .position(|p| p == "data")
        .map(|i| parts[i..].join("/"))
}

/// Pick the source chunk: prefer the selected resource when it looks relevant,
/// otherwise let the user choose a file.
pub(crate) fn pick_source(app: &App, kind_hint: &str, exts: &[&str]) -> Option<PathBuf> {
    if let Some(idx) = app.selected
        && let Some(r) = app.resources.get(idx)
        && r.kind_name.to_lowercase().contains(kind_hint)
    {
        return Some(PathBuf::from(&r.path));
    }
    let mut dialog = rfd::FileDialog::new();
    if let Some(dir) = &app.project_dir {
        dialog = dialog.set_directory(dir);
    }
    dialog.add_filter("Source chunk", exts).pick_file()
}

/// Pick the target chunk for an import operation.
pub(crate) fn pick_target(app: &App, kind_hint: &str, exts: &[&str]) -> Option<PathBuf> {
    pick_source(app, kind_hint, exts)
}

pub(crate) fn save_dialog(name: &str, ext: &str) -> Option<PathBuf> {
    rfd::FileDialog::new()
        .set_file_name(name)
        .add_filter(ext, &[ext])
        .save_file()
}

/// Viewport display settings (Blender-style shading / overlays / gizmos).
impl App {
    pub(crate) fn perform_action(&mut self, action: GuiAction) {
        use treovl_core::engine::container::authoring::{add_container, add_leaf};
        use treovl_core::engine::container::project::unpack_archive_with_options;
        use treovl_core::engine::container::sync::clean_rebuild_project;
        use treovl_core::engine::mods::ModManager;

        match action {
            GuiAction::OpenAssetsFolder => {
                if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                    self.open_project(dir);
                }
            }
            GuiAction::CleanRebuild => {
                let Some(dir) = self.project_dir.clone() else {
                    self.log("[!] No project loaded");
                    return;
                };
                let (tx, rx) = std::sync::mpsc::channel();
                self.worker_rx = Some(rx);
                self.is_busy = true;
                self.progress_value = 0.0;
                self.progress_label = "Clean rebuild".into();
                std::thread::spawn(move || {
                    let _ = tx.send(WorkerMsg::Progress(0.25, "Restoring chunks".into()));
                    match clean_rebuild_project(&dir) {
                        Ok(n) => {
                            let _ = tx.send(WorkerMsg::Done(format!(
                                "[+] Clean rebuild: {n} chunks restored"
                            )));
                        }
                        Err(e) => {
                            let _ = tx.send(WorkerMsg::Error(format!("Clean rebuild failed: {e}")));
                        }
                    }
                });
            }
            GuiAction::MassUnpack => {
                let Some(src) = rfd::FileDialog::new().pick_folder() else {
                    return;
                };
                let Some(dst) = rfd::FileDialog::new().pick_folder() else {
                    return;
                };
                let (tx, rx) = std::sync::mpsc::channel();
                self.worker_rx = Some(rx);
                self.is_busy = true;
                self.progress_value = 0.0;
                self.progress_label = "Mass unpack".into();
                std::thread::spawn(move || {
                    let archives: Vec<PathBuf> = std::fs::read_dir(&src)
                        .into_iter()
                        .flatten()
                        .flatten()
                        .map(|e| e.path())
                        .filter(|p| {
                            matches!(
                                p.extension()
                                    .and_then(|e| e.to_str())
                                    .unwrap_or("")
                                    .to_lowercase()
                                    .as_str(),
                                "prp" | "psp" | "omp"
                            )
                        })
                        .collect();
                    let total = archives.len().max(1);
                    let mut chunks = 0usize;
                    let mut failed = 0usize;
                    for (i, path) in archives.iter().enumerate() {
                        let _ = tx.send(WorkerMsg::Progress(
                            i as f32 / total as f32,
                            format!(
                                "Unpacking {}",
                                path.file_name().unwrap_or_default().to_string_lossy()
                            ),
                        ));
                        let stem = path
                            .file_stem()
                            .map(|s| s.to_string_lossy().into_owned())
                            .unwrap_or_else(|| "archive".into());
                        let out = dst.join(stem);
                        if let Err(e) = std::fs::create_dir_all(&out) {
                            let _ = tx.send(WorkerMsg::Error(format!(
                                "Cannot create {}: {e}",
                                out.display()
                            )));
                            failed += 1;
                            continue;
                        }
                        let progress = |p: f32, label: &str| {
                            let _ = tx.send(WorkerMsg::Progress(
                                (i as f32 + p) / total as f32,
                                label.to_string(),
                            ));
                        };
                        match unpack_archive_with_options(path, &out, Some(&progress), false) {
                            Ok((count, _)) => chunks += count,
                            Err(e) => {
                                failed += 1;
                                let _ = tx.send(WorkerMsg::Error(format!(
                                    "Unpack {} failed: {e}",
                                    path.display()
                                )));
                            }
                        }
                    }
                    let _ = tx.send(WorkerMsg::Progress(1.0, "Finalizing".into()));
                    let _ = tx.send(WorkerMsg::Done(format!(
                        "[+] Mass unpack done: {chunks} chunks, {failed} failed"
                    )));
                    if let Some(first) = std::fs::read_dir(&dst)
                        .ok()
                        .and_then(|mut it| it.next())
                        .and_then(|e| e.ok())
                        .map(|e| e.path())
                    {
                        let _ = tx.send(WorkerMsg::OpenProject(first));
                    }
                });
            }
            GuiAction::AddLeaf { parent, id } => {
                let Some(dir) = self.project_dir.clone() else {
                    self.log("[!] No project loaded");
                    return;
                };
                let Some(src) = rfd::FileDialog::new()
                    .add_filter("Raw chunk", &["bin"])
                    .pick_file()
                else {
                    return;
                };
                match add_leaf(&dir, &src, &parent, id) {
                    Ok(node) => {
                        self.log(format!("[+] Added leaf {node} from {}", src.display()));
                        self.refresh_after_edit();
                    }
                    Err(e) => self.log(format!("[!] Add leaf failed: {e}")),
                }
            }
            GuiAction::AddContainer { parent, id } => {
                let Some(dir) = self.project_dir.clone() else {
                    self.log("[!] No project loaded");
                    return;
                };
                match add_container(&dir, &parent, id) {
                    Ok(node) => {
                        self.log(format!("[+] Added container {node}"));
                        self.refresh_after_edit();
                    }
                    Err(e) => self.log(format!("[!] Add container failed: {e}")),
                }
            }
            GuiAction::GenerateFaceFxDumps => {
                use treovl_facefx::facefx_animation::{
                    parse_facefx_animation_set, split_animation_set,
                };
                let Some(dump) = rfd::FileDialog::new()
                    .add_filter("FaceFX dump", &["json", "facefx"])
                    .pick_file()
                else {
                    return;
                };
                let Ok(bytes) = std::fs::read(&dump) else {
                    self.log("[!] Cannot read dump");
                    return;
                };
                let set = match parse_facefx_animation_set(&bytes) {
                    Ok(s) => s,
                    Err(e) => {
                        self.log(format!("[!] Bad FaceFX dump: {e}"));
                        return;
                    }
                };
                let out_dir = rfd::FileDialog::new()
                    .pick_folder()
                    .unwrap_or_else(|| dump.parent().map(Path::to_path_buf).unwrap_or_default());
                let stem = dump
                    .file_stem()
                    .map(|s| s.to_string_lossy().trim_end_matches(".facefx").to_string())
                    .unwrap_or_else(|| "facefx".into());
                match split_animation_set(&set, &out_dir, &stem) {
                    Ok(files) => self.log(format!(
                        "[+] Generated {} FaceFX dumps -> {}",
                        files.len(),
                        out_dir.display()
                    )),
                    Err(e) => self.log(format!("[!] FaceFX dump split failed: {e}")),
                }
            }
            GuiAction::CreatePatch => {
                let Some(base) = rfd::FileDialog::new().pick_folder() else {
                    return;
                };
                let Some(mod_dir) = rfd::FileDialog::new().pick_folder() else {
                    return;
                };
                let Some(out) = save_dialog("patch.json", "json") else {
                    return;
                };
                match treovl_core::utils::diff::create_diff(&base, &mod_dir, &out) {
                    Ok(n) => self.log(format!("[+] Patch with {n} changes -> {}", out.display())),
                    Err(e) => self.log(format!("[!] Create patch failed: {e}")),
                }
            }
            GuiAction::ApplyPatch => {
                let Some(dir) = self.project_dir.clone() else {
                    self.log("[!] No project loaded");
                    return;
                };
                let Some(patch) = rfd::FileDialog::new()
                    .add_filter("Patch", &["json"])
                    .pick_file()
                else {
                    return;
                };
                match treovl_core::utils::diff::apply_patch(&dir, &patch) {
                    Ok(n) => {
                        self.log(format!("[+] Applied {n} patch changes"));
                        self.refresh_after_edit();
                    }
                    Err(e) => self.log(format!("[!] Apply patch failed: {e}")),
                }
            }
            GuiAction::ApplyMod { id } => {
                let Some(dir) = self.project_dir.clone() else {
                    self.log("[!] No project loaded");
                    return;
                };
                let mods_dir = dir.join("mods");
                match ModManager::new(mods_dir).apply_mod(&dir, &id) {
                    Ok(_) => {
                        self.log(format!("[+] Applied mod '{id}'"));
                        self.refresh_after_edit();
                    }
                    Err(e) => self.log(format!("[!] Apply mod failed: {e}")),
                }
            }
            GuiAction::ApplyProfile => {
                let Some(dir) = self.project_dir.clone() else {
                    self.log("[!] No project loaded");
                    return;
                };
                let profile = ModManager::load_profile(&dir);
                let mods_dir = dir.join("mods");
                match ModManager::new(mods_dir).apply_profile(&dir, &profile) {
                    Ok(_) => {
                        self.log(format!(
                            "[+] Applied mod profile ({} mods)",
                            profile.mods.len()
                        ));
                        self.refresh_after_edit();
                    }
                    Err(e) => self.log(format!("[!] Apply profile failed: {e}")),
                }
            }
            GuiAction::RevertMod { id } => {
                let Some(dir) = self.project_dir.clone() else {
                    self.log("[!] No project loaded");
                    return;
                };
                let mods_dir = dir.join("mods");
                match ModManager::new(mods_dir).revert_mod(&dir, &id) {
                    Ok(_) => {
                        self.log(format!("[+] Reverted mod '{id}'"));
                        self.refresh_after_edit();
                    }
                    Err(e) => self.log(format!("[!] Revert mod failed: {e}")),
                }
            }
            GuiAction::PackageMod => {
                let Some(mod_dir) = rfd::FileDialog::new().pick_folder() else {
                    return;
                };
                let Some(out) = save_dialog("mod.pmod", "pmod") else {
                    return;
                };
                let mods_dir = self.project_dir.clone().unwrap_or_default().join("mods");
                match ModManager::new(mods_dir).package_mod(&mod_dir, &out) {
                    Ok(_) => self.log(format!("[+] Packaged mod -> {}", out.display())),
                    Err(e) => self.log(format!("[!] Package mod failed: {e}")),
                }
            }
            GuiAction::InstallModPackage => {
                let Some(dir) = self.project_dir.clone() else {
                    self.log("[!] No project loaded");
                    return;
                };
                let Some(pkg) = rfd::FileDialog::new()
                    .add_filter("Mod package", &["pmod", "zip", "bin"])
                    .pick_file()
                else {
                    return;
                };
                let mods_dir = dir.join("mods");
                match ModManager::new(mods_dir).install_mod_package(&dir, &pkg) {
                    Ok(_) => {
                        self.log(format!("[+] Installed mod package {}", pkg.display()));
                        self.refresh_after_edit();
                    }
                    Err(e) => self.log(format!("[!] Install mod failed: {e}")),
                }
            }
            GuiAction::Convert { tab, idx } => self.perform_convert(tab, idx),
            GuiAction::ExportImage => self.export_texture_image(),
            GuiAction::ReplaceImage => self.replace_texture_image(),
            GuiAction::ValidateChunk => self.validate_selected_chunk(),
            GuiAction::DumpTagTree => self.dump_selected_tag_tree(),
            GuiAction::ResetVanilla => self.reset_selected_to_vanilla(),
            GuiAction::LoadFaceFx { index, name, json } => {
                self.viewport.facefx_anim = index;
                match self.scene.as_mut() {
                    Some(s) => match s.load_animation(json.as_bytes(), true) {
                        Ok(_) => self.log(format!("[+] Playing FaceFX clip {index}: {name}")),
                        Err(e) => self.log(format!("[!] FaceFX clip load failed: {e}")),
                    },
                    None => self.log(format!("[+] Selected FaceFX clip {index}: {name}")),
                }
            }
            GuiAction::UpdateTransform => {
                if let Some(i) = self.active_entity {
                    let name = self
                        .entities
                        .get(i)
                        .map(|e| e.name.clone())
                        .unwrap_or_default();
                    if let Some(e) = self.entities.get_mut(i) {
                        e.transform = self.transform;
                    }
                    self.log(format!("[+] Transform applied to {name}"));
                } else {
                    self.log("[*] Transform stored as default scene transform");
                }
            }
            GuiAction::ToggleComposite { enabled } => {
                use treovl_core::engine::project::load_mesh_with_smart_texture;
                if enabled {
                    let Some(dir) = self.project_dir.clone() else {
                        self.log("[!] No project loaded");
                        return;
                    };
                    let meshes_dir = dir.join("edit/meshes");
                    let mut glbs: Vec<PathBuf> = std::fs::read_dir(&meshes_dir)
                        .into_iter()
                        .flatten()
                        .flatten()
                        .map(|e| e.path())
                        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("glb"))
                        .collect();
                    glbs.sort();
                    let mut parts = Vec::new();
                    let mut skipped = 0usize;
                    for glb in &glbs {
                        let stem = glb
                            .file_stem()
                            .map(|s| s.to_string_lossy().into_owned())
                            .unwrap_or_default();
                        if stem.ends_with("_MASTER_RIG") {
                            continue;
                        }
                        // Exported names here have no `_chunk_` suffix, so map
                        // each GLB back to its original chunk through the
                        // scanned resource list (keeps the skin palette).
                        let chunk = self.resources.iter().find(|r| {
                            let name = r
                                .display_name
                                .split('.')
                                .next()
                                .unwrap_or("")
                                .trim_end_matches(".glb");
                            name == stem
                        });
                        let bytes = chunk
                            .and_then(|r| std::fs::read(&r.path).ok())
                            .or_else(|| std::fs::read(glb).ok());
                        match bytes.and_then(|b| {
                            load_mesh_with_smart_texture(&b, &stem, Some(&dir))
                        }) {
                            Some(part) => parts.push(part),
                            None => skipped += 1,
                        }
                    }
                    if parts.len() > 1 {
                        let count = parts.len();
                        if let Some(s) = self.scene.as_mut() {
                            s.set_composite(parts);
                        }
                        self.log(format!(
                            "[+] Composite mesh: {count} parts assembled ({skipped} skipped)"
                        ));
                    } else {
                        self.log(format!(
                            "[!] Composite needs >1 part (found {}, skipped {skipped})",
                            parts.len()
                        ));
                    }
                } else if let Some(s) = self.scene.as_mut() {
                    s.clear_composite();
                    self.log("[*] Composite view disabled");
                }
            }
            GuiAction::SelectRig(index) => {
                self.rig_cache.selected = index;
                if let Some(rig) = self.rig_cache.rigs.get(index) {
                    self.log(format!(
                        "[+] Selected rig '{}' ({} bones)",
                        rig.name,
                        rig.bones.len()
                    ));
                }
            }
            GuiAction::LoadAnim(path) => {
                let json = path.extension().and_then(|e| e.to_str()) == Some("json");
                if let Ok(bytes) = std::fs::read(&path)
                    && let Some(s) = self.scene.as_mut()
                {
                    match s.load_animation(&bytes, json) {
                        Ok(name) => self.log(format!("[+] Loaded animation: {name}")),
                        Err(e) => self.log(format!("[!] Animation load failed: {e}")),
                    }
                }
            }
        }
    }

    /// Dispatch one toolbox button to a real conversion operation.
    pub(crate) fn perform_convert(&mut self, tab: usize, idx: usize) {
        use treovl_core::engine::assets;
        use treovl_core::engine::service::compile::{compile_8ld_file, decompile_8ld_file};

        let spec = match (tab, idx) {
            (0, 0) => "l8ld_export",
            (0, 1) => "l8ld_import",
            (0, 2) => "vpk_export",
            (0, 3) => "vpk_import",
            (0, 4) => "l8ld_batch_export",
            (0, 5) => "l8ld_batch_import",
            (1, 0) => "dta_export",
            (1, 1) => "dta_import",
            (1, 2) => "env_export",
            (1, 3) => "env_import",
            (2, 0) => "unpack",
            (2, 1) => "pack",
            (2, 2) => "pack_map",
            (2, 3) => "mesh_glb",
            (2, 4) => "mesh_obj",
            (2, 5) => "mesh_import",
            (2, 6) => "terrain_glb",
            (3, 0) => "collision_export",
            (3, 1) => "collision_import",
            (3, 2) => "font_export",
            (3, 3) => "font_import",
            (4, 0) => "texture_export",
            (4, 1) => "texture_import",
            (4, 2) => "audio_export",
            (4, 3) => "audio_import",
            _ => return,
        };

        // Read the source chunk bytes for the usual export operations.
        let read_src = |app: &Self, hint: &str, exts: &[&str]| -> Option<(PathBuf, Vec<u8>)> {
            let p = pick_source(app, hint, exts)?;
            std::fs::read(&p).ok().map(|b| (p, b))
        };
        let save_json = |name: &str, text: &str| {
            if let Some(out) = save_dialog(name, "json") {
                match std::fs::write(&out, text.as_bytes()) {
                    Ok(_) => format!("[+] Exported -> {}", out.display()),
                    Err(e) => format!("[!] Export failed: {e}"),
                }
            } else {
                "[*] Export cancelled".to_string()
            }
        };
        let save_bytes = |name: &str, ext: &str, data: &[u8]| {
            if let Some(out) = save_dialog(name, ext) {
                match std::fs::write(&out, data) {
                    Ok(_) => format!("[+] Exported -> {}", out.display()),
                    Err(e) => format!("[!] Export failed: {e}"),
                }
            } else {
                "[*] Export cancelled".to_string()
            }
        };

        match spec {
            "unpack" => {
                self.pending_unpack = Some(true);
                self.log("[*] Choose an archive and destination folder");
            }
            "pack" | "pack_map" => {
                let Some(dir) = self.project_dir.clone() else {
                    self.log("[!] No project loaded");
                    return;
                };
                let ext = if spec == "pack_map" { "omp" } else { "prp" };
                let name = format!("packed.{ext}");
                if let Some(out) = save_dialog(&name, ext) {
                    let (tx, rx) = std::sync::mpsc::channel();
                    self.worker_rx = Some(rx);
                    self.is_busy = true;
                    self.progress_value = 0.0;
                    self.progress_label = "Pack project".into();
                    std::thread::spawn(move || {
                        let progress = |p: f32, label: &str| {
                            let _ = tx.send(WorkerMsg::Progress(p, label.to_string()));
                        };
                        match treovl_core::engine::container::project::pack_archive_with_progress(
                            &dir,
                            &out,
                            0,
                            Some(&progress),
                        ) {
                            Ok(n) => {
                                let _ = tx.send(WorkerMsg::Done(format!(
                                    "[+] Packed {n} bytes -> {}",
                                    out.display()
                                )));
                            }
                            Err(e) => {
                                let _ = tx.send(WorkerMsg::Error(format!("Pack failed: {e}")));
                            }
                        }
                    });
                }
            }
            "l8ld_export" => {
                let Some(src) = pick_source(self, "8ld", &["8ld", "bin"]) else {
                    return;
                };
                let stem = src
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "script".into());
                if let Some(out) = save_dialog(&format!("{stem}.xml"), "xml") {
                    match decompile_8ld_file(&src, &out) {
                        Ok(p) => self.log(format!("[+] Decompiled 8LD -> {}", p.display())),
                        Err(e) => self.log(format!("[!] 8LD export failed: {e}")),
                    }
                }
            }
            "l8ld_import" => {
                let Some(xml) = rfd::FileDialog::new()
                    .add_filter("XML", &["xml"])
                    .pick_file()
                else {
                    return;
                };
                let Some(target) = pick_target(self, "8ld", &["bin"]) else {
                    return;
                };
                match compile_8ld_file(&xml, &target) {
                    Ok(p) => self.log(format!("[+] Compiled 8LD -> {}", p.display())),
                    Err(e) => self.log(format!("[!] 8LD import failed: {e}")),
                }
            }
            "l8ld_batch_export" | "l8ld_batch_import" => {
                let Some(src) = rfd::FileDialog::new().pick_folder() else {
                    return;
                };
                let Some(dst) = rfd::FileDialog::new().pick_folder() else {
                    return;
                };
                let export = spec.ends_with("export");
                let mut count = 0usize;
                let mut errors = 0usize;
                if let Ok(entries) = std::fs::read_dir(&src) {
                    for entry in entries.flatten() {
                        let p = entry.path();
                        let ext = p
                            .extension()
                            .and_then(|e| e.to_str())
                            .unwrap_or("")
                            .to_lowercase();
                        let stem = p
                            .file_stem()
                            .map(|s| s.to_string_lossy().into_owned())
                            .unwrap_or_default();
                        let result = if export && ext == "8ld" {
                            decompile_8ld_file(&p, &dst.join(format!("{stem}.xml"))).map(|_| ())
                        } else if !export && ext == "xml" {
                            compile_8ld_file(&p, &dst.join(format!("{stem}.8ld"))).map(|_| ())
                        } else {
                            continue;
                        };
                        match result {
                            Ok(_) => count += 1,
                            Err(_) => errors += 1,
                        }
                    }
                }
                self.log(format!("[+] 8LD batch: {count} files, {errors} errors"));
            }
            "vpk_export" => {
                if let Some((p, bytes)) = read_src(self, "vpk", &["bin"]) {
                    let name = format!(
                        "{}.json",
                        p.file_stem()
                            .map(|s| s.to_string_lossy())
                            .unwrap_or("vpk".into())
                    );
                    match assets::media::vpk::export_vpk_to_json(&bytes) {
                        Ok(j) => self.log(save_json(&name, &j)),
                        Err(e) => self.log(format!("[!] VPK export failed: {e}")),
                    }
                }
            }
            "vpk_import" => {
                let Some(json) = rfd::FileDialog::new()
                    .add_filter("JSON", &["json"])
                    .pick_file()
                else {
                    return;
                };
                let Some(target) = pick_target(self, "vpk", &["bin"]) else {
                    return;
                };
                let Ok(text) = std::fs::read_to_string(&json) else {
                    return;
                };
                let Ok(baseline) = std::fs::read(&target) else {
                    return;
                };
                match assets::media::vpk::import_vpk_from_json(&text, &baseline) {
                    Ok(b) => match self.write_chunk(&target, &b) {
                        Ok(_) => self.log(format!("[+] Imported VPK -> {}", target.display())),
                        Err(e) => self.log(format!("[!] Write failed: {e}")),
                    },
                    Err(e) => self.log(format!("[!] VPK import failed: {e}")),
                }
            }
            "dta_export" | "env_export" => {
                let hint = if spec == "dta_export" {
                    "dta"
                } else {
                    "environment"
                };
                if let Some((p, bytes)) = read_src(self, hint, &["bin"]) {
                    let stem = p
                        .file_stem()
                        .map(|s| s.to_string_lossy().into_owned())
                        .unwrap_or_else(|| "asset".into());
                    let name = format!("{stem}.json");
                    let result = if spec == "dta_export" {
                        assets::world::dta::export_dta_to_json(&bytes, &stem)
                    } else {
                        assets::world::environment::export_environment_to_json(&bytes)
                    };
                    match result {
                        Ok(j) => self.log(save_json(&name, &j)),
                        Err(e) => self.log(format!("[!] Export failed: {e}")),
                    }
                }
            }
            "dta_import" | "env_import" => {
                let Some(json) = rfd::FileDialog::new()
                    .add_filter("JSON", &["json"])
                    .pick_file()
                else {
                    return;
                };
                let hint = if spec == "dta_import" {
                    "dta"
                } else {
                    "environment"
                };
                let Some(target) = pick_target(self, hint, &["bin"]) else {
                    return;
                };
                let (Ok(text), Ok(baseline)) =
                    (std::fs::read_to_string(&json), std::fs::read(&target))
                else {
                    return;
                };
                let result = if spec == "dta_import" {
                    assets::world::dta::import_dta_from_json(&text, &baseline)
                } else {
                    assets::world::environment::import_environment_from_json(&text, &baseline)
                };
                match result {
                    Ok(b) => match self.write_chunk(&target, &b) {
                        Ok(_) => self.log(format!("[+] Imported -> {}", target.display())),
                        Err(e) => self.log(format!("[!] Write failed: {e}")),
                    },
                    Err(e) => self.log(format!("[!] Import failed: {e}")),
                }
            }
            "mesh_glb" | "mesh_obj" => {
                if let Some((p, bytes)) = read_src(self, "mesh", &["bin"]) {
                    let stem = p
                        .file_stem()
                        .map(|s| s.to_string_lossy().into_owned())
                        .unwrap_or_else(|| "mesh".into());
                    if spec == "mesh_glb" {
                        match assets::mesh::io_gltf::export_mesh_to_glb(&bytes) {
                            Ok((glb, stats)) => {
                                self.log(save_bytes(&format!("{stem}.glb"), "glb", &glb));
                                self.log(format!(
                                    "[+] Mesh stats: {} vertices, {} triangles",
                                    stats.vertex_count, stats.triangle_count
                                ));
                            }
                            Err(e) => self.log(format!("[!] GLB export failed: {e}")),
                        }
                    } else {
                        match assets::mesh::io_obj::export_mesh_to_obj(&bytes) {
                            Ok((obj, stats)) => {
                                self.log(save_bytes(&format!("{stem}.obj"), "obj", obj.as_bytes()));
                                self.log(format!(
                                    "[+] Mesh stats: {} vertices, {} triangles",
                                    stats.vertex_count, stats.triangle_count
                                ));
                            }
                            Err(e) => self.log(format!("[!] OBJ export failed: {e}")),
                        }
                    }
                }
            }
            "mesh_import" | "terrain_glb" => {
                if spec == "terrain_glb" {
                    if let Some((p, bytes)) = read_src(self, "terrain", &["bin"]) {
                        match assets::world::terrain::export_terrain_to_glb(&bytes) {
                            Ok((glb, v, t)) => {
                                let stem = p
                                    .file_stem()
                                    .map(|s| s.to_string_lossy().into_owned())
                                    .unwrap_or_else(|| "terrain".into());
                                self.log(save_bytes(&format!("{stem}.glb"), "glb", &glb));
                                self.log(format!("[+] Terrain: {v} vertices, {t} triangles"));
                            }
                            Err(e) => self.log(format!("[!] Terrain export failed: {e}")),
                        }
                    }
                    return;
                }
                let Some(src) = rfd::FileDialog::new()
                    .add_filter("3D model", &["glb", "obj"])
                    .pick_file()
                else {
                    return;
                };
                let Some(target) = pick_target(self, "mesh", &["bin"]) else {
                    return;
                };
                let Ok(baseline) = std::fs::read(&target) else {
                    return;
                };
                let is_glb = src.extension().and_then(|e| e.to_str()) == Some("glb");
                let result = if is_glb {
                    std::fs::read(&src)
                        .ok()
                        .and_then(|g| assets::mesh::io_gltf::import_glb_to_mesh(&baseline, &g).ok())
                } else {
                    std::fs::read_to_string(&src)
                        .ok()
                        .and_then(|o| assets::mesh::io_obj::import_obj_to_mesh(&baseline, &o).ok())
                };
                match result {
                    Some(b) => match self.write_chunk(&target, &b) {
                        Ok(_) => self.log(format!("[+] Injected 3D -> {}", target.display())),
                        Err(e) => self.log(format!("[!] Write failed: {e}")),
                    },
                    None => self.log("[!] 3D injection failed"),
                }
            }
            "collision_export" => {
                if let Some((p, bytes)) = read_src(self, "collision", &["bin"]) {
                    match assets::collision::export_collision_to_glb(&bytes) {
                        Ok(glb) => {
                            let stem = p
                                .file_stem()
                                .map(|s| s.to_string_lossy().into_owned())
                                .unwrap_or_else(|| "collision".into());
                            self.log(save_bytes(&format!("{stem}.glb"), "glb", &glb));
                        }
                        Err(e) => self.log(format!("[!] Collision export failed: {e}")),
                    }
                }
            }
            "collision_import" => {
                let Some(glb) = rfd::FileDialog::new()
                    .add_filter("GLB", &["glb"])
                    .pick_file()
                else {
                    return;
                };
                let Some(target) = pick_target(self, "collision", &["bin"]) else {
                    return;
                };
                if let Ok(g) = std::fs::read(&glb) {
                    match assets::collision::import_collision_from_glb(&g) {
                        Ok(b2) => match self.write_chunk(&target, &b2) {
                            Ok(_) => {
                                self.log(format!("[+] Injected collision -> {}", target.display()))
                            }
                            Err(e) => self.log(format!("[!] Write failed: {e}")),
                        },
                        Err(e) => self.log(format!("[!] Collision import failed: {e}")),
                    }
                }
            }
            "font_export" => {
                if let Some((p, bytes)) = read_src(self, "font", &["bin"]) {
                    match assets::ui::font::export_font_to_json(&bytes) {
                        Ok(j) => {
                            let stem = p
                                .file_stem()
                                .map(|s| s.to_string_lossy().into_owned())
                                .unwrap_or_else(|| "font".into());
                            self.log(save_json(&format!("{stem}.json"), &j));
                        }
                        Err(e) => self.log(format!("[!] Font export failed: {e}")),
                    }
                }
            }
            "font_import" => {
                let Some(json) = rfd::FileDialog::new()
                    .add_filter("JSON", &["json"])
                    .pick_file()
                else {
                    return;
                };
                let Some(target) = pick_target(self, "font", &["bin"]) else {
                    return;
                };
                if let (Ok(text), Ok(baseline)) =
                    (std::fs::read_to_string(&json), std::fs::read(&target))
                {
                    match assets::ui::font::import_font_from_json(&text, &baseline) {
                        Ok(b) => match self.write_chunk(&target, &b) {
                            Ok(_) => self.log(format!("[+] Imported font -> {}", target.display())),
                            Err(e) => self.log(format!("[!] Write failed: {e}")),
                        },
                        Err(e) => self.log(format!("[!] Font import failed: {e}")),
                    }
                }
            }
            "texture_export" => self.export_texture_dds(),
            "texture_import" => self.replace_texture_image(),
            "audio_export" => {
                if let Some((p, bytes)) = read_src(self, "sound", &["bin"]) {
                    match assets::media::audio::export_wav(&bytes) {
                        Ok(wav) => {
                            let stem = p
                                .file_stem()
                                .map(|s| s.to_string_lossy().into_owned())
                                .unwrap_or_else(|| "audio".into());
                            self.log(save_bytes(&format!("{stem}.wav"), "wav", &wav));
                        }
                        Err(e) => self.log(format!("[!] WAV export failed: {e}")),
                    }
                }
            }
            "audio_import" => {
                let Some(wav) = rfd::FileDialog::new()
                    .add_filter("WAV", &["wav"])
                    .pick_file()
                else {
                    return;
                };
                let Some(target) = pick_target(self, "sound", &["bin"]) else {
                    return;
                };
                if let (Ok(w), Ok(b)) = (std::fs::read(&wav), std::fs::read(&target)) {
                    match assets::media::audio::replace_wav(&b, &w) {
                        Ok(b2) => match self.write_chunk(&target, &b2) {
                            Ok(_) => self.log(format!("[+] Injected WAV -> {}", target.display())),
                            Err(e) => self.log(format!("[!] Write failed: {e}")),
                        },
                        Err(e) => self.log(format!("[!] WAV import failed: {e}")),
                    }
                }
            }
            _ => {}
        }
    }

    // ---- Texture inspector actions ---------------------------------------

    pub(crate) fn texture_chunk_path(&self) -> Option<PathBuf> {
        if let Some(p) = self.selected_chunk() {
            let kind = self
                .selected
                .and_then(|i| self.resources.get(i))
                .map(|r| r.kind_name.to_lowercase())
                .unwrap_or_default();
            if kind.contains("texture") || p.extension().and_then(|e| e.to_str()) == Some("bin") {
                return Some(p);
            }
        }
        rfd::FileDialog::new()
            .add_filter("Texture chunk", &["bin", "dds", "tga"])
            .pick_file()
    }

    pub(crate) fn export_texture_dds(&mut self) {
        let Some(path) = self.texture_chunk_path() else {
            return;
        };
        let Ok(bytes) = std::fs::read(&path) else {
            return;
        };
        match treovl_core::engine::assets::texture::export_to_dds(&bytes) {
            Ok(data) => {
                let is_tga = bytes.len() >= 4 && &bytes[..4] == b"\x98\x00\x41\x00";
                let ext = if is_tga { "tga" } else { "dds" };
                let stem = path
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "texture".into());
                if let Some(out) = save_dialog(&format!("{stem}.{ext}"), ext) {
                    match std::fs::write(&out, &data) {
                        Ok(_) => self.log(format!("[+] Exported texture -> {}", out.display())),
                        Err(e) => self.log(format!("[!] Export failed: {e}")),
                    }
                }
            }
            Err(e) => self.log(format!("[!] Texture export failed: {e}")),
        }
    }

    pub(crate) fn export_texture_image(&mut self) {
        let Some(path) = self.texture_chunk_path() else {
            return;
        };
        let Ok(bytes) = std::fs::read(&path) else {
            return;
        };
        use treovl_core::engine::assets::texture::parse_texture_chunk;
        use treovl_core::utils::dds_decoder::decode_to_rgba;
        let tex = match parse_texture_chunk(&bytes) {
            Ok(t) => t,
            Err(e) => {
                self.log(format!("[!] Texture parse failed: {e}"));
                return;
            }
        };
        let rgba = decode_to_rgba(tex.width, tex.height, tex.format, &tex.pixel_data);
        let png = treovl_core::utils::png::encode_rgba_to_png(tex.width, tex.height, &rgba);
        match png {
            Ok(data) => {
                let stem = path
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "texture".into());
                if let Some(out) = save_dialog(&format!("{stem}.png"), "png") {
                    match std::fs::write(&out, &data) {
                        Ok(_) => self.log(format!("[+] Exported image -> {}", out.display())),
                        Err(e) => self.log(format!("[!] Export failed: {e}")),
                    }
                }
            }
            Err(e) => self.log(format!("[!] PNG encode failed: {e}")),
        }
    }

    pub(crate) fn replace_texture_image(&mut self) {
        let Some(target) = self.texture_chunk_path() else {
            return;
        };
        let Some(image) = rfd::FileDialog::new()
            .add_filter("DDS / TGA / PNG", &["dds", "tga", "png"])
            .pick_file()
        else {
            return;
        };
        let (Ok(chunk), Ok(img)) = (std::fs::read(&target), std::fs::read(&image)) else {
            return;
        };
        // PNG is converted to an uncompressed DDS, which the chunk importer
        // accepts for both 2D and cubemap textures.
        let img = if image.extension().and_then(|e| e.to_str()) == Some("png") {
            match crate::png_decode::decode_png(&img) {
                Ok((w, h, rgba)) => {
                    use treovl_core::utils::dds_decoder::TextureFormat;
                    use treovl_core::utils::dds_encoder::generate_dds_header;
                    let mut dds =
                        generate_dds_header(w, h, TextureFormat::UncompressedRGBA, 1, false);
                    dds.extend_from_slice(&rgba);
                    dds
                }
                Err(e) => {
                    self.log(format!("[!] PNG decode failed: {e}"));
                    return;
                }
            }
        } else {
            img
        };
        match treovl_core::engine::assets::texture::replace_texture_in_chunk(&chunk, &img) {
            Ok(new_chunk) => match self.write_chunk(&target, &new_chunk) {
                Ok(_) => {
                    self.log(format!("[+] Replaced texture -> {}", target.display()));
                    self.tex_preview.pending = None;
                    self.refresh_after_edit();
                }
                Err(e) => self.log(format!("[!] Write failed: {e}")),
            },
            Err(e) => self.log(format!("[!] Texture replace failed: {e}")),
        }
    }

    pub(crate) fn validate_selected_chunk(&mut self) {
        let Some(path) = self.selected_chunk() else {
            self.log("[!] Select a resource first");
            return;
        };
        let Ok(bytes) = std::fs::read(&path) else {
            return;
        };
        match treovl_core::engine::container::validator::validate_container(&bytes) {
            Some(r) => self.log(format!(
                "[?] {} | {} bytes | {} elements | roundtrip={} | issues={} | unknown tags={}",
                r.type_id_hex,
                r.file_len,
                r.element_count,
                r.roundtrip_ok,
                r.issues.len(),
                r.unknown_tags.len()
            )),
            None => self.log("[!] Not a typed container chunk"),
        }
    }

    pub(crate) fn dump_selected_tag_tree(&mut self) {
        let Some(path) = self.selected_chunk() else {
            self.log("[!] Select a resource first");
            return;
        };
        let Ok(bytes) = std::fs::read(&path) else {
            return;
        };
        use treovl_core::engine::container::validator::{build_tag_tree, tag_tree_dump};
        match build_tag_tree(&bytes).map(|t| tag_tree_dump(&t, Some(200))) {
            Some(dump) => {
                for line in dump.lines().take(200) {
                    self.log(line.to_string());
                }
            }
            None => self.log("[!] Cannot build tag tree for this chunk"),
        }
    }

    pub(crate) fn reset_selected_to_vanilla(&mut self) {
        let (Some(dir), Some(path)) = (self.project_dir.clone(), self.selected_chunk()) else {
            self.log("[!] No project or selection");
            return;
        };
        let Some(name) = path.file_name().map(|s| s.to_string_lossy().into_owned()) else {
            return;
        };
        let Some(rel) = chunk_rel_path(&path, &dir) else {
            self.log("[!] Chunk is outside project data/");
            return;
        };
        match treovl_core::engine::container::baseline::restore_chunk_at(&dir, &rel, &name) {
            Ok(_) => {
                self.log(format!("[+] Restored vanilla chunk: {name}"));
                self.tex_preview.pending = None;
                self.refresh_after_edit();
            }
            Err(e) => self.log(format!("[!] Reset failed: {e}")),
        }
    }
}
