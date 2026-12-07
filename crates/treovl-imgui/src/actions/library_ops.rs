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
            GuiAction::ScanAssetPacks { root } => {
                use treovl_core::engine::project::AssetLibrary;
                match AssetLibrary::scan_packs(&root) {
                    Ok(lib) => {
                        let count = lib.assets.len();
                        self.library_root = Some(root.clone());
                        self.game_root = Some(root.clone());
                        self.asset_library = lib;
                        self.log(format!(
                            "[+] Asset library from game packs: {count} records from {}",
                            root.display()
                        ));
                    }
                    Err(e) => self.log(format!("[!] Pack library scan failed: {e}")),
                }
            }
            GuiAction::VerifyExtract { root } => {
                use treovl_core::engine::project::verify_extract;
                match verify_extract(&root) {
                    Ok(report) => {
                        self.log(format!(
                            "[*] Extract check: {} packs compared ({} absent), pack records {}, files {}, missing {}, extra {}",
                            report.packs_checked,
                            report.packs_absent.len(),
                            report.pack_records,
                            report.extract_files,
                            report.missing,
                            report.extra
                        ));
                        for entry in report.missing_samples.iter().take(5) {
                            self.log(format!("    MISSING {entry}"));
                        }
                        for pack in report.packs_absent.iter().take(5) {
                            self.log(format!("    ABSENT {pack}"));
                        }
                        if report.is_complete() {
                            self.log("[+] Extract is complete");
                        } else {
                            self.log(
                                "[!] Extract differs from the packs; run Mass Unpack to repair it",
                            );
                        }
                    }
                    Err(e) => self.log(format!("[!] Extract check failed: {e}")),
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
                        if path
                            .extension()
                            .and_then(|ext| ext.to_str())
                            .is_some_and(|ext| {
                                ext.eq_ignore_ascii_case("prp") || ext.eq_ignore_ascii_case("psp")
                            })
                        {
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
                self.effects_editor.undo_stack.clear();
                self.effects_editor.redo_stack.clear();
                self.log(format!("[+] Effect packs: {count} in {}", root.display()));
            }
            GuiAction::LoadEffects { pack } => {
                self.effects_editor.undo_stack.clear();
                self.effects_editor.redo_stack.clear();
                self.load_effects_pack(&pack)
            }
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
                let mut prev_data: Option<Vec<u8>> = None;
                let result = (|| -> anyhow::Result<()> {
                    let data = std::fs::read(&pack)?;
                    prev_data = Some(data.clone());
                    let record = record_of_pack(&data, EFFECT_CLASS, id)?;
                    let record = set_record_name(&record, &name)?;
                    let record = set_record_field(&record, 23, Some(&[flag]))?;
                    let edited = replace_record_in_pack(&data, EFFECT_CLASS, id, &record)?;
                    self.backup_effects_pack(&pack, &data);
                    std::fs::write(&pack, edited)?;
                    Ok(())
                })();
                if result.is_ok()
                    && let Some(data) = prev_data
                {
                    self.effects_editor.undo_stack.push(data);
                    self.effects_editor.redo_stack.clear();
                }
                match result {
                    Ok(()) => {
                        self.log(format!("[+] Effect {id} saved to {}", pack.display()));
                        self.reload_effects_pack(&pack, id);
                    }
                    Err(e) => self.log(format!("[!] Effect save failed: {e}")),
                }
            }
            GuiAction::EditEffect { pack, id, op } => {
                use crate::state::EffectOp;
                use treovl_core::engine::assets::logic::effect::{
                    EFFECT_CLASS, duplicate_emitter, duplicate_event, record_of_pack,
                    remove_emitter, remove_event, replace_record_in_pack, set_emitter_field,
                    set_event_field,
                };
                let mut prev_data: Option<Vec<u8>> = None;
                let result = (|| -> anyhow::Result<()> {
                    let data = std::fs::read(&pack)?;
                    prev_data = Some(data.clone());
                    let record = record_of_pack(&data, EFFECT_CLASS, id)?;
                    let edited = match &op {
                        EffectOp::SetEmitterField {
                            emitter,
                            field,
                            payload,
                        } => set_emitter_field(&record, *emitter, *field, Some(payload))?,
                        EffectOp::SetEventField {
                            emitter,
                            event,
                            field,
                            payload,
                        } => set_event_field(&record, *emitter, *event, *field, Some(payload))?,
                        EffectOp::RemoveEmitter { emitter } => remove_emitter(&record, *emitter)?,
                        EffectOp::DuplicateEmitter { emitter } => {
                            duplicate_emitter(&record, *emitter)?
                        }
                        EffectOp::RemoveEvent { emitter, event } => {
                            remove_event(&record, *emitter, *event)?
                        }
                        EffectOp::DuplicateEvent { emitter, event } => {
                            duplicate_event(&record, *emitter, *event)?
                        }
                    };
                    let edited = replace_record_in_pack(&data, EFFECT_CLASS, id, &edited)?;
                    self.backup_effects_pack(&pack, &data);
                    std::fs::write(&pack, edited)?;
                    Ok(())
                })();
                if result.is_ok()
                    && let Some(data) = prev_data.take()
                {
                    self.effects_editor.undo_stack.push(data);
                    self.effects_editor.redo_stack.clear();
                }
                match result {
                    Ok(()) => {
                        self.log(format!("[+] Effect {id} edited in {}", pack.display()));
                        self.reload_effects_pack(&pack, id);
                    }
                    Err(e) => self.log(format!("[!] Effect edit failed: {e}")),
                }
            }
            GuiAction::EditAction {
                pack,
                id,
                event,
                field,
                payload,
            } => {
                use treovl_core::engine::assets::logic::effect::{
                    ACTION_CLASS, record_of_pack, replace_record_in_pack, set_action_event_field,
                };
                let mut prev_data: Option<Vec<u8>> = None;
                let result = (|| -> anyhow::Result<()> {
                    let data = std::fs::read(&pack)?;
                    prev_data = Some(data.clone());
                    let record = record_of_pack(&data, ACTION_CLASS, id)?;
                    let edited = set_action_event_field(&record, event, field, Some(&payload))?;
                    let edited = replace_record_in_pack(&data, ACTION_CLASS, id, &edited)?;
                    self.backup_effects_pack(&pack, &data);
                    std::fs::write(&pack, edited)?;
                    Ok(())
                })();
                if result.is_ok()
                    && let Some(data) = prev_data.take()
                {
                    self.effects_editor.undo_stack.push(data);
                    self.effects_editor.redo_stack.clear();
                }
                match result {
                    Ok(()) => {
                        self.log(format!("[+] Action {id} edited in {}", pack.display()));
                        self.load_effects_pack(&pack);
                    }
                    Err(e) => self.log(format!("[!] Action edit failed: {e}")),
                }
            }
            GuiAction::EditActionOp { pack, id, op } => {
                use crate::state::ActionOp;
                use treovl_core::engine::assets::logic::effect::{
                    ACTION_CLASS, record_of_pack, remove_action_event, replace_record_in_pack,
                    set_record_field,
                };
                let mut prev_data: Option<Vec<u8>> = None;
                let result = (|| -> anyhow::Result<()> {
                    let data = std::fs::read(&pack)?;
                    prev_data = Some(data.clone());
                    let record = record_of_pack(&data, ACTION_CLASS, id)?;
                    let edited = match &op {
                        ActionOp::SetField { field, payload } => match payload {
                            Some(payload) => set_record_field(&record, *field, Some(payload))?,
                            None => set_record_field(&record, *field, None)?,
                        },
                        ActionOp::SetProperty { field, payload } => {
                            use treovl_core::engine::assets::logic::effect::set_action_property;
                            set_action_property(&record, *field, payload.as_deref())?
                        }
                        ActionOp::SetEventField {
                            event,
                            field,
                            payload,
                        } => {
                            use treovl_core::engine::assets::logic::effect::set_action_event_field;
                            set_action_event_field(&record, *event, *field, Some(payload))?
                        }
                        ActionOp::RemoveEvent { event } => remove_action_event(&record, *event)?,
                        ActionOp::DuplicateEvent { event } => {
                            use treovl_core::engine::assets::logic::effect::duplicate_action_event;
                            duplicate_action_event(&record, *event)?
                        }
                    };
                    let edited = replace_record_in_pack(&data, ACTION_CLASS, id, &edited)?;
                    self.backup_effects_pack(&pack, &data);
                    std::fs::write(&pack, edited)?;
                    Ok(())
                })();
                if result.is_ok()
                    && let Some(data) = prev_data.take()
                {
                    self.effects_editor.undo_stack.push(data);
                    self.effects_editor.redo_stack.clear();
                }
                match result {
                    Ok(()) => {
                        self.log(format!("[+] Action {id} edited in {}", pack.display()));
                        self.load_effects_pack(&pack);
                    }
                    Err(e) => self.log(format!("[!] Action edit failed: {e}")),
                }
            }
            GuiAction::UndoEffects => {
                if let Some(pack) = self.effects_editor.loaded.clone() {
                    if let Some(prev) = self.effects_editor.undo_stack.pop() {
                        if let Ok(current) = std::fs::read(&pack) {
                            self.effects_editor.redo_stack.push(current);
                        }
                        match std::fs::write(&pack, prev) {
                            Ok(()) => {
                                self.log(format!("[+] Undo effect edit in {}", pack.display()));
                                self.load_effects_pack(&pack);
                            }
                            Err(e) => self.log(format!("[!] Undo failed: {e}")),
                        }
                    } else {
                        self.log("[!] Nothing to undo".to_string());
                    }
                }
            }
            GuiAction::RedoEffects => {
                if let Some(pack) = self.effects_editor.loaded.clone() {
                    if let Some(next) = self.effects_editor.redo_stack.pop() {
                        if let Ok(current) = std::fs::read(&pack) {
                            self.effects_editor.undo_stack.push(current);
                        }
                        match std::fs::write(&pack, next) {
                            Ok(()) => {
                                self.log(format!("[+] Redo effect edit in {}", pack.display()));
                                self.load_effects_pack(&pack);
                            }
                            Err(e) => self.log(format!("[!] Redo failed: {e}")),
                        }
                    } else {
                        self.log("[!] Nothing to redo".to_string());
                    }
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

    /// Keep the untouched pack once, next to it, before the first write.
    fn backup_effects_pack(&self, pack: &std::path::Path, data: &[u8]) {
        if !self.effects_editor.backup {
            return;
        }
        let name = pack
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let backup = pack.with_file_name(format!("{name}.treovl.bak"));
        if backup.exists() {
            return;
        }
        if let Err(e) = std::fs::write(&backup, data) {
            self.log(format!("[!] Backup failed: {e}"));
        }
    }

    /// Reload the pack and keep the edited effect and its selection visible.
    fn reload_effects_pack(&mut self, pack: &std::path::Path, id: u32) {
        let emitter = self.effects_editor.emitter_selected;
        let event = self.effects_editor.event_selected;
        self.load_effects_pack(pack);
        let index = self
            .effects_editor
            .effects
            .iter()
            .position(|effect| effect.global_id == id);
        self.effects_editor.selected = index;
        let Some(effect) = index.and_then(|index| self.effects_editor.effects.get(index)) else {
            return;
        };
        let name = effect.name.clone();
        let flag = effect.flag;
        let emitter = emitter.filter(|id| effect.emitter(*id).is_some());
        let event = emitter
            .and_then(|id| effect.emitter(id))
            .and_then(|emitter| {
                event.filter(|id| emitter.events.iter().any(|event| event.id == *id))
            });
        self.effects_editor.name_input = name;
        self.effects_editor.flag_input = flag as i32;
        self.effects_editor.emitter_selected = emitter;
        self.effects_editor.event_selected = event;
        self.effects_editor.field_selected = None;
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
