//! Lip sync: phoneme events → viseme curves.
//!
//! Automatic phoneme recognition from raw audio is ASR, not FaceFX. FaceFX's
//! own lip-sync takes **phoneme timing events** (from a text aligner, a
//! phoneme track or manual authoring) and drives named viseme curves. This
//! module implements that second half: it maps phoneme labels to the
//! `Visime_*` channels found in the shipped graphs and generates smooth
//! attack/hold/release curves suitable for [`FxAnimSet`](super::runtime::FxAnimSet).
//!
//! Note: shipped O2 graphs contain up to 8 viseme channels (`Visime_T,S`,
//! `Visime_R`, `Visime_IH`, `Visime_OO_Narrow`, `Visime_F_V`, `Visime_EE_WIDE`,
//! `Visime_B_M_P`, `Visime_CheekForward`).

use crate::facefx_graph_eval::{ClipCurve, CurveKey};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// One timed phoneme event (label + start + duration in seconds).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PhonemeEvent {
    pub label: String,
    pub time: f32,
    pub duration: f32,
}

/// Maps a phoneme label (uppercase) to a viseme curve name.
#[derive(Debug, Clone, PartialEq)]
pub struct VisemeMap {
    map: HashMap<String, String>,
    default: String,
}

impl Default for VisemeMap {
    fn default() -> Self {
        let pairs: &[(&[&str], &str)] = &[
            (&["T", "S", "Z", "D", "TS"], "Visime_T,S"),
            (&["R", "ER", "AXR"], "Visime_R"),
            (&["IH", "I", "E", "EH", "AE"], "Visime_IH"),
            (&["UW", "OO", "O", "OW", "AO"], "Visime_OO_Narrow"),
            (&["F", "V"], "Visime_F_V"),
            (&["IY", "EE", "W", "EY"], "Visime_EE_WIDE"),
            (&["B", "M", "P"], "Visime_B_M_P"),
            (&["CH", "SH", "ZH", "JH"], "Visime_CheekForward"),
        ];
        let mut map = HashMap::new();
        for (labels, viseme) in pairs {
            for label in *labels {
                map.insert((*label).to_string(), (*viseme).to_string());
            }
        }
        Self {
            map,
            default: "Visime_CheekForward".into(),
        }
    }
}

impl VisemeMap {
    pub fn insert(&mut self, phoneme: impl Into<String>, viseme: impl Into<String>) {
        self.map
            .insert(phoneme.into().to_ascii_uppercase(), viseme.into());
    }
    pub fn viseme_for(&self, phoneme: &str) -> &str {
        self.map
            .get(&phoneme.to_ascii_uppercase())
            .map(String::as_str)
            .unwrap_or(&self.default)
    }
}

/// Generates viseme curves from phoneme events.
///
/// Each event produces a trapezoid on its target viseme: `attack` seconds ramp
/// up, a hold, then `release` seconds ramp down. Curves for unused visemes are
/// omitted. `end_time` caps the last curve and a final zero key closes it.
pub fn build_viseme_curves(
    events: &[PhonemeEvent],
    end_time: f32,
    map: &VisemeMap,
    attack: f32,
    release: f32,
) -> Vec<ClipCurve> {
    let mut grouped: HashMap<String, Vec<(f32, f32)>> = HashMap::new();
    for event in events {
        if event.duration <= 0.0 {
            continue;
        }
        let viseme = map.viseme_for(&event.label).to_string();
        let start = event.time.max(0.0);
        let end = (event.time + event.duration).min(end_time);
        if end <= start {
            continue;
        }
        let a = attack.min((end - start) * 0.5);
        let r = release.min((end - start) * 0.5);
        grouped.entry(viseme).or_default().extend([
            (start, 0.0),
            (start + a, 1.0),
            (end - r, 1.0),
            (end, 0.0),
        ]);
    }

    let mut curves: Vec<ClipCurve> = grouped
        .into_iter()
        .map(|(name, mut points)| {
            points.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
            // Merge duplicate times by keeping the maximum value.
            let mut merged: Vec<(f32, f32)> = Vec::new();
            for (t, v) in points {
                if let Some(last) = merged.last_mut()
                    && (last.0 - t).abs() < 1e-5
                {
                    last.1 = last.1.max(v);
                } else {
                    merged.push((t, v));
                }
            }
            // Ramp keys carry zero tangents (clean trapezoid, no overshoot).
            let keys = merged
                .into_iter()
                .map(|(time, value)| CurveKey {
                    time,
                    value,
                    in_tangent: 0.0,
                    out_tangent: 0.0,
                })
                .collect();
            ClipCurve { name, keys }
        })
        .collect();
    curves.sort_by(|a, b| a.name.cmp(&b.name));
    curves
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_phonemes_to_visemes() {
        let m = VisemeMap::default();
        assert_eq!(m.viseme_for("S"), "Visime_T,S");
        assert_eq!(m.viseme_for("f"), "Visime_F_V");
        assert_eq!(m.viseme_for("UW"), "Visime_OO_Narrow");
        assert_eq!(m.viseme_for("UNKNOWN"), "Visime_CheekForward");
    }

    #[test]
    fn builds_trapezoid_curves() {
        let events = vec![PhonemeEvent {
            label: "S".into(),
            time: 0.1,
            duration: 0.4,
        }];
        let curves = build_viseme_curves(&events, 1.0, &VisemeMap::default(), 0.05, 0.05);
        assert_eq!(curves.len(), 1);
        assert_eq!(curves[0].name, "Visime_T,S");
        assert_eq!(curves[0].keys.len(), 4);
        assert_eq!(curves[0].keys[0].value, 0.0);
        assert_eq!(curves[0].keys[1].value, 1.0);
        assert_eq!(curves[0].keys[3].value, 0.0);
    }
}
