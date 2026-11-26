//! GUI action handlers split by domain.
use crate::state::*;
use std::path::{Path, PathBuf};

/// Bake an OMP instance transform into a submesh so the renderer can draw it
/// without a per-instance matrix slot.
fn bake_level_transform(
    mesh: &mut treovl_core::engine::project::types::RenderSubmesh,
    inst: &treovl_core::engine::assets::world::map::MapInstance,
) {
    let [qx, qy, qz, qw] = inst.rotation;
    let rotation = glam::Quat::from_xyzw(qx, qy, qz, qw);
    let translation = glam::Vec3::from_array(inst.position);
    let matrix = glam::Mat4::from_rotation_translation(rotation, translation);
    for p in &mut mesh.rest_positions {
        let v = matrix.transform_point3(glam::Vec3::new(p.x, p.y, p.z));
        *p = treovl_core::engine::math::Vector3 {
            x: v.x,
            y: v.y,
            z: v.z,
        };
    }
    for n in &mut mesh.rest_normals {
        let v = matrix.transform_vector3(glam::Vec3::new(n.x, n.y, n.z));
        *n = treovl_core::engine::math::Vector3 {
            x: v.x,
            y: v.y,
            z: v.z,
        };
    }
    mesh.has_skin_data = false;
}

fn chunk_numbers(path: &str) -> Option<(u32, u32)> {
    let stem = Path::new(path).file_stem()?.to_string_lossy();
    let rest = stem.strip_prefix("chunk_")?;
    let mut parts = rest.split('_');
    let index = parts.next()?.parse::<u32>().ok()?;
    let hex = parts.next()?.strip_prefix("id0x")?;
    let id = u32::from_str_radix(hex, 16).ok()?;
    Some((index, id))
}

fn submesh_bounds(mesh: &treovl_core::engine::project::types::RenderSubmesh) -> [[f32; 3]; 2] {
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for p in &mesh.rest_positions {
        let a = [p.x, p.y, p.z];
        for k in 0..3 {
            min[k] = min[k].min(a[k]);
            max[k] = max[k].max(a[k]);
        }
    }
    [min, max]
}

/// Bake a static animation pose into a level part.
///
/// Level instances are drawn from world-space vertices and have no per-instance
/// skin buffer, so the default authored clip is sampled once at load time and
/// applied to the vertices. The part stays static afterwards, but no longer
/// appears in bind pose. `true` means a clip was found and applied.
fn bake_actor_pose(
    library: &treovl_core::engine::project::AssetLibrary,
    mesh: &mut treovl_core::engine::project::types::RenderSubmesh,
    character: &treovl_core::engine::project::CharacterInfo,
) -> bool {
    use treovl_core::engine::assets::animation::{
        compute_skinning_matrices, parse_animation_clip,
    };

    use treovl_core::engine::project::{LibraryKind, normalize_asset_tag};

    let key = normalize_asset_tag(&character.name);
    let mut clip: Option<treovl_core::engine::assets::animation::AnimationClip> = None;
    for asset in library
        .of_kind(LibraryKind::Animation)
        .filter(|asset| {
            let name = normalize_asset_tag(&asset.display_name);
            !key.is_empty() && (name.contains(&key) || key.contains(&name))
        })
        .take(12)
    {
        let Ok(bytes) = std::fs::read(&asset.chunk_path) else {
            continue;
        };
        if let Ok(parsed) = parse_animation_clip(&bytes) {
            clip = Some(parsed);
            break;
        }
    }
    let Some(clip) = clip else {
        return false;
    };
    let out = compute_skinning_matrices(&mesh.bones, &mesh.bones, &clip, 0.0, false);
    if out.matrices.len() != mesh.bones.len() {
        return false;
    }

    for index in 0..mesh.rest_positions.len() {
        let joints = mesh.joints.get(index).copied().unwrap_or_default();
        let weights = mesh.weights.get(index).copied().unwrap_or_default();
        let mut position = glam::Vec3::ZERO;
        let mut normal = glam::Vec3::ZERO;
        let mut total = 0.0f32;
        for (slot, joint) in joints.iter().enumerate() {
            let weight = match slot {
                0 => weights.x,
                1 => weights.y,
                2 => weights.z,
                _ => weights.w,
            };
            if weight <= 0.0 {
                continue;
            }
            let Some(matrix) = out.matrices.get(*joint as usize) else {
                continue;
            };
            let point = mesh.rest_positions[index];
            let norm = mesh.rest_normals[index];
            position += matrix.transform_point3(glam::Vec3::new(point.x, point.y, point.z)) * weight;
            normal +=
                matrix.transform_vector3(glam::Vec3::new(norm.x, norm.y, norm.z)) * weight;
            total += weight;
        }
        if total > 1e-6 {
            position /= total;
            normal /= total;
            mesh.rest_positions[index] = treovl_core::engine::math::Vector3 {
                x: position.x,
                y: position.y,
                z: position.z,
            };
            mesh.rest_normals[index] = treovl_core::engine::math::Vector3 {
                x: normal.x,
                y: normal.y,
                z: normal.z,
            };
        }
    }
    mesh.has_skin_data = false;
    true
}

