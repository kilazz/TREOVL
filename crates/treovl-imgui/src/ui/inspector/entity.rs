//! 3D Object Entity editor.
use super::*;

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_object_editor(
    ui: &Ui,
    r: &ResourceEntry,
    resources: &[ResourceEntry],
    project: Option<&PathBuf>,
    vp: &mut ViewportSettings,
    actions: &Rc<RefCell<Vec<GuiAction>>>,
    catalog: &i18n::Catalog,
    mesh_stats: &mut MeshStatsCache,
    rig_cache: &mut RigCache,
    facefx_cache: &mut FaceFxCache,
    character_index: &treovl_core::engine::project::CharacterIndex,
    selected_character: &mut Option<usize>,
    scene: Option<&scene::SceneRenderer>,
) {
    use treovl_core::engine::assets::animation::normalize_bone_name;
    use treovl_core::engine::assets::mesh::extract_mesh_geometry;
    use treovl_core::engine::project::clips::discover_facefx_animations;
    use treovl_core::engine::project::{RigFit, discover_all_project_rigs, rig_deviation, rig_fit};

    // Parse geometry ONLY when the selection changes (the old code re-read and
    // re-parsed a 400 KB chunk on every single frame).
    let stamp = file_stamp(Path::new(&r.path));
    if mesh_stats.path != r.path || mesh_stats.stamp != stamp {
        mesh_stats.path = r.path.clone();
        mesh_stats.stamp = stamp;
        mesh_stats.vertices = 0;
        mesh_stats.triangles = 0;
        mesh_stats.submeshes = 0;
        mesh_stats.skinned = false;
        mesh_stats.bounds = None;
        mesh_stats.bones = 0;
        mesh_stats.palette.clear();
        mesh_stats.bone_weights.clear();
        mesh_stats.bone_list.clear();
        mesh_stats.positions.clear();
        mesh_stats.joints.clear();
        mesh_stats.weights.clear();
        if let Ok(bytes) = std::fs::read(&r.path)
            && let Ok(mesh) = extract_mesh_geometry(&bytes)
        {
            mesh_stats.vertices = mesh.positions.len();
            mesh_stats.triangles = mesh.indices.len() / 3;
            mesh_stats.submeshes = mesh.aux_blocks.len().max(1);
            mesh_stats.skinned = mesh.is_skinned;
            mesh_stats.bounds = treovl_core::engine::project::mesh::mesh_bounds(&mesh.positions)
                .map(|(min, max)| ([min.x, min.y, min.z], [max.x, max.y, max.z]));
            mesh_stats.bones = mesh.bones.len();
            mesh_stats.bone_list = mesh.bones.clone();
            mesh_stats.positions = mesh.positions.clone();
            mesh_stats.joints = mesh.joints.clone();
            mesh_stats.weights = mesh.weights.clone();
            mesh_stats.palette = mesh.palette_names.clone();
            if !mesh.weights.is_empty() {
                let mut sums: std::collections::HashMap<usize, f32> =
                    std::collections::HashMap::new();
                for (i, w) in mesh.weights.iter().enumerate() {
                    let Some(js) = mesh.joints.get(i) else { break };
                    let components = [w.x, w.y, w.z, w.w];
                    for k in 0..4 {
                        *sums.entry(js[k] as usize).or_default() += components[k];
                    }
                }
                let mut bones: Vec<(usize, f32)> = sums.into_iter().collect();
                bones.sort_by(|a, b| b.1.total_cmp(&a.1));
                mesh_stats.bone_weights = bones
                    .into_iter()
                    .take(40)
                    .map(|(joint, weight)| {
                        let name = mesh_stats
                            .palette
                            .get(joint)
                            .cloned()
                            .unwrap_or_else(|| format!("joint_{joint}"));
                        (name, weight)
                    })
                    .collect();
            }
        }
    }

    ui.text_colored(theme::accent::GOLD, catalog.tr("ui.imgui.geometry_stats"));
    ui.text(format!("Vertices: {}", mesh_stats.vertices));
    ui.text(format!("Triangles: {}", mesh_stats.triangles));
    ui.text(format!("Submeshes: {}", mesh_stats.submeshes));
    ui.text(format!("Skinned: {}", mesh_stats.skinned));
    if let Some((min, max)) = mesh_stats.bounds {
        ui.text(format!(
            "Bounds: [{:.2},{:.2},{:.2}] .. [{:.2},{:.2},{:.2}]",
            min[0], min[1], min[2], max[0], max[1], max[2]
        ));
    }
    ui.text(format!("Bones: {}", mesh_stats.bones));
    ui.text(format!("Palette: {} names", mesh_stats.palette.len()));
    if !mesh_stats.bone_weights.is_empty() {
        ui.text_colored(theme::accent::GOLD, catalog.tr("ui.imgui.all_bones"));
        ui.child_window("##bone_palette")
            .size([0.0, 120.0])
            .border(true)
            .build(ui, || {
                let max = mesh_stats.bone_weights[0].1.max(1e-5);
                for (index, bone) in mesh_stats.bone_list.iter().enumerate() {
                    let _id = ui.push_id(index as i32);
                    let selected = vp.skin_debug_bone == index as i32;
                    if ui.selectable_config(&bone.name).selected(selected).build() {
                        // Selecting a bone drives the SkinDbg heatmap so the
                        // choice is visible in the viewport immediately.
                        vp.skin_debug_bone = index as i32;
                        vp.flags.skin_debug = true;
                    }
                    drop(_id);
                    let weight = mesh_stats
                        .bone_weights
                        .iter()
                        .find(|(name, _)| name == &bone.name)
                        .map(|(_, w)| *w)
                        .unwrap_or(0.0);
                    let cells = ((weight / max) * 16.0).round() as usize;
                    let bar = format!("{}{}", "#".repeat(cells), "-".repeat(16 - cells));
                    ui.text(format!("  [{bar}]"));
                }
            });
    }

    // Skeletons / Rigs discovered from the mesh and the whole project.
    let stamp = file_stamp(Path::new(&r.path));
    if rig_cache.path != r.path || rig_cache.stamp != stamp {
        rig_cache.path = r.path.clone();
        rig_cache.stamp = stamp;
        rig_cache.rigs =
            discover_all_project_rigs(&mesh_stats.bone_list, project.map(|p| p.as_path()));
        // Auto-pick a rig that actually fits this mesh: bounds fit first, then
        // the number of mesh bone names covered by the rig.
        let fit_score = |bones: &[treovl_core::engine::assets::animation::ObjectBone]| -> u8 {
            match mesh_stats.bounds {
                Some((min, max)) => match rig_fit(
                    bones,
                    (glam::Vec3::from_array(min), glam::Vec3::from_array(max)),
                ) {
                    RigFit::Contains => 0,
                    RigFit::Overlaps => 1,
                    RigFit::Disjoint => 2,
                },
                None => 1,
            }
        };
        let coverage = |bones: &[treovl_core::engine::assets::animation::ObjectBone]| -> usize {
            mesh_stats
                .bone_list
                .iter()
                .filter(|b| {
                    bones
                        .iter()
                        .any(|rb| normalize_bone_name(&rb.name) == normalize_bone_name(&b.name))
                })
                .count()
        };
        let deviation = |bones: &[treovl_core::engine::assets::animation::ObjectBone]| -> f32 {
            rig_deviation(
                bones,
                &mesh_stats.positions,
                &mesh_stats.joints,
                &mesh_stats.weights,
            )
            .unwrap_or(f32::MAX)
        };
        rig_cache.rigs.sort_by(|a, b| {
            fit_score(&a.bones)
                .cmp(&fit_score(&b.bones))
                .then_with(|| deviation(&a.bones).total_cmp(&deviation(&b.bones)))
                .then_with(|| coverage(&b.bones).cmp(&coverage(&a.bones)))
        });
        rig_cache.selected = 0;
    }
    ui.text_colored(
        theme::accent::GOLD,
        format!("{} ({})", catalog.tr("ui.imgui.rigs"), rig_cache.rigs.len()),
    );
    ui.child_window("##rigs")
        .size([0.0, 110.0])
        .border(true)
        .build(ui, || {
            for (i, rig) in rig_cache.rigs.iter().enumerate().take(20) {
                if let Some(ch) = *selected_character
                    && let Some(owner) = character_index.owner_of(&rig.name)
                    && owner != ch
                {
                    continue;
                }
                if ui
                    .selectable_config(&format!("{}: {} ({} bones)", i, rig.name, rig.bone_count))
                    .selected(rig_cache.selected == i)
                    .build()
                {
                    rig_cache.selected = i;
                    // Make the change visible: a rig-only change otherwise
                    // affects animation binding but not the mesh palette.
                    vp.skeleton_target = 2;
                    actions.borrow_mut().push(GuiAction::SelectRig(i));
                }
            }
            if rig_cache.rigs.is_empty() {
                ui.text("No rigs found");
            }
        });
    ui.text("Skel view");
    ui.same_line();
    let targets = ["Mesh", "Rig", "Both"];
    ui.set_next_item_width(90.0);
    ui.combo(
        "##skeleton_target",
        &mut vp.skeleton_target,
        &targets,
        |t| std::borrow::Cow::Borrowed(*t),
    );
    ui.text_disabled("Mesh = mesh palette, Rig = selected animation rig");

    // Explicit character assembly: any mesh + any rig per part.
    ui.separator();
    ui.text_colored(
        theme::accent::GOLD,
        format!("Characters ({})", character_index.characters.len()),
    );
    if !character_index.characters.is_empty() {
        // A scrollable list (not a combo) shows every character at once.
        // Several projects ship characters with the same name ("Dwarf"), so
        // the visible label is not a unique ImGui ID; `##charN` keeps each
        // row distinct while showing the same readable text.
        ui.child_window("##character_list")
            .size([0.0, 220.0])
            .border(true)
            .build(ui, || {
                for (i, c) in character_index.characters.iter().enumerate() {
                    let label = format!("{} ({} parts)##char{i}", c.name, c.mesh_parts.len());
                    let is_selected = selected_character.is_some_and(|sel| sel == i);
                    if ui.selectable_config(&label).selected(is_selected).build() {
                        *selected_character = Some(i);
                    }
                }
            });
    }
    ui.text_colored(theme::accent::GOLD, "Character Assembly");
    let parts = scene.map(|s| s.character_parts()).unwrap_or_default();
    ui.child_window("##character_parts")
        .size([0.0, 110.0])
        .border(true)
        .build(ui, || {
            if parts.is_empty() {
                ui.text_disabled("No parts. Add a mesh or auto-assemble.");
            }
            for (i, part) in parts.iter().enumerate() {
                let selected_part = vp.character_part == Some(i);
                if ui
                    .selectable_config(&format!(
                        "{}: {} [{}]{}",
                        i,
                        part.name,
                        if part.rig_name.is_empty() {
                            "default"
                        } else {
                            &part.rig_name
                        },
                        if part.enabled { "" } else { " OFF" }
                    ))
                    .selected(selected_part)
                    .build()
                {
                    vp.character_part = Some(i);
                }
            }
        });
    if wide_button(ui, "Add Mesh") {
        actions.borrow_mut().push(GuiAction::CharacterAddPart);
    }
    ui.same_line();
    if wide_button(ui, "Auto") {
        actions.borrow_mut().push(GuiAction::CharacterAutoAssemble);
    }
    ui.same_line();
    if wide_button(ui, "Clear##assembly") {
        actions.borrow_mut().push(GuiAction::CharacterClear);
    }
    if let Some(i) = vp.character_part
        && i < parts.len()
    {
        ui.text(format!("Part {i}: {}", parts[i].name));
        if wide_button(ui, "Up") {
            actions
                .borrow_mut()
                .push(GuiAction::CharacterMovePart { index: i, up: true });
        }
        ui.same_line();
        if wide_button(ui, "Down") {
            actions.borrow_mut().push(GuiAction::CharacterMovePart {
                index: i,
                up: false,
            });
        }
        ui.same_line();
        let on = parts[i].enabled;
        if wide_button(ui, if on { "Disable" } else { "Enable" }) {
            actions
                .borrow_mut()
                .push(GuiAction::CharacterSetPartEnabled {
                    index: i,
                    enabled: !on,
                });
        }
        ui.same_line();
        if wide_button(ui, "Remove") {
            actions.borrow_mut().push(GuiAction::CharacterRemovePart(i));
            vp.character_part = None;
        }
        ui.text("Rig override");
        ui.same_line();
        let mut rig_index = if parts[i].rig_name.is_empty() {
            0
        } else {
            rig_cache
                .rigs
                .iter()
                .position(|r| r.name == parts[i].rig_name)
                .unwrap_or(0)
        };
        let mut rig_labels: Vec<String> = vec!["default".to_owned()];
        rig_labels.extend(rig_cache.rigs.iter().map(|r| r.name.clone()));
        ui.set_next_item_width(180.0);
        let rig_refs: Vec<&str> = rig_labels.iter().map(|s| s.as_str()).collect();
        if ui.combo(format!("##part_rig_{i}"), &mut rig_index, &rig_refs, |s| {
            std::borrow::Cow::Borrowed(*s)
        }) {
            let chosen = rig_index.checked_sub(1);
            actions.borrow_mut().push(GuiAction::CharacterSetPartRig {
                index: i,
                rig_index: chosen,
            });
        }
    }
    ui.set_next_item_width(180.0);
    ui.input_text("##char_preset_name", &mut vp.character_preset_name)
        .build();
    ui.same_line();
    if wide_button(ui, "Save") {
        actions.borrow_mut().push(GuiAction::CharacterSavePreset {
            name: vp.character_preset_name.clone(),
        });
    }
    ui.same_line();
    if wide_button(ui, "Load")
        && let Some(path) = crate::dialogs::pick_file("Character preset", &["json"])
    {
        actions
            .borrow_mut()
            .push(GuiAction::CharacterLoadPreset { path });
    }

    ui.separator();
    ui.text_colored(theme::accent::GOLD, "Physics / Proxy");
    let collision_count = scene.map(|s| s.collision_count()).unwrap_or(0);
    let collision_visible = scene.map(|s| s.collision_visible()).unwrap_or(false);
    if collision_count == 0 {
        ui.text_disabled("No collision/proxy boxes in this PRP");
    } else {
        ui.text(format!("{collision_count} oriented boxes"));
        if wide_button(
            ui,
            if collision_visible {
                "Hide Proxy"
            } else {
                "Show Proxy"
            },
        ) {
            actions.borrow_mut().push(GuiAction::ToggleCollision);
        }
        ui.same_line();
        if wide_button(ui, "Clear##collision") {
            actions.borrow_mut().push(GuiAction::ClearCollision);
        }
    }
    if wide_button(ui, "Load chunk...")
        && let Some(path) = crate::dialogs::pick_file("Collision / proxy chunk", &["clb", "bin"])
    {
        actions.borrow_mut().push(GuiAction::LoadCollision { path });
    }

    ui.separator();
    ui.text_colored(theme::accent::GOLD, "Level Scene");
    let level_count = scene.map(|s| s.level_part_count()).unwrap_or(0);
    ui.text(format!("Placed instances: {level_count}"));
    if level_count > 0 && wide_button(ui, "Clear Level") {
        actions.borrow_mut().push(GuiAction::ClearLevel);
    }
    if wide_button(ui, "Unpack Deps...")
        && let Some(path) = crate::dialogs::pick_file("Overlord Map", &["omp"])
    {
        actions
            .borrow_mut()
            .push(GuiAction::UnpackLevelDependencies { omp_path: path });
    }

    // Body/FaceFX animation discovery is scoped to the CHARACTER, not to the
    // currently selected mesh: polySurface21 has no animations named after it.
    let character_name = selected_character
        .and_then(|i| character_index.characters.get(i))
        .map(|c| c.name.clone());
    let discovery_name = character_name.as_deref().unwrap_or(&r.display_name);
    let stem = r
        .display_name
        .split('.')
        .next()
        .unwrap_or(&r.display_name)
        .to_lowercase();
    let all_anims: Vec<&ResourceEntry> = resources
        .iter()
        .filter(|e| {
            let k = e.kind_name.to_lowercase();
            k.contains("animation") || k.contains("clip")
        })
        .collect();
    let in_character = |name: &str| -> bool {
        match *selected_character {
            Some(ch) => character_index
                .owner_of(name)
                .is_none_or(|owner| owner == ch),
            None => true,
        }
    };
    let matched: Vec<&ResourceEntry> = all_anims
        .iter()
        .copied()
        .filter(|e| {
            let name = e.display_name.to_lowercase();
            (name.contains(&stem) || name.contains(&discovery_name.to_lowercase()))
                && in_character(&e.display_name)
        })
        .collect();
    let anims = if matched.is_empty() {
        all_anims
            .iter()
            .copied()
            .filter(|e| in_character(&e.display_name))
            .collect()
    } else {
        matched
    };
    ui.text_colored(
        theme::accent::GOLD,
        format!("{} ({})", catalog.tr("ui.imgui.body_anims"), anims.len()),
    );
    ui.child_window("##body_anims")
        .size([0.0, 110.0])
        .border(true)
        .build(ui, || {
            for (i, a) in anims.iter().take(40).enumerate() {
                if ui
                    .selectable_config(&format!("{}: {}", i, a.display_name))
                    .selected(vp.body_anim == i)
                    .build()
                {
                    vp.body_anim = i;
                    actions
                        .borrow_mut()
                        .push(GuiAction::LoadAnim(PathBuf::from(&a.path)));
                }
            }
        });

    // FaceFX discovery scans the project tree — cache it per character/mesh.
    let stamp = file_stamp(Path::new(&r.path));
    let cache_key = format!("{}#{}", r.path, discovery_name);
    if facefx_cache.path != cache_key || facefx_cache.stamp != stamp {
        facefx_cache.path = cache_key.clone();
        facefx_cache.stamp = stamp;
        facefx_cache.clips = project
            .map(|p| discover_facefx_animations(discovery_name, &stem, Some(p)))
            .unwrap_or_default();
    }
    let facefx: Vec<_> = facefx_cache
        .clips
        .iter()
        .filter(|c| in_character(&c.name))
        .collect();
    ui.text_colored(
        theme::accent::GOLD,
        format!("{} ({})", catalog.tr("ui.imgui.facefx_anims"), facefx.len()),
    );
    ui.child_window("##facefx_anims")
        .size([0.0, 110.0])
        .border(true)
        .build(ui, || {
            for (i, clip) in facefx.iter().take(40).enumerate() {
                if ui
                    .selectable_config(&format!(
                        "{}: {} ({:.2}s)",
                        i, clip.name, clip.duration_seconds
                    ))
                    .selected(vp.facefx_anim == i)
                    .build()
                {
                    let json = serde_json::to_string(clip).unwrap_or_default();
                    actions.borrow_mut().push(GuiAction::LoadFaceFx {
                        index: i,
                        name: clip.name.clone(),
                        json,
                    });
                }
            }
        });
}
