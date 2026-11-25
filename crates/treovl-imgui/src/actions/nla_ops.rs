//! NLA track and keyframe commands.
use crate::state::*;
use std::path::Path;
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

impl App {
    pub(crate) fn handle_nla_action(&mut self, action: GuiAction) {
        match action {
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
            GuiAction::NlaToggleLoop(track) => {
                if let Some(s) = self.scene.as_mut() {
                    if let Some(t) = s.nla_tracks_mut().get_mut(track) {
                        t.loop_enabled = !t.loop_enabled;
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
            _ => unreachable!("non-NLA action in NLA handler"),
        }
    }
}