/// Assemble an OMP actor marker from the mesh bindings of its authored
/// character. Every part is baked into the marker's transform so the renderer
/// can draw it like any other level instance.
fn assemble_actor_parts(
    app: &App,
    inst: &treovl_core::engine::assets::world::map::MapInstance,
    animated: &mut usize,
) -> Vec<crate::scene::LevelPart> {
    use treovl_core::engine::project::load_mesh_with_smart_texture;
    use treovl_core::engine::project::normalize_asset_tag;

    let Some(character) = app
        .asset_library
        .resolve_character(&inst.name, &inst.category, inst.group_name.as_deref())
    else {
        return Vec::new();
    };

    let mut parts = Vec::with_capacity(character.mesh_parts.len());
    for binding in &character.mesh_parts {
        let Some(asset) = app.asset_library.resolve(&binding.part_name, None) else {
            continue;
        };
        let Ok(bytes) = std::fs::read(&asset.chunk_path) else {
            continue;
        };
        let Some(mut mesh) = load_mesh_with_smart_texture(
            &bytes,
            &binding.part_name,
            app.project_dir.as_deref(),
        ) else {
            continue;
        };
        if bake_actor_pose(&app.asset_library, &mut mesh, character) {
            *animated += 1;
        }
        bake_level_transform(&mut mesh, inst);
        let key = normalize_asset_tag(&binding.mesh_path);
        let material_id = app
            .material_table
            .iter()
            .position(|m| {
                let n = normalize_asset_tag(m);
                key.contains(&n) || n.contains(&key)
            })
            .unwrap_or(0);
        parts.push(crate::scene::LevelPart {
            name: format!("{}/{}", inst.name, binding.part_name),
            bounds: submesh_bounds(&mesh),
            mesh,
            material_id,
        });
    }
    parts
}

mod character_ops;
mod collision_ops;
mod conversions;
mod facefx_ops;
mod mods_ops;
mod nla_ops;
mod texture_ops;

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

