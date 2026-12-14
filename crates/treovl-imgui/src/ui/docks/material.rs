use super::*;

fn material_paths(
    project: Option<&PathBuf>,
    library: &treovl_core::engine::project::AssetLibrary,
) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let mut roots = Vec::new();
    if let Some(p) = project {
        roots.push(p.join("edit").join("materials"));
    }
    if let Ok(projects) = std::fs::read_dir(&library.root) {
        for dir in projects.flatten() {
            roots.push(dir.path().join("edit").join("materials"));
        }
    }
    for root in roots {
        if let Ok(entries) = std::fs::read_dir(root) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_file() && path.extension().and_then(|e| e.to_str()) == Some("json") {
                    files.push(path);
                }
            }
        }
    }
    // Pack-backed libraries: material records are opened from the archive.
    for asset in &library.assets {
        if asset.kind == treovl_core::engine::project::LibraryKind::Material
            && matches!(
                asset.backing,
                treovl_core::engine::project::AssetBacking::Pack { .. }
            )
        {
            files.push(asset.chunk_path.clone());
        }
    }
    files.sort();
    files.dedup();
    files
}

/// Material document of one path: a JSON projection on disk, or the record of
/// a pack exported to the same JSON shape.
fn read_material_document(
    library: &treovl_core::engine::project::AssetLibrary,
    path: &Path,
) -> Option<serde_json::Value> {
    if path.is_file() {
        let text = std::fs::read_to_string(path).ok()?;
        return serde_json::from_str(&text).ok();
    }
    let asset = library.asset_for_path(path)?;
    let bytes = library.read_asset(asset)?;
    let text =
        treovl_core::engine::assets::media::material::export_material_to_json(&bytes).ok()?;
    serde_json::from_str(&text).ok()
}

fn material_slot(doc: &serde_json::Value, id: u64, role: &str) -> Option<(usize, String, String)> {
    let blocks = doc.get("blocks")?.as_array()?;
    let index = blocks.iter().position(|b| {
        b.get("id").and_then(|v| v.as_u64()) == Some(id)
            || b.get("role")
                .and_then(|v| v.as_str())
                .is_some_and(|r| r.to_lowercase().contains(role))
    })?;
    let block = &blocks[index];
    Some((
        index,
        block
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string(),
        block
            .get("ptr")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string(),
    ))
}

fn find_texture_file(project_dir: &Path, name: &str) -> Option<PathBuf> {
    if name.is_empty() {
        return None;
    }
    let tag = treovl_core::engine::project::normalize_asset_tag(name);
    let dir = project_dir.join("edit").join("textures");
    std::fs::read_dir(dir).ok()?.flatten().find_map(|entry| {
        let path = entry.path();
        if path.is_file()
            && treovl_core::engine::project::normalize_asset_tag(
                &path.file_name().unwrap_or_default().to_string_lossy(),
            ) == tag
        {
            Some(path)
        } else {
            None
        }
    })
}

fn refresh_material_preview(
    preview: &mut TexturePreview,
    path: Option<&PathBuf>,
    library: &treovl_core::engine::project::AssetLibrary,
) {
    let path_text = path.map(|p| p.display().to_string()).unwrap_or_default();
    let stamp = path.map(|p| file_stamp(p)).unwrap_or_default();
    if preview.path == path_text && preview.stamp == stamp {
        return;
    }
    preview.id = None;
    preview.pending = None;
    preview.path = path_text;
    preview.stamp = stamp;
    let Some(path) = path else {
        return;
    };
    let Some(bytes) = library.read_path(path) else {
        return;
    };
    let Ok(tex) = treovl_core::engine::assets::texture::parse_texture_chunk(&bytes) else {
        return;
    };
    let rgba = treovl_core::utils::dds_decoder::decode_to_rgba(
        tex.width,
        tex.height,
        tex.format,
        &tex.pixel_data,
    );
    preview.width = tex.width;
    preview.height = tex.height;
    preview.pending = Some((rgba, tex.width, tex.height));
}

