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
}
