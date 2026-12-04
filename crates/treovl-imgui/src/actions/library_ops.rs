//! Library, quest and voice commands.
use super::*;

impl App {
    pub(crate) fn handle_library_action(&mut self, action: GuiAction) {
        match action {
            GuiAction::ScanAssetLibrary { root } => {
                use treovl_core::engine::project::AssetLibrary;
                match AssetLibrary::scan(&root) {
                    Ok(lib) => {
                        let count = lib.assets.len();
                        let quests = lib.quests.len();
                        self.library_root = Some(root.clone());
                        self.game_root = Some(root.clone());
                        self.asset_library = lib;
                        self.log(format!(
                            "[+] Asset library: {count} assets, {quests} quests from {}",
                            root.display()
                        ));
                    }
                    Err(e) => self.log(format!("[!] Library scan failed: {e}")),
                }
            }
            GuiAction::ScanUnpackedFolder { root } => {
                use treovl_core::engine::project::AssetLibrary;
                match AssetLibrary::scan_unpacked(&root) {
                    Ok(lib) => {
                        let count = lib.assets.len();
                        self.library_root = Some(root.clone());
                        self.asset_library = lib;
                        self.log(format!(
                            "[+] Asset library: {count} assets from {}",
                            root.display()
                        ));
                    }
                    Err(e) => self.log(format!("[!] Library scan failed: {e}")),
                }
            }
            GuiAction::ScanEffects { root } => {
                let mut packs = Vec::new();
                if let Ok(entries) = std::fs::read_dir(&root) {
                    for entry in entries.flatten() {
                        let path = entry.path();
                        if path.extension().and_then(|ext| ext.to_str()).is_some_and(|ext| {
                            ext.eq_ignore_ascii_case("prp") || ext.eq_ignore_ascii_case("psp")
                        }) {
                            packs.push(path);
                        }
                    }
                }
                packs.sort();
                let count = packs.len();
                self.effects_editor.resources = Some(root.clone());
                self.effects_editor.packs = packs;
                self.effects_editor.pack_index = 0;
                self.effects_editor.loaded = None;
                self.effects_editor.effects.clear();
                self.effects_editor.actions.clear();
                self.effects_editor.selected = None;
                self.effects_editor.status.clear();
                self.log(format!(
                    "[+] Effect packs: {count} in {}",
                    root.display()
                ));
            }
            GuiAction::LoadEffects { pack } => self.load_effects_pack(&pack),
            GuiAction::SaveEffect {
                pack,
                id,
                name,
                flag,
            } => {
                use treovl_core::engine::assets::logic::effect::{
                    EFFECT_CLASS, record_of_pack, replace_record_in_pack, set_record_field,
                    set_record_name,
                };
                let result = (|| -> anyhow::Result<()> {
                    let data = std::fs::read(&pack)?;
                    let record = record_of_pack(&data, EFFECT_CLASS, id)?;
                    let record = set_record_name(&record, &name)?;
                    let record = set_record_field(&record, 23, Some(&[flag]))?;
                    let edited = replace_record_in_pack(&data, EFFECT_CLASS, id, &record)?;
                    std::fs::write(&pack, edited)?;
                    Ok(())
                })();
                match result {
                    Ok(()) => {
                        self.log(format!("[+] Effect {id} saved to {}", pack.display()));
                        self.load_effects_pack(&pack);
                        let index = self
                            .effects_editor
                            .effects
                            .iter()
                            .position(|effect| effect.global_id == id);
                        self.effects_editor.selected = index;
                        if let Some(effect) = index.and_then(|i| self.effects_editor.effects.get(i)) {
                            self.effects_editor.name_input = effect.name.clone();
                            self.effects_editor.flag_input = effect.flag as i32;
                        }
                    }
                    Err(e) => self.log(format!("[!] Effect save failed: {e}")),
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
                        Ok(()) => {
                            self.log(format!("[+] Saved quest archive: {}", source.display()))
                        }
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
            _ => {}
        }
    }

    /// Read one pack's effects and actions into the effects editor.
    pub(crate) fn load_effects_pack(&mut self, pack: &std::path::Path) {
        use treovl_core::engine::assets::logic::effect::{
            actions_of_pack_with_unparsed, effects_of_pack_with_unparsed,
        };
        let data = match std::fs::read(pack) {
            Ok(data) => data,
            Err(e) => {
                self.log(format!("[!] Cannot read {}: {e}", pack.display()));
                return;
            }
        };
        let effects = effects_of_pack_with_unparsed(&data);
        let actions = actions_of_pack_with_unparsed(&data);
        match (effects, actions) {
            (Ok((effects, unparsed_effects)), Ok((actions, unparsed_actions))) => {
                let effect_count = effects.len();
                let action_count = actions.len();
                self.effects_editor.loaded = Some(pack.to_path_buf());
                self.effects_editor.effects = effects;
                self.effects_editor.actions = actions;
                self.effects_editor.unparsed_effects = unparsed_effects.len();
                self.effects_editor.unparsed_actions = unparsed_actions.len();
                self.effects_editor.selected = None;
                self.effects_editor.status = format!(
                    "{}: {effect_count} effects, {action_count} actions",
                    pack.display()
                );
                self.log(format!(
                    "[+] Effects: {effect_count} effects, {action_count} actions from {}",
                    pack.display()
                ));
            }
            (Err(e), _) | (_, Err(e)) => self.log(format!("[!] Effect read failed: {e}")),
        }
    }
}
