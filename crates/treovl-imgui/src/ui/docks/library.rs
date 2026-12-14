use super::*;

#[allow(clippy::too_many_arguments)]
pub(super) fn draw_library_tab(
    ui: &Ui,
    library: &treovl_core::engine::project::AssetLibrary,
    library_root: Option<&PathBuf>,
    filter: &mut String,
    l10n_filter: &mut String,
    kind: &mut treovl_core::engine::project::LibraryKind,
    selected_quest: &mut Option<usize>,
    selected_asset: &mut Option<usize>,
    fields: &mut [String; 4],
    stage: &mut String,
    loaded: &mut Option<usize>,
    source_packs: &mut bool,
    actions: &Rc<RefCell<Vec<GuiAction>>>,
) {
    use treovl_core::engine::project::LibraryKind;

    ui.text_colored(
        theme::accent::GOLD,
        format!(
            "Library: {} assets | {} quests",
            library.assets.len(),
            library.quests.len()
        ),
    );
    if let Some(root) = library_root {
        ui.text_disabled(format!("Root: {}", root.display()));
        ui.same_line();
        // One switch for both scans: unpacked Extract or the game's packs.
        let modes = ["Extract", "Game packs"];
        let mut mode = usize::from(*source_packs);
        ui.set_next_item_width(110.0);
        ui.combo("##asset_source", &mut mode, &modes, |label| {
            std::borrow::Cow::Borrowed(*label)
        });
        *source_packs = mode == 1;
        ui.same_line();
        if wide_button(ui, "Rescan") {
            actions.borrow_mut().push(if *source_packs {
                GuiAction::ScanAssetPacks { root: root.clone() }
            } else {
                GuiAction::ScanAssetLibrary { root: root.clone() }
            });
        }
        ui.same_line();
        if wide_button(ui, "Verify") {
            actions
                .borrow_mut()
                .push(GuiAction::VerifyExtract { root: root.clone() });
        }
    } else if wide_button(ui, "Scan Resources...")
        && let Some(root) = crate::dialogs::pick_folder()
    {
        actions
            .borrow_mut()
            .push(GuiAction::ScanAssetLibrary { root });
    }

    ui.input_text("##library_filter", filter)
        .hint("(?) Filter by name or identity...")
        .build();
    ui.separator();

    let kinds = [
        LibraryKind::Mesh,
        LibraryKind::Animation,
        LibraryKind::Texture,
        LibraryKind::Shader,
        LibraryKind::Script,
        LibraryKind::Vfx,
        LibraryKind::Font,
        LibraryKind::Voice,
        LibraryKind::Localization,
        LibraryKind::Quest,
        LibraryKind::Level,
        LibraryKind::System,
        LibraryKind::Other,
    ];
    for chunk in kinds.chunks(6) {
        for item in chunk {
            if ui.button_with_size(item.label(), [74.0, 22.0]) {
                *kind = *item;
            }
            ui.same_line();
        }
        ui.new_line();
    }
    ui.separator();

    let needle = filter.to_ascii_lowercase();
    ui.child_window("##library_assets")
        .size([0.0, 170.0])
        .build(ui, || {
            let mut shown = 0usize;
            for (index, asset) in library.assets.iter().enumerate() {
                if asset.kind != *kind {
                    continue;
                }
                if !needle.is_empty()
                    && !asset.display_name.to_ascii_lowercase().contains(&needle)
                    && !asset.identity.to_ascii_lowercase().contains(&needle)
                {
                    continue;
                }
                let label = format!(
                    "{}  {}  [{}]",
                    asset.kind.label(),
                    asset.display_name,
                    asset.project
                );
                if ui
                    .selectable_config(label)
                    .selected(*selected_asset == Some(index))
                    .build()
                {
                    *selected_asset = Some(index);
                }
                shown += 1;
                if shown >= 250 {
                    ui.text_disabled("... list truncated");
                    break;
                }
            }
            if shown == 0 {
                ui.text_disabled("No matching assets");
            }
        });

    if let Some(index) = *selected_asset
        && let Some(asset) = library.assets.get(index)
    {
        ui.text_colored(theme::accent::MINT, asset.display_name.clone());
        ui.text_disabled(format!("Identity: {}", asset.identity));
        ui.text_disabled(format!(
            "Chunk: {} ({})",
            asset.chunk_path.display(),
            asset.project
        ));
        if asset.kind == treovl_core::engine::project::LibraryKind::Font
            && let Some(bytes) = library.read_asset(asset)
            && let Ok(json) = treovl_core::engine::assets::font::export_font_to_json(&bytes)
        {
            ui.text_wrapped(json.lines().take(12).collect::<Vec<_>>().join("\n"));
        }
    }

    ui.separator();
    ui.text_colored(
        theme::accent::MINT,
        format!("Quests ({})", library.quests.len()),
    );
    ui.child_window("##library_quests")
        .size([0.0, 120.0])
        .build(ui, || {
            for (i, quest) in library.quests.iter().enumerate() {
                let label = format!("{:>3} | {} | stage {}", i, quest.name, quest.stage);
                if ui
                    .selectable_config(label)
                    .selected(*selected_quest == Some(i))
                    .build()
                {
                    *selected_quest = Some(i);
                }
            }
        });

    if let Some(index) = *selected_quest
        && let Some(quest) = library.quests.get(index)
    {
        if *loaded != Some(index) {
            *loaded = Some(index);
            fields[0] = quest.name.clone();
            fields[1] = quest.description.clone();
            fields[2] = quest.done.clone();
            fields[3] = quest.done_event.clone();
            *stage = quest.stage.to_string();
        }
        ui.input_text("##quest_name", &mut fields[0]).build();
        ui.input_text("##quest_desc", &mut fields[1]).build();
        ui.input_text("##quest_done", &mut fields[2]).build();
        ui.input_text("##quest_event", &mut fields[3]).build();
        ui.input_text("##quest_stage", stage).build();
        if wide_button(ui, "Apply Quest") {
            for (field, value) in [
                (crate::state::QuestField::Name, fields[0].clone()),
                (crate::state::QuestField::Description, fields[1].clone()),
                (crate::state::QuestField::Done, fields[2].clone()),
                (crate::state::QuestField::DoneEvent, fields[3].clone()),
                (crate::state::QuestField::Stage, stage.clone()),
            ] {
                actions.borrow_mut().push(GuiAction::SetQuestField {
                    index,
                    field,
                    value,
                });
            }
        }
        ui.same_line();
        if let Some(source) = library.quest_sources.get(index)
            && wide_button(ui, "Save SPF")
        {
            actions.borrow_mut().push(GuiAction::SaveQuestSpf {
                source: source.clone(),
            });
        }
    }

    ui.separator();
    ui.text_colored(
        theme::accent::GOLD,
        format!("Voice packages ({})", library.voice_packages.len()),
    );
    if library.voice_packages.is_empty() {
        ui.text_disabled("No voice packages found");
    }
    for (index, (language, path, package)) in library.voice_packages.iter().take(10).enumerate() {
        let _id = ui.push_id(index as i32);
        let file_name = path
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        ui.text(format!(
            "{} | bank {} | {} cues | {}",
            language,
            package.voice_bank_id,
            package.voice_cues.len(),
            file_name
        ));
        ui.text_disabled(format!("CLB: {}", package.base_voice_clb));
        if let Some(mappings) = library.voice_mappings.get(index) {
            for mapping in mappings.iter().take(3) {
                ui.text_disabled(format!(
                    "  cue {} [{}] -> {}",
                    mapping.cue_id, mapping.sample_id, mapping.cue_name
                ));
            }
            if mappings.len() > 3 {
                ui.text_disabled(format!("  ... {} more cues", mappings.len() - 3));
            }
        }
        if wide_button(ui, "Extract WAVs") {
            actions.borrow_mut().push(GuiAction::ExtractVoiceSamples {
                source: path.clone(),
            });
        }
        drop(_id);
    }

    ui.separator();
    ui.text_colored(
        theme::accent::GOLD,
        format!("Localization ({} lines)", library.localization.len()),
    );
    ui.input_text("##l10n_filter", l10n_filter)
        .hint("(?) Filter by text id or line...")
        .build();
    ui.child_window("##l10n_list")
        .size([0.0, 110.0])
        .build(ui, || {
            let needle = l10n_filter.to_ascii_lowercase();
            let mut shown = 0usize;
            for entry in library.localization.iter() {
                if !needle.is_empty()
                    && !entry.text_id.to_ascii_lowercase().contains(&needle)
                    && !entry.english.to_ascii_lowercase().contains(&needle)
                {
                    continue;
                }
                ui.text(format!("{} | {}", entry.text_id, entry.english));
                ui.text_disabled(format!(
                    "  FR {} | DE {} | ES {} | IT {}",
                    entry.french, entry.german, entry.spanish, entry.italian
                ));
                shown += 1;
                if shown >= 30 {
                    ui.text_disabled("... list truncated");
                    break;
                }
            }
            if shown == 0 {
                ui.text_disabled("No matching lines");
            }
        });
}
