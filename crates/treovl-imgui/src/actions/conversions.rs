//! Domain-specific GUI action handlers.
use super::*;

impl App {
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
            (1, 4) => "load_hdri",
            (2, 0) => "unpack",
            (2, 1) => "pack",
            (2, 2) => "pack_map",
            (2, 3) => "mesh_glb",
            (2, 4) => "mesh_obj",
            (2, 5) => "mesh_import",
            (2, 6) => "terrain_glb",
            (2, 7) => "load_level",
            (2, 8) => "scan_library",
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
            "load_level" => {
                if let Some(path) = crate::dialogs::pick_file("Overlord Map", &["omp"]) {
                    self.perform_action(GuiAction::LoadLevel { path });
                }
            }
            "scan_library" => {
                if let Some(root) = crate::dialogs::pick_folder() {
                    self.perform_action(GuiAction::ScanAssetLibrary { root });
                }
            }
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
            "load_hdri" => {
                if let Some(path) = crate::dialogs::pick_file("Radiance HDR", &["hdr"]) {
                    match std::fs::read(&path) {
                        Ok(bytes) => match self.scene.as_mut() {
                            Some(s) => match s.load_hdri(&bytes) {
                                Ok(info) => self.log(format!("[+] {info} from {}", path.display())),
                                Err(e) => self.log(format!("[!] HDRI load failed: {e}")),
                            },
                            None => self.log("[!] No scene"),
                        },
                        Err(e) => self.log(format!("[!] Cannot read HDRI: {e}")),
                    }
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
                let Some(src) = crate::dialogs::pick_folder() else {
                    return;
                };
                let Some(dst) = crate::dialogs::pick_folder() else {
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
}
