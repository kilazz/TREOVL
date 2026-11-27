//! Character assembly and preset commands.
use crate::scene::CharacterPart;
use crate::state::*;
use std::path::{Path, PathBuf};
/// Build a character part from an unpacked resource entry.
fn part_from_resource(app: &App, resource: &ResourceEntry) -> Option<CharacterPart> {
    use treovl_core::engine::project::load_mesh_with_smart_texture;
    let project = app.project_dir.as_deref()?;
    let bytes = std::fs::read(&resource.path).ok()?;
    let fallback_stem = resource
        .display_name
        .split('.')
        .next()
        .unwrap_or(&resource.display_name)
        .to_owned();
    let hit = app.asset_library.resolve(&resource.display_name, None);
    let stem = hit
        .filter(|a| !a.key.is_empty())
        .map(|a| a.key.clone())
        .unwrap_or(fallback_stem);
    let owning_project = hit
        .and_then(|a| {
            a.chunk_path
                .ancestors()
                .find(|dir| dir.join("edit").is_dir() && dir.join("data").is_dir())
                .map(|dir| dir.to_path_buf())
        })
        .unwrap_or_else(|| project.to_path_buf());
    let mesh = load_mesh_with_smart_texture(&bytes, &stem, Some(&owning_project))?;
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
                // Fall back to the whole-game library when the open project
                // does not contain the bound part, so assembly finds every
                // shipped mesh, not just `edit/meshes`.
                let library_hit = self
                    .asset_library
                    .resolve(&binding.part_name, None)
                    .or_else(|| self.asset_library.resolve_identity(&binding.mesh_path));
                let bytes = resource
                    .and_then(|r| std::fs::read(&r.path).ok())
                    .or_else(|| {
                        library_hit
                            .map(|a| a.chunk_path.clone())
                            .and_then(|p| std::fs::read(p).ok())
                    })
                    .or_else(|| {
                        std::fs::read(meshes_dir.join(format!("{}.glb", binding.part_name))).ok()
                    });
                // `mesh_bindings` uses the engine key (`[X]MESH\N`). That key,
                // not the human-readable part name, resolves the material.
                let tex_stem = if binding.mesh_path.is_empty() {
                    library_hit
                        .filter(|a| !a.key.is_empty())
                        .map(|a| a.key.as_str())
                        .unwrap_or(&binding.part_name)
                } else {
                    &binding.mesh_path
                };
                let owning_project = library_hit
                    .and_then(|a| {
                        a.chunk_path
                            .ancestors()
                            .find(|d| d.join("edit").is_dir() && d.join("data").is_dir())
                            .map(|d| d.to_path_buf())
                    })
                    .unwrap_or_else(|| dir.to_path_buf());
                let Some(mesh) = bytes.and_then(|b| {
                    load_mesh_with_smart_texture(&b, tex_stem, Some(&owning_project))
                }) else {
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
            let hit = self.asset_library.resolve(&stem, None);
            let tex_stem = hit
                .filter(|a| !a.key.is_empty())
                .map(|a| a.key.as_str())
                .unwrap_or(&stem);
            let owning_project = hit
                .and_then(|a| {
                    a.chunk_path
                        .ancestors()
                        .find(|d| d.join("edit").is_dir() && d.join("data").is_dir())
                        .map(|d| d.to_path_buf())
                })
                .unwrap_or_else(|| dir.to_path_buf());
            let Some(mesh) = bytes
                .and_then(|b| load_mesh_with_smart_texture(&b, tex_stem, Some(&owning_project)))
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
}

impl App {
    pub(crate) fn handle_character_action(&mut self, action: GuiAction) {
        match action {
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
            _ => unreachable!("non-character action in character handler"),
        }
    }
}
