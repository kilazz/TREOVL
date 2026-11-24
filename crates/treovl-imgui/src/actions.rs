//! GUI action handlers split by domain.
use crate::scene::CharacterPart;
use crate::state::*;
use std::path::{Path, PathBuf};

/// Convert an absolute chunk path into the `data/...` relative form expected
/// by `native_edit::write_leaf_bytes` (so pack will not revert the edit).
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
    crate::dialogs::pick_file_in(app.project_dir.as_deref(), "Source chunk", exts)
}

pub(crate) fn pick_target(app: &App, kind_hint: &str, exts: &[&str]) -> Option<PathBuf> {
    pick_source(app, kind_hint, exts)
}

pub(crate) fn save_dialog(name: &str, ext: &str) -> Option<PathBuf> {
    crate::dialogs::save_file(name, ext)
}

/// Build a character part from an unpacked resource entry.
fn part_from_resource(app: &App, resource: &ResourceEntry) -> Option<CharacterPart> {
    use treovl_core::engine::project::load_mesh_with_smart_texture;
    let project = app.project_dir.as_deref()?;
    let bytes = std::fs::read(&resource.path).ok()?;
    let stem = resource
        .display_name
        .split('.')
        .next()
        .unwrap_or(&resource.display_name)
        .to_owned();
    let mesh = load_mesh_with_smart_texture(&bytes, &stem, Some(project))?;
    let mesh_path = Path::new(&resource.path)
        .strip_prefix(project)
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .unwrap_or_else(|_| resource.path.clone());
    Some(CharacterPart {
        name: resource.display_name.clone(),
        mesh_path,
        mesh,
        rig: None,
        rig_name: String::new(),
        enabled: true,
    })
}

/// Load an animation clip from a JSON dump or a raw PRP animation chunk.
fn load_clip_file(
    path: &Path,
) -> anyhow::Result<treovl_core::engine::assets::animation::AnimationClip> {
    use treovl_core::engine::assets::animation::parse_animation_clip;
    let bytes = std::fs::read(path)?;
    if path.extension().and_then(|e| e.to_str()) == Some("json") {
        Ok(serde_json::from_slice(&bytes)?)
    } else {
        Ok(parse_animation_clip(&bytes)?)
    }
}

mod conversions;
mod facefx_ops;
mod mods_ops;
mod texture_ops;

impl App {
    /// Scan `edit/meshes` for exported character parts and load them with
    /// their original chunk palettes and smart textures.
    pub(crate) fn auto_character_parts(&self) -> Vec<CharacterPart> {
        use treovl_core::engine::project::load_mesh_with_smart_texture;
        let Some(dir) = self.project_dir.as_deref() else {
            return Vec::new();
        };
        let mut parts = Vec::new();
        // Prefer the actor's explicit mesh_bindings from the PRP identity
        // index. Only fall back to a global GLB scan when no actor is chosen.
        if let Some(ch) = self.selected_character
            && let Some(info) = self.character_index.characters.get(ch)
        {
            use treovl_core::engine::project::normalize_asset_tag;
            let meshes_dir = dir.join("edit/meshes");
            for binding in &info.mesh_parts {
                let key = normalize_asset_tag(&binding.part_name);
                let resource = self.resources.iter().find(|r| {
                    let stem = r.display_name.split('.').next().unwrap_or(&r.display_name);
                    normalize_asset_tag(stem) == key
                });
                let bytes = resource
                    .and_then(|r| std::fs::read(&r.path).ok())
                    .or_else(|| {
                        std::fs::read(meshes_dir.join(format!("{}.glb", binding.part_name))).ok()
                    });
                let Some(mesh) = bytes
                    .and_then(|b| load_mesh_with_smart_texture(&b, &binding.part_name, Some(dir)))
                else {
                    continue;
                };
                let mesh_path = resource
                    .map(|r| {
                        Path::new(&r.path)
                            .strip_prefix(dir)
                            .map(|p| p.to_string_lossy().replace('\\', "/"))
                            .unwrap_or_else(|_| r.path.clone())
                    })
                    .unwrap_or_else(|| format!("edit/meshes/{}.glb", binding.part_name));
                parts.push(CharacterPart {
                    name: binding.part_name.clone(),
                    mesh_path,
                    mesh,
                    rig: None,
                    rig_name: String::new(),
                    enabled: true,
                });
            }
            return parts;
        }

        let meshes_dir = dir.join("edit/meshes");
        let mut glbs: Vec<PathBuf> = std::fs::read_dir(&meshes_dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("glb"))
            .collect();
        glbs.sort();
        for glb in &glbs {
            let stem = glb
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            if stem.ends_with("_MASTER_RIG") {
                continue;
            }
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
            let Some(mesh) = bytes.and_then(|b| load_mesh_with_smart_texture(&b, &stem, Some(dir)))
            else {
                continue;
            };
            let mesh_path = glb
                .strip_prefix(dir)
                .map(|p| p.to_string_lossy().replace('\\', "/"))
                .unwrap_or_else(|_| glb.to_string_lossy().into_owned());
            parts.push(CharacterPart {
                name: stem,
                mesh_path,
                mesh,
                rig: None,
                rig_name: String::new(),
                enabled: true,
            });
        }
        parts
    }