impl App {
    /// Unpack every RPK referenced by an OMP into `out_root` and index its
    /// chunks by both chunk index and hex id for mesh resolution.
    pub(crate) fn unpack_deps_into(
        &mut self,
        omp_path: &std::path::Path,
        out_root: &std::path::Path,
    ) {
        use treovl_core::engine::assets::world::map::parse_omp_dependencies;
        use treovl_core::engine::container::identity::IdentityMap;
        use treovl_core::engine::container::project::unpack_archive_with_options;
        let Ok(bytes) = std::fs::read(omp_path) else {
            self.log("[!] Cannot read level file");
            return;
        };
        let deps = parse_omp_dependencies(&bytes);
        let parent = omp_path.parent().unwrap_or(std::path::Path::new("."));
        let grandparent = parent.parent().unwrap_or(parent);
        let _ = std::fs::create_dir_all(out_root);
        let mut unpacked = 0usize;
        for dep in &deps {
            let candidates = [
                parent.join(&dep.rpk_filename),
                grandparent.join(&dep.rpk_filename),
                grandparent.join("Resources").join(&dep.rpk_filename),
                self.project_dir
                    .as_ref()
                    .map(|p| p.join(&dep.rpk_filename))
                    .unwrap_or_default(),
            ];
            let Some(source) = candidates.iter().find(|p| p.is_file()) else {
                self.log(format!("[!] Missing RPK: {}", dep.rpk_filename));
                continue;
            };
            let stem = source
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| "dep".into());
            let out = out_root.join(&stem);
            match unpack_archive_with_options(source, &out, None, false) {
                Ok(_) => unpacked += 1,
                Err(e) => self.log(format!("[!] Unpack {} failed: {e}", dep.rpk_filename)),
            }
        }
        self.level_chunk_index.clear();
        if let Ok(entries) = std::fs::read_dir(out_root) {
            for entry in entries.flatten() {
                if !entry.path().join("named_map.json").is_file() {
                    continue;
                }
                if let Ok(identity) = IdentityMap::load(&entry.path()) {
                    for asset in identity.entries.values() {
                        let Some(chunk) = asset.get("chunk").and_then(|v| v.as_str()) else {
                            continue;
                        };
                        if let Some((index, id)) = chunk_numbers(chunk) {
                            let leaf = asset
                                .get("leaf_path")
                                .and_then(|v| v.as_str())
                                .unwrap_or_default();
                            let path = if leaf.is_empty() {
                                entry.path().join("data").join(chunk)
                            } else {
                                entry.path().join("data").join(leaf).join(chunk)
                            };
                            self.level_chunk_index.insert(index, path.clone());
                            self.level_chunk_index.insert(id, path);
                        }
                    }
                }
            }
        }
        self.log(format!(
            "[+] Level dependencies: {unpacked}/{} RPKs, {} chunks indexed",
            deps.len(),
            self.level_chunk_index.len()
        ));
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
            GuiAction::SelectEntity(index) => {
                if index < self.entities.len() {
                    self.active_entity = Some(index);
                }
            }
            GuiAction::LoadCubemap(path) => match std::fs::read(&path) {
                Ok(bytes) => match self.scene.as_mut() {
                    Some(s) => match s.load_cubemap(&bytes) {
                        Ok(info) => self.log(format!("[+] {info}: {}", path.display())),
                        Err(e) => self.log(format!("[!] Cubemap failed: {e}")),
                    },
                    None => self.log("[!] No scene"),
                },
                Err(e) => self.log(format!("[!] Cannot read cubemap: {e}")),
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
            GuiAction::NlaLoadClip { .. }
            | GuiAction::NlaSetWeight { .. }
            | GuiAction::NlaSetBlend { .. }
            | GuiAction::NlaToggleMute(..)
            | GuiAction::NlaToggleSolo(..)
            | GuiAction::NlaToggleLoop(..)
            | GuiAction::NlaSetOffset { .. }
            | GuiAction::NlaSetScale { .. }
            | GuiAction::NlaSetFade { .. }
            | GuiAction::NlaAddTrack
            | GuiAction::NlaRemoveTrack(..)
            | GuiAction::TogglePlay
            | GuiAction::SetTime(..)
            | GuiAction::NlaSetInfluenceKey { .. }
            | GuiAction::NlaAddInfluenceKey { .. }
            | GuiAction::NlaRemoveInfluenceKey { .. }
            | GuiAction::NlaClearInfluenceKeys(..) => self.handle_nla_action(action),
            GuiAction::CharacterAddPart
            | GuiAction::CharacterRemovePart(..)
            | GuiAction::CharacterMovePart { .. }
            | GuiAction::CharacterSetPartEnabled { .. }
            | GuiAction::CharacterSetPartRig { .. }
            | GuiAction::CharacterAutoAssemble
            | GuiAction::CharacterClear
            | GuiAction::CharacterSavePreset { .. }
            | GuiAction::CharacterLoadPreset { .. } => self.handle_character_action(action),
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
            GuiAction::ScanAssetLibrary { root } => {
                use treovl_core::engine::project::AssetLibrary;
                match AssetLibrary::scan(&root) {
                    Ok(lib) => {
                        let count = lib.assets.len();
                        let quests = lib.quests.len();
                        self.library_root = Some(root.clone());
                        self.asset_library = lib;
                        self.log(format!(
                            "[+] Asset library: {count} assets, {quests} quests from {}",
                            root.display()
                        ));
                    }
                    Err(e) => self.log(format!("[!] Library scan failed: {e}")),
                }
            }
            GuiAction::SetQuestField {
                index,
                field,
                value,
            } => {
                if let Some(quest) = self.asset_library.quests.get_mut(index) {
                    match field {
                        QuestField::Name => quest.name = value,
                        QuestField::Description => quest.description = value,
                        QuestField::Done => quest.done = value,
                        QuestField::DoneEvent => quest.done_event = value,
                        QuestField::Stage => {
                            if let Ok(stage) = value.parse::<u32>() {
                                quest.stage = stage;
                            }
                        }
                    }
                }
            }
            GuiAction::SaveQuestSpf { source } => {
                use treovl_core::engine::assets::spf::rebuild_spf_with_quests;
                let quests: Vec<_> = self
                    .asset_library
                    .quests
                    .iter()
                    .zip(&self.asset_library.quest_sources)
                    .filter(|(_, path)| *path == &source)
                    .map(|(quest, _)| quest.clone())
                    .collect();
                let Ok(baseline) = std::fs::read(&source) else {
                    self.log("[!] Cannot read quest archive for save");
                    return;
                };
                match rebuild_spf_with_quests(&baseline, &quests) {
                    Ok(bytes) => match std::fs::write(&source, bytes) {
                        Ok(()) => self.log(format!("[+] Saved quest archive: {}", source.display())),
                        Err(e) => self.log(format!("[!] Quest save failed: {e}")),
                    },
                    Err(e) => self.log(format!("[!] Quest rebuild failed: {e}")),
                }
            }
            GuiAction::ExtractVoiceSamples { source } => {
                use treovl_core::engine::assets::vpk::extract_voice_samples;
                let Some(out_dir) = crate::dialogs::pick_folder() else {
                    return;
                };
                let Ok(bytes) = std::fs::read(&source) else {
                    self.log("[!] Cannot read voice package");
                    return;
                };
                let samples = extract_voice_samples(&bytes);
                let mut written = 0usize;
                for sample in &samples {
                    let path = out_dir.join(sample.file_name());
                    if std::fs::write(path, &sample.wav).is_ok() {
                        written += 1;
                    }
                }
                self.log(format!(
                    "[+] Extracted {written}/{} WAV samples into {}",
                    samples.len(),
                    out_dir.display()
                ));
            }
            GuiAction::LoadLevel { path } => {
                use treovl_core::engine::assets::world::map::extract_map_instances;
                use treovl_core::engine::project::load_mesh_with_smart_texture;
                use treovl_core::engine::project::normalize_asset_tag;
                let Ok(bytes) = std::fs::read(&path) else {
                    self.log("[!] Cannot read level file");
                    return;
                };
                let waypoints: Vec<[f32; 3]> =
                    treovl_core::engine::assets::world::map::parse_omp_map(&bytes)
                        .map(|m| {
                            m.waypoints
                                .iter()
                                .map(|w| [w.position.x, w.position.y, w.position.z])
                                .collect()
                        })
                        .unwrap_or_default();
                let (cutscenes, quests) = {
                    use treovl_core::engine::assets::world::map::{extract_all_cutscenes, extract_quest_logic};
                    (extract_all_cutscenes(&bytes), extract_quest_logic(&bytes))
                };
                let logic_counts = (cutscenes.len(), quests.len());
                self.level_logic = Some(crate::state::LevelLogic {
                    cutscenes,
                    quests,
                });
                let waypoint_count = waypoints.len();
                let instances = match extract_map_instances(&bytes) {
                    Ok(v) => v,
                    Err(e) => {
                        self.log(format!("[!] Level parse failed: {e}"));
                        return;
                    }
                };
                let lights: Vec<[f32; 3]> = instances
                    .iter()
                    .filter(|i| {
                        let s = format!("{} {}", i.name, i.category).to_ascii_lowercase();
                        s.contains("lightmarker") || s.contains("light")
                    })
                    .map(|i| i.position)
                    .collect();
                let light_count = lights.len();
                // A level next to `Resources` can build the whole-game index
                // automatically, so the first Load Level works without a scan.
                if self.asset_library.assets.is_empty() {
                    let parent = path.parent().unwrap_or(std::path::Path::new("."));
                    let game_dir = parent.parent().unwrap_or(parent);
                    let resources = game_dir.join("Resources");
                    if resources.is_dir() {
                        self.perform_action(GuiAction::ScanAssetLibrary { root: resources });
                    }
                }
                // Without the referenced RPKs most instances cannot resolve a
                // mesh. Unpack them once into a per-map cache and index chunks
                // before trying to build the parts.
                if self.level_chunk_index.is_empty() {
                    let stem = path
                        .file_stem()
                        .map(|s| s.to_string_lossy().into_owned())
                        .unwrap_or_else(|| "level".into());
                    let out_root = self
                        .project_dir
                        .as_ref()
                        .map(|p| p.join("level_deps").join(&stem))
                        .unwrap_or_else(|| {
                            path.parent()
                                .unwrap_or(std::path::Path::new("."))
                                .join("level_deps")
                                .join(&stem)
                        });
                    let already_unpacked = std::fs::read_dir(&out_root)
                        .ok()
                        .is_some_and(|entries| {
                            entries.flatten().any(|e| {
                                e.path().join("named_map.json").is_file()
                            })
                        });
                    if !already_unpacked {
                        self.log("[*] Auto-unpacking level dependencies...");
                        self.unpack_deps_into(&path, &out_root);
                    }
                }
                let mut parts = Vec::new();
                let mut missing = 0usize;
                let mut actors_assembled = 0usize;
                let mut actor_parts = 0usize;
                let mut animated_parts = 0usize;
                let mut missing_details: Vec<String> = Vec::new();
                for inst in &instances {
                    let key = normalize_asset_tag(&inst.mesh_ref);
                    let resource = self.resources.iter().find(|r| {
                        if !r.kind_name.to_lowercase().contains("mesh") {
                            return false;
                        }
                        let name_match = normalize_asset_tag(
                            r.display_name.split('.').next().unwrap_or(&r.display_name),
                        ) == key;
                        if name_match {
                            return true;
                        }
                        if let (Some(ids), Some((chunk_idx, chunk_id))) =
                            (inst.mesh_ref_ids, chunk_numbers(&r.path))
                        {
                            return ids.contains(&chunk_idx) || ids.contains(&chunk_id);
                        }
                        false
                    });
                    // The whole-game library is the primary resolver: an OMP
                    // instance can point at any archive, not just the open one.
                    let mut resolved_path: Option<PathBuf> = self
                        .asset_library
                        .resolve(&inst.mesh_ref, inst.mesh_ref_ids)
                        .map(|asset| asset.chunk_path.clone());
                    if resolved_path.is_none()
                        && let Some(ids) = inst.mesh_ref_ids
                    {
                        for id in ids {
                            if let Some(path) = self.level_chunk_index.get(&id) {
                                resolved_path = Some(path.clone());
                                break;
                            }
                        }
                    }
                    let (mesh_bytes, stem) = if let Some(path) = resolved_path {
                        match std::fs::read(&path) {
                            Ok(b) => (
                                b,
                                path.file_stem()
                                    .map(|s| s.to_string_lossy().into_owned())
                                    .unwrap_or_else(|| inst.mesh_ref.clone()),
                            ),
                            Err(_) => {
                                missing += 1;
                                if missing_details.len() < 12 {
                                    missing_details.push(format!("{} [{}]", inst.name, inst.mesh_ref));
                                }
                                continue;
                            }
                        }
                    } else if let Some(r) = resource {
                        match std::fs::read(&r.path) {
                            Ok(b) => (
                                b,
                                r.display_name
                                    .split('.')
                                    .next()
                                    .unwrap_or(&r.display_name)
                                    .to_owned(),
                            ),
                            Err(_) => {
                                missing += 1;
                                if missing_details.len() < 12 {
                                    missing_details.push(format!("{} [{}]", inst.name, inst.mesh_ref));
                                }
                                continue;
                            }
                        }
                    } else {
                        let assembled = assemble_actor_parts(self, inst, &mut animated_parts);
                        if !assembled.is_empty() {
                            actors_assembled += 1;
                            actor_parts += assembled.len();
                            parts.extend(assembled);
                            continue;
                        }
                        missing += 1;
                        if missing_details.len() < 12 {
                            missing_details.push(format!(
                                "{} [{}] ids={:?}",
                                inst.name, inst.mesh_ref, inst.mesh_ref_ids
                            ));
                        }
                        continue;
                    };
                    let Some(mut mesh) = load_mesh_with_smart_texture(
                        &mesh_bytes,
                        &stem,
                        self.project_dir.as_deref(),
                    ) else {
                        missing += 1;
                        if missing_details.len() < 12 {
                            missing_details.push(format!("{} [{}]", inst.name, inst.mesh_ref));
                        }
                        continue;
                    };
                    bake_level_transform(&mut mesh, inst);
                    let material_key =
                        treovl_core::engine::project::normalize_asset_tag(&inst.mesh_ref);
                    let material_id = self
                        .material_table
                        .iter()
                        .position(|m| {
                            let n = treovl_core::engine::project::normalize_asset_tag(m);
                            material_key.contains(&n) || n.contains(&material_key)
                        })
                        .unwrap_or(0);
                    parts.push(crate::scene::LevelPart {
                        name: inst.name.clone(),
                        bounds: submesh_bounds(&mesh),
                        mesh,
                        material_id,
                    });
                }
                let count = parts.len();
                if let Some(s) = self.scene.as_mut() {
                    s.set_level_parts(parts);
                    s.set_level_waypoints(waypoints);
                    s.set_level_lights(lights);
                }
                self.log(format!(
                    "[+] Level instances: {count} parts ({actors_assembled} actors / {actor_parts} parts, {animated_parts} posed), {missing} meshes missing, {waypoint_count} waypoints, {light_count} lights, {} cutscenes, {} quests",
                    logic_counts.0, logic_counts.1
                ));
                if missing > 0 {
                    self.log(format!(
                        "[!] Missing meshes (first {}): {}",
                        missing_details.len(),
                        missing_details.join(", ")
                    ));
                    if self.asset_library.assets.is_empty() {
                        self.log("[!] Asset library is empty - run Scan Asset Library on the game Resources folder");
                    } else if self.level_chunk_index.is_empty() {
                        self.log("[!] No dependency chunks indexed - run Unpack Deps... with this .omp, then Load Level again");
                    }
                }
            }
            GuiAction::UnpackLevelDependencies { omp_path } => {
                let Some(out_root) = crate::dialogs::pick_folder() else {
                    return;
                };
                self.unpack_deps_into(&omp_path, &out_root);
            }
            GuiAction::ClearLevel => {
                if let Some(s) = self.scene.as_mut() {
                    s.clear_level_parts();
                }
                self.level_logic = None;
                self.log("[*] Level instances cleared");
            }
            GuiAction::LoadCollision { .. }
            | GuiAction::ToggleCollision
            | GuiAction::ClearCollision => self.handle_collision_action(action),
            GuiAction::SelectRig(index) => {
                self.rig_cache.selected = index;
                self.rig_dirty = true;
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

    #[test]
    fn actor_clip_bakes_a_pose_into_a_mesh() {
        let resources = Path::new(
            "E:/Games/SteamLibrary/steamapps/common/Overlord/Resources",
        );
        let Ok(library) = treovl_core::engine::project::AssetLibrary::scan(resources) else {
            return;
        };
        let Some(character) = library
            .characters
            .iter()
            .find(|c| c.name.eq_ignore_ascii_case("Minion master") && !c.mesh_parts.is_empty())
        else {
            return;
        };
        let Some(binding) = character.mesh_parts.first() else {
            return;
        };
        let Some(asset) = library.resolve(&binding.part_name, None) else {
            return;
        };
        let Ok(bytes) = std::fs::read(&asset.chunk_path) else {
            return;
        };
        let project_dir = Path::new(&character.source_file)
            .parent()
            .and_then(Path::parent)
            .and_then(Path::parent);
        let Some(mut mesh) = treovl_core::engine::project::load_mesh_with_smart_texture(
            &bytes,
            &binding.part_name,
            project_dir,
        ) else {
            return;
        };
        let before = mesh.rest_positions.clone();
        let posed = super::bake_actor_pose(&library, &mut mesh, character);
        assert!(posed, "no authored clip could be applied");
        assert!(!mesh.has_skin_data);
        assert!(
            mesh.rest_positions
                .iter()
                .zip(&before)
                .any(|(after, original)| {
                    (after.x - original.x).abs() > 1e-4
                        || (after.y - original.y).abs() > 1e-4
                        || (after.z - original.z).abs() > 1e-4
                }),
            "pose did not change any vertex"
        );
    }
}
