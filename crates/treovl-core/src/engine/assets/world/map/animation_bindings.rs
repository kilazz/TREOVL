//! Actor animation bindings declared by OMP cutscenes.
//!
//! Cutscene tracks name the exact body clip and FaceFX clip an actor should
//! play (`ActorAnimation` / `FaceExpression` tracks). This module turns those
//! tracks into a small lookup table keyed by the normalized character id so a
//! level actor can use the authored clip instead of an arbitrary first match.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::engine::project::normalize_asset_tag;

use super::types::CutsceneSequenceJson;

/// Body / FaceFX clip names authored for one actor in a level.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ActorClipNames {
    /// `ActorAnimation` track label, e.g. `[MINION_MASTER]ANIM\1`.
    pub body_identity: Option<String>,
    /// `animation` field of the track (often names a FaceFX cue).
    pub body: Option<String>,
    pub face: Option<String>,
}

fn character_key(label: &str, target: Option<&str>) -> String {
    if let Some(open) = label.find('[')
        && let Some(close) = label[open + 1..].find(']')
    {
        return normalize_asset_tag(&label[open + 1..open + 1 + close]);
    }
    target.map(normalize_asset_tag).unwrap_or_default()
}

/// Collect the first authored body/FaceFX clip per actor from cutscene tracks.
pub fn collect_actor_clip_bindings(
    cutscenes: &[CutsceneSequenceJson],
) -> BTreeMap<String, ActorClipNames> {
    let mut bindings: BTreeMap<String, ActorClipNames> = BTreeMap::new();
    for sequence in cutscenes {
        for event in &sequence.events {
            for track in &event.tracks {
                let Some(clip) = track.animation.as_deref() else {
                    continue;
                };
                if clip.is_empty() {
                    continue;
                }
                match track.track_type.as_str() {
                    "ActorAnimation" => {
                        let key = character_key(&track.label, track.target.as_deref());
                        if !key.is_empty() {
                            let entry = bindings.entry(key).or_default();
                            if entry.body.is_none() {
                                entry.body = Some(clip.to_string());
                            }
                            if entry.body_identity.is_none() {
                                entry.body_identity = Some(track.label.clone());
                            }
                        }
                    }
                    "FaceExpression" => {
                        let key = track
                            .target
                            .as_deref()
                            .map(normalize_asset_tag)
                            .unwrap_or_default();
                        if !key.is_empty() {
                            let entry = bindings.entry(key).or_default();
                            if entry.face.is_none() {
                                entry.face = Some(clip.to_string());
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    bindings
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::assets::world::map::types::{
        CutsceneEventJson, CutsceneSequenceJson, CutsceneTrackJson,
    };

    #[test]
    fn reads_actor_animation_and_face_expression_tracks() {
        let sequence = CutsceneSequenceJson {
            id: "CS_TEST".into(),
            events: vec![CutsceneEventJson {
                name: "event".into(),
                description: None,
                tracks: vec![
                    CutsceneTrackJson {
                        track_type: "ActorAnimation".into(),
                        label: "[MINION_MASTER]ANIM\\1".into(),
                        script_code: None,
                        target: Some("Animation".into()),
                        animation: Some("d1_main@100@10".into()),
                        subject: None,
                        time: None,
                        camera_id: None,
                        order: None,
                        duration: None,
                    },
                    CutsceneTrackJson {
                        track_type: "FaceExpression".into(),
                        label: "Face Expression".into(),
                        script_code: None,
                        target: Some("minionmaster".into()),
                        animation: Some("d1_main@100@10".into()),
                        subject: None,
                        time: None,
                        camera_id: None,
                        order: None,
                        duration: None,
                    },
                ],
            }],
        };
        let bindings = collect_actor_clip_bindings(&[sequence]);
        let entry = bindings.get("minionmaster").expect("binding");
        assert_eq!(entry.body.as_deref(), Some("d1_main@100@10"));
        assert_eq!(
            entry.body_identity.as_deref(),
            Some("[MINION_MASTER]ANIM\\1")
        );
        assert_eq!(entry.face.as_deref(), Some("d1_main@100@10"));
    }
}