    pub(crate) fn perform_action(&mut self, action: GuiAction) {
        use treovl_core::engine::container::authoring::{add_container, add_leaf};
        use treovl_core::engine::container::project::unpack_archive_with_options;
        use treovl_core::engine::container::sync::clean_rebuild_project;

        match action {
            GuiAction::OpenAssetsFolder => {
                if let Some(dir) = crate::dialogs::pick_folder() {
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
                let Some(src) = crate::dialogs::pick_folder() else {
                    return;
                };
                let Some(dst) = crate::dialogs::pick_folder() else {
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
            GuiAction::GenerateFaceFxDumps => self.generate_facefx_dumps(),
            GuiAction::CreatePatch => self.create_patch(),
            GuiAction::ApplyPatch => self.apply_patch(),
            GuiAction::ApplyMod { id } => self.apply_mod(id),
            GuiAction::ApplyProfile => self.apply_profile(),
            GuiAction::RevertMod { id } => self.revert_mod(id),
            GuiAction::PackageMod => self.package_mod(),
            GuiAction::InstallModPackage => self.install_mod_package(),
            GuiAction::Convert { tab, idx } => self.perform_convert(tab, idx),
            GuiAction::ExportImage => self.export_texture_image(),
            GuiAction::ReplaceImage => self.replace_texture_image(),
            GuiAction::ValidateChunk => self.validate_selected_chunk(),
            GuiAction::DumpTagTree => self.dump_selected_tag_tree(),
            GuiAction::ResetVanilla => self.reset_selected_to_vanilla(),
            GuiAction::LoadFaceFx { index, name, json } => {
                self.viewport.facefx_anim = index;
                match self.scene.as_mut() {
                    Some(s) => match s.load_face_animation(json.as_bytes(), true) {
                        Ok(_) => self.log(format!("[+] Playing FaceFX clip {index}: {name}")),
                        Err(e) => self.log(format!("[!] FaceFX clip load failed: {e}")),
                    },
                    None => self.log(format!("[+] Selected FaceFX clip {index}: {name}")),
                }
            }
            GuiAction::LoadHdri(path) => match std::fs::read(&path) {
                Ok(bytes) => match self.scene.as_mut() {
                    Some(s) => match s.load_hdri(&bytes) {
                        Ok(info) => self.log(format!("[+] {info}: {}", path.display())),
                        Err(e) => self.log(format!("[!] HDRI failed: {e}")),
                    },
                    None => self.log("[!] No scene"),
                },
                Err(e) => self.log(format!("[!] Cannot read HDRI: {e}")),
            },
            GuiAction::LoadDemoHdri => {
                const DEMO: &[u8] =
                    include_bytes!("../../../crates/treovl-render/shaders/hdri/studio_sky.hdr");
                if let Some(s) = self.scene.as_mut() {
                    match s.load_hdri(DEMO) {
                        Ok(info) => self.log(format!("[+] {info} (demo studio sky)")),
                        Err(e) => self.log(format!("[!] Demo HDRI failed: {e}")),
                    }
                }
            }
            GuiAction::ClearHdri => {
                if let Some(s) = self.scene.as_mut() {
                    s.clear_hdri();
                    self.log("[*] HDRI cleared");
                }
            }
            GuiAction::SetFontScale(scale) => {
                self.imgui.style_mut().set_font_scale_main(scale);
            }
            GuiAction::NlaLoadClip { track } => {
                let Some(path) = crate::dialogs::pick_file("Animation clip", &["bin", "json"])
                else {
                    return;
                };
                match load_clip_file(&path) {
                    Ok(clip) => {
                        let name = clip.name.clone();
                        if let Some(s) = self.scene.as_mut() {
                            if let Some(t) = s.nla_tracks_mut().get_mut(track) {
                                t.clip = Some(clip);
                                t.offset = 0.0;
                                t.time_scale = 1.0;
                                t.muted = false;
                            }
                            s.set_time(0.0);
                            s.nla_touch();
                            self.log(format!("[+] NLA track {track}: loaded {name}"));
                        }
                    }
                    Err(e) => self.log(format!("[!] NLA clip load failed: {e}")),
                }
            }
            GuiAction::NlaSetWeight { track, weight } => {
                if let Some(s) = self.scene.as_mut() {
                    if let Some(t) = s.nla_tracks_mut().get_mut(track) {
                        t.weight = weight.clamp(0.0, 1.0);
                    }
                    s.nla_touch();
                }
            }
            GuiAction::NlaSetBlend { track, blend } => {
                if let Some(s) = self.scene.as_mut() {
                    if let Some(t) = s.nla_tracks_mut().get_mut(track) {
                        t.blend = blend;
                    }
                    s.nla_touch();
                }
            }
            GuiAction::NlaToggleMute(track) => {
                if let Some(s) = self.scene.as_mut() {
                    if let Some(t) = s.nla_tracks_mut().get_mut(track) {
                        t.muted = !t.muted;
                    }
                    s.nla_touch();
                }
            }
            GuiAction::NlaToggleSolo(track) => {
                if let Some(s) = self.scene.as_mut() {
                    if let Some(t) = s.nla_tracks_mut().get_mut(track) {
                        t.solo = !t.solo;
                    }
                    s.nla_touch();
                }
            }
            GuiAction::NlaSetOffset { track, offset } => {
                if let Some(s) = self.scene.as_mut() {
                    if let Some(t) = s.nla_tracks_mut().get_mut(track) {
                        t.offset = offset.max(0.0);
                    }
                    s.nla_touch();
                }
            }
            GuiAction::NlaSetScale { track, scale } => {
                if let Some(s) = self.scene.as_mut() {
                    if let Some(t) = s.nla_tracks_mut().get_mut(track) {
                        t.time_scale = scale.clamp(0.1, 4.0);
                    }
                    s.nla_touch();
                }
            }
            GuiAction::NlaSetFade {
                track,
                fade_in,
                fade_out,
            } => {
                if let Some(s) = self.scene.as_mut() {
                    if let Some(t) = s.nla_tracks_mut().get_mut(track) {
                        t.fade_in = fade_in.max(0.0);
                        t.fade_out = fade_out.max(0.0);
                    }
                    s.nla_touch();
                }
            }
            GuiAction::NlaAddTrack => {
                if let Some(s) = self.scene.as_mut() {
                    let id = s.nla_tracks().len() as u64;
                    let color = [0.35, 0.7 + (id % 3) as f32 * 0.12, 0.85, 1.0];
                    s.nla_tracks_mut().push(NlaTrack::new(id, "Track", color));
                    s.nla_touch();
                }
            }
            GuiAction::NlaRemoveTrack(track) => {
                if let Some(s) = self.scene.as_mut()
                    && track >= 2
                {
                    s.nla_tracks_mut().remove(track);
                    s.nla_touch();
                }
            }
            GuiAction::TogglePlay => {
                if let Some(s) = self.scene.as_mut() {
                    s.toggle_play();
                }
            }
            GuiAction::SetTime(t) => {
                if let Some(s) = self.scene.as_mut() {
                    s.set_time(t);
                }
            }
            GuiAction::NlaSetInfluenceKey {
                track,
                index,
                time,
                value,
            } => {
                if let Some(s) = self.scene.as_mut() {
                    if let Some(t) = s.nla_tracks_mut().get_mut(track) {
                        t.set_influence_key(index, time, value);
                    }
                    s.nla_touch();
                }
            }
            GuiAction::NlaAddInfluenceKey { track, time, value } => {
                if let Some(s) = self.scene.as_mut() {
                    if let Some(t) = s.nla_tracks_mut().get_mut(track) {
                        t.add_influence_key(time, value);
                    }
                    s.nla_touch();
                }
            }
            GuiAction::NlaRemoveInfluenceKey { track, index } => {
                if let Some(s) = self.scene.as_mut() {
                    if let Some(t) = s.nla_tracks_mut().get_mut(track)
                        && index < t.influence_keys.len()
                    {
                        t.influence_keys.remove(index);
                    }
                    s.nla_touch();
                }
            }
            GuiAction::NlaClearInfluenceKeys(track) => {
                if let Some(s) = self.scene.as_mut() {
                    if let Some(t) = s.nla_tracks_mut().get_mut(track) {
                        t.influence_keys.clear();
                    }
                    s.nla_touch();
                }
            }
            GuiAction::CharacterAddPart => {
                let Some(index) = self.selected else {
                    self.log("[!] Select a Mesh resource first");
                    return;
                };
                let Some(part) = self
                    .resources
                    .get(index)
                    .and_then(|r| part_from_resource(self, r))
                else {
                    self.log("[!] Selected resource is not a usable mesh");
                    return;
                };
                let name = part.name.clone();
                if let Some(s) = self.scene.as_mut() {
                    s.add_part(part);
                }
                self.log(format!("[+] Character part added: {name}"));
            }
            GuiAction::CharacterRemovePart(index) => {
                if let Some(s) = self.scene.as_mut() {
                    s.remove_part(index);
                }
            }
            GuiAction::CharacterMovePart { index, up } => {
                if let Some(s) = self.scene.as_mut() {
                    s.move_part(index, up);
                }
            }
            GuiAction::CharacterSetPartEnabled { index, enabled } => {
                if let Some(s) = self.scene.as_mut() {
                    s.set_part_enabled(index, enabled);
                }
            }
            GuiAction::CharacterSetPartRig { index, rig_index } => {
                let rig = rig_index.and_then(|i| self.rig_cache.rigs.get(i));
                let (bones, name) = rig
                    .map(|r| (Some(r.bones.clone()), r.name.clone()))
                    .unwrap_or((None, String::new()));
                if let Some(s) = self.scene.as_mut() {
                    s.set_part_rig(index, bones, name.clone());
                }
                self.log(format!(
                    "[+] Part {index} rig: {}",
                    if name.is_empty() { "default" } else { &name }
                ));
            }
            GuiAction::CharacterAutoAssemble => {
                let parts = self.auto_character_parts();
                if parts.len() > 1 {
                    let count = parts.len();
                    if let Some(s) = self.scene.as_mut() {
                        s.set_parts(parts);
                    }
                    self.log(format!("[+] Character: {count} parts assembled"));
                } else {
                    self.log("[!] Auto-assemble found no exported parts");
                }
            }
            GuiAction::CharacterClear => {
                if let Some(s) = self.scene.as_mut() {
                    s.clear_parts();
                }
                self.log("[*] Character stack cleared");
            }
            GuiAction::CharacterSavePreset { name } => {
                let Some(dir) = self.project_dir.as_deref() else {
                    self.log("[!] No project loaded");
                    return;
                };
                let Some(s) = self.scene.as_ref() else {
                    self.log("[!] No scene");
                    return;
                };
                let default_rig = self
                    .rig_cache
                    .rigs
                    .get(self.rig_cache.selected)
                    .map(|r| r.name.clone())
                    .unwrap_or_default();
                let character = self
                    .selected_character
                    .and_then(|i| self.character_index.characters.get(i));
                let preset = CharacterPreset {
                    name: name.clone(),
                    character_id: character.map(|c| c.id.clone()).unwrap_or_default(),
                    source_prp: self
                        .project_dir
                        .as_ref()
                        .and_then(|p| p.file_name())
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default(),
                    default_rig,
                    parts: s
                        .character_parts()
                        .iter()
                        .map(|p| CharacterPartRef {
                            name: p.name.clone(),
                            mesh_path: p.mesh_path.clone(),
                            rig_name: p.rig_name.clone(),
                            enabled: p.enabled,
                        })
                        .collect(),
                };
                let out_dir = dir.join("edit/characters");
                if let Err(e) = std::fs::create_dir_all(&out_dir) {
                    self.log(format!("[!] Cannot create characters dir: {e}"));
                    return;
                }
                let path = out_dir.join(format!("{name}.json"));
                match serde_json::to_string_pretty(&preset) {
                    Ok(json) => match std::fs::write(&path, json) {
                        Ok(()) => {
                            self.log(format!("[+] Character preset saved: {}", path.display()))
                        }
                        Err(e) => self.log(format!("[!] Preset write failed: {e}")),
                    },
                    Err(e) => self.log(format!("[!] Preset serialize failed: {e}")),
                }
            }
            GuiAction::CharacterLoadPreset { path } => {
                let Some(dir) = self.project_dir.as_deref() else {
                    self.log("[!] No project loaded");
                    return;
                };
                let preset: CharacterPreset = match std::fs::read(&path)
                    .ok()
                    .and_then(|b| serde_json::from_slice(&b).ok())
                {
                    Some(p) => p,
                    None => {
                        self.log("[!] Cannot read character preset");
                        return;
                    }
                };
                use treovl_core::engine::project::load_mesh_with_smart_texture;
                let mut parts = Vec::new();
                for pref in &preset.parts {
                    let mesh_path = Path::new(&pref.mesh_path);
                    let full = if mesh_path.is_absolute() {
                        mesh_path.to_path_buf()
                    } else {
                        dir.join(mesh_path)
                    };
                    let Some(bytes) = std::fs::read(&full).ok() else {
                        self.log(format!("[!] Missing part mesh: {}", full.display()));
                        continue;
                    };
                    let stem = Path::new(&pref.mesh_path)
                        .file_stem()
                        .map(|s| s.to_string_lossy().into_owned())
                        .unwrap_or_else(|| pref.name.clone());
                    let Some(mesh) = load_mesh_with_smart_texture(&bytes, &stem, Some(dir)) else {
                        continue;
                    };
                    let rig = if pref.rig_name.is_empty() {
                        None
                    } else {
                        self.rig_cache
                            .rigs
                            .iter()
                            .find(|r| r.name == pref.rig_name)
                            .map(|r| r.bones.clone())
                    };
                    parts.push(CharacterPart {
                        name: pref.name.clone(),
                        mesh_path: pref.mesh_path.clone(),
                        mesh,
                        rig,
                        rig_name: pref.rig_name.clone(),
                        enabled: pref.enabled,
                    });
                }
                if let Some(s) = self.scene.as_mut() {
                    s.set_parts(parts);
                }
                self.log(format!("[+] Character preset loaded: {}", preset.name));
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
            GuiAction::LoadCollision { path } => {
                match std::fs::read(&path) {
                    Ok(bytes) => {
                        if let Some(s) = self.scene.as_mut() {
                            let count = s.load_collision(&bytes);
                            if count == 0 {
                                self.log("[!] No collision boxes found in chunk");
                            } else {
                                self.log(format!("[+] Loaded {count} collision/proxy boxes"));
                            }
                        }
                    }
                    Err(e) => self.log(format!("[!] Cannot read collision chunk: {e}")),
                }
            }
            GuiAction::ToggleCollision => {
                if let Some(s) = self.scene.as_mut() {
                    if s.collision_count() == 0 {
                        self.log("[!] No collision data loaded — use 'Load chunk...'");
                        return;
                    }
                    let visible = !s.collision_visible();
                    s.set_collision_visible(visible);
                    self.log(format!(
                        "[*] Collision display {}",
                        if visible { "on" } else { "off" }
                    ));
                }
            }
            GuiAction::ClearCollision => {
                if let Some(s) = self.scene.as_mut() {
                    s.clear_collision();
                }
                self.log("[*] Collision overlay cleared");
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
}

#[cfg(test)]
mod tests {
    use super::chunk_rel_path;
    use std::path::{Path, PathBuf};

    #[test]
    fn maps_absolute_chunk_to_data_relative() {
        let project = Path::new(r"E:\Games\Overlord\Resources\zzzzzzzz");
        let path = project.join("data/0/26/48/chunk_0055_id0x30.bin");
        assert_eq!(
            chunk_rel_path(&path, project).as_deref(),
            Some("data/0/26/48/chunk_0055_id0x30.bin")
        );
    }

    #[test]
    fn leaves_paths_without_data_component_untouched_for_fallback() {
        let project = PathBuf::from(r"C:\tmp\project");
        let outside = PathBuf::from(r"C:\elsewhere\file.bin");
        assert_eq!(chunk_rel_path(&outside, &project), None);
    }
}