/// CE-style material inspector: textures are read from and written back to
/// `edit/materials/*.json`; binary chunks are never touched.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw_material_editor(
    ui: &Ui,
    project: Option<&PathBuf>,
    library: &treovl_core::engine::project::AssetLibrary,
    scene: Option<&scene::SceneRenderer>,
    loaded_level: Option<&PathBuf>,
    ed: &mut MaterialEditorState,
    actions: &Rc<RefCell<Vec<GuiAction>>>,
) {
    if ed.paths.is_empty() {
        ed.paths = material_paths(project, library);
    }
    ui.text(format!("{} materials", ed.paths.len()));
    ui.same_line();
    if wide_button(ui, "Rescan") {
        ed.paths = material_paths(project, library);
        ed.selected = None;
        ed.doc = None;
    }
    ui.input_text("##material_filter", &mut ed.filter)
        .hint("Filter by file name...")
        .build();
    ui.separator();

    let needle = ed.filter.trim().to_lowercase();
    ui.child_window("##material_list")
        .size([0.0, 150.0])
        .build(ui, || {
            if ed.paths.is_empty() {
                ui.text_disabled("No edit/materials/*.json found.");
                return;
            }
            for (i, path) in ed.paths.iter().enumerate() {
                let name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                if !needle.is_empty() && !name.to_lowercase().contains(&needle) {
                    continue;
                }
                // File names repeat across projects; ID by list index.
                let _id = ui.push_id(i as i32);
                if ui
                    .selectable_config(&name)
                    .selected(ed.selected == Some(i))
                    .build()
                {
                    let doc = read_material_document(library, path);
                    ed.selected = Some(i);
                    ed.doc = doc.map(|d| (path.clone(), d));
                    ed.dirty = false;
                    ed.message.clear();
                }
                drop(_id);
            }
        });

    ui.separator();
    let Some((path, doc)) = ed.doc.as_mut() else {
        ui.text_disabled("Select a material to inspect it.");
        return;
    };
    ui.text_colored(
        theme::accent::GOLD,
        path.file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
    );
    let owner = library
        .asset_for_path(path.as_path())
        .map(|asset| asset.project.clone())
        .unwrap_or_else(|| {
            path.ancestors()
                .nth(3)
                .map(|p| p.display().to_string())
                .unwrap_or_default()
        });
    ui.text(format!("Project: {owner}"));
    if let Some(sphere) = ed.sphere.as_ref() {
        if let Some(id) = sphere.id {
            ui.image(id.texture_id(), [192.0, 192.0]);
            ui.same_line();
            ui.text("Sphere preview\nOverlord mesh pipeline\nStudio lighting");
        } else {
            ui.text_disabled("Sphere preview unavailable");
        }
    } else {
        ui.text_disabled("Sphere preview initializing...");
    }
    ui.separator();

    let project_dir = path.ancestors().nth(3).map(|p| p.to_path_buf());
    for (slot, (label, id, role)) in [
        ("Diffuse", 30u64, "diffuse"),
        ("Normal", 42, "normal"),
        ("Mask", 44, "mask"),
    ]
    .into_iter()
    .enumerate()
    {
        let Some((index, name, ptr)) = material_slot(doc, id, role) else {
            ui.text(format!("{label}: slot not present"));
            continue;
        };
        ui.text_colored(theme::accent::MINT, format!("{label}: {name}"));
        ui.text(format!(
            "  ptr: {}",
            if ptr.is_empty() { "-" } else { &ptr }
        ));
        let preview_path = project_dir
            .as_deref()
            .and_then(|dir| find_texture_file(dir, &name))
            .or_else(|| {
                // Pack-backed textures resolve by their engine key.
                library
                    .resolve_identity(&ptr)
                    .map(|asset| asset.chunk_path.clone())
            });
        refresh_material_preview(&mut ed.previews[slot], preview_path.as_ref(), library);
        if let Some(tex_id) = ed.previews[slot].id {
            let w = 96.0_f32.min(ui.content_region_avail()[0].max(48.0));
            let h =
                w * ed.previews[slot].height.max(1) as f32 / ed.previews[slot].width.max(1) as f32;
            ui.image(tex_id.texture_id(), [w, h.min(96.0)]);
        } else {
            ui.text_disabled("  preview unavailable");
        }
        if ui.button_with_size(format!("Replace...##mat_replace_{slot}"), [110.0, 22.0])
            && let Some(picked) = crate::dialogs::pick_file("DDS texture", &["dds"])
        {
            let allowed = project_dir.as_ref().is_some_and(|dir| {
                picked
                    .parent()
                    .is_some_and(|p| p == dir.join("edit").join("textures"))
            });
            if allowed {
                let file_name = picked
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                if let Some(blocks) = doc.get_mut("blocks").and_then(|b| b.as_array_mut())
                    && let Some(block) = blocks.get_mut(index)
                {
                    block["name"] = serde_json::Value::String(file_name.clone());
                    if let Some(identity) = project_dir.as_ref().and_then(|dir| {
                        treovl_core::engine::container::identity::IdentityMap::load(dir)
                            .ok()
                            .and_then(|map| {
                                map.entries.values().find_map(|v| {
                                    let n = v.get("name")?.as_str()?;
                                    if !n.eq_ignore_ascii_case(&file_name) {
                                        return None;
                                    }
                                    v.get("key").and_then(|k| k.as_str()).map(|s| s.to_string())
                                })
                            })
                    }) {
                        block["ptr"] = serde_json::Value::String(identity);
                    }
                    ed.dirty = true;
                    ed.message = format!("{label} set to {file_name} (not saved)");
                }
            } else {
                ed.message = "Texture must be inside this project's edit/textures".into();
            }
        }
        ui.same_line();
        if ui.button_with_size(format!("Clear##mat_clear_{slot}"), [60.0, 22.0])
            && let Some(blocks) = doc.get_mut("blocks").and_then(|b| b.as_array_mut())
            && let Some(block) = blocks.get_mut(index)
        {
            block["name"] = serde_json::Value::String(String::new());
            ed.dirty = true;
            ed.message = format!("{label} cleared (not saved)");
        }
    }

    ui.separator();
    ui.text_colored(theme::accent::GOLD, "BASE PROPERTIES");
    for (label, id) in [
        ("Mask Opacity / Threshold", 45u64),
        ("Normal Strength", 46),
        ("Specular Power", 47),
    ] {
        let Some(block) = doc
            .get_mut("blocks")
            .and_then(|b| b.as_array_mut())
            .and_then(|blocks| {
                blocks
                    .iter_mut()
                    .find(|b| b.get("id").and_then(|v| v.as_u64()) == Some(id))
            })
        else {
            continue;
        };
        let mut value = block
            .get("float_value")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0) as f32;
        if ui.slider(format!("##mat_scalar_{id}"), 0.0, 10.0, &mut value) {
            block["float_value"] = serde_json::json!(value);
            ed.dirty = true;
        }
        ui.same_line();
        ui.text(format!("{label}: {value:.2}"));
    }

    ui.separator();
    if ed.dirty && path.is_file() && ui.button_with_size("Save JSON", [100.0, 24.0]) {
        let text = serde_json::to_string_pretty(doc).unwrap_or_default();
        let prev = std::fs::read(&*path).ok();
        match std::fs::write(&*path, text) {
            Ok(()) => {
                if let Some(data) = prev {
                    ed.undo_stack.push(data);
                    ed.redo_stack.clear();
                }
                if let Some(dir) = project_dir.as_ref()
                    && let Ok(rel) = path.strip_prefix(dir)
                {
                    let _ = treovl_core::engine::container::sync::mark_leaf_custom(
                        dir,
                        &rel.to_string_lossy().replace('\\', "/"),
                    );
                }
                ed.dirty = false;
                ed.message = "Material JSON saved".into();
            }
            Err(e) => ed.message = format!("Save failed: {e}"),
        }
    }
    if ed.dirty && !path.is_file() {
        ui.text_disabled("Read-only: this material comes from a pack.");
    }
    let undo_path = path.clone();
    if !ed.undo_stack.is_empty()
        && ui.button_with_size("Undo JSON", [90.0, 24.0])
        && let Some(prev) = ed.undo_stack.pop()
    {
        if let Ok(current) = std::fs::read(&undo_path) {
            ed.redo_stack.push(current);
        }
        if std::fs::write(&undo_path, &prev).is_ok()
            && let Ok(text) = std::fs::read_to_string(&undo_path)
            && let Ok(val) = serde_json::from_str::<serde_json::Value>(&text)
        {
            ed.doc = Some((undo_path.clone(), val));
            ed.dirty = false;
            ed.message = "Undo applied".into();
        }
    }
    ui.same_line();
    if !ed.redo_stack.is_empty()
        && ui.button_with_size("Redo JSON", [90.0, 24.0])
        && let Some(next) = ed.redo_stack.pop()
    {
        if let Ok(current) = std::fs::read(&undo_path) {
            ed.undo_stack.push(current);
        }
        if std::fs::write(&undo_path, &next).is_ok()
            && let Ok(text) = std::fs::read_to_string(&undo_path)
            && let Ok(val) = serde_json::from_str::<serde_json::Value>(&text)
        {
            ed.doc = Some((undo_path.clone(), val));
            ed.dirty = false;
            ed.message = "Redo applied".into();
        }
    }
    ui.same_line();
    if ui.button_with_size("Reload Level", [110.0, 24.0])
        && let Some(level) = loaded_level
    {
        actions.borrow_mut().push(GuiAction::LoadLevel {
            path: level.clone(),
        });
    }
    ui.same_line();
    if let Some(s) = scene {
        ui.text(format!("{} objects loaded", s.level_part_count()));
    }
    if !ed.message.is_empty() {
        ui.text_colored(theme::accent::MINT, ed.message.clone());
    }
}
