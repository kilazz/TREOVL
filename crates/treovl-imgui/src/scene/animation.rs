//! NLA, animation and FaceFX clip handling.
use super::*;

impl SceneRenderer {
    pub fn refresh_master(&mut self) {
        let mut duration = 0.1f32;
        let mut fps = 30.0f32;
        let mut got_fps = false;
        for track in &self.tracks {
            let Some(clip) = track.clip.as_ref() else {
                continue;
            };
            duration =
                duration.max(track.offset + clip.duration_seconds / track.time_scale.max(0.01));
            if !got_fps {
                fps = clip.frame_rate.max(1.0);
                got_fps = true;
            }
        }
        self.duration = duration;
        self.frame_rate = fps;
    }

    /// Load a FaceFX clip into the FaceFX NLA track. Discovered clips are
    /// already parsed `AnimationClip`s — the chunk importer caused the old
    /// "Container header truncated" errors.
    pub fn load_face_animation(&mut self, bytes: &[u8], json: bool) -> Result<String> {
        let clip = parse_face_clip(bytes, json)?;
        let name = clip.name.clone();
        if let Some(track) = self
            .tracks
            .iter_mut()
            .find(|t| t.name.eq_ignore_ascii_case("FaceFX"))
        {
            track.clip = Some(clip.clone());
            track.offset = 0.0;
            track.time_scale = 1.0;
            track.muted = false;
        } else {
            let mut track =
                NlaTrack::new(self.tracks.len() as u64, "FaceFX", [1.0, 0.70, 0.25, 1.0]);
            track.clip = Some(clip.clone());
            self.tracks.push(track);
        }
        self.time = 0.0;
        self.playing = true;
        self.refresh_master();
        self.dirty = true;
        Ok(name)
    }

    /// Read-only info for the inline FaceFX counter on the master strip.
    pub fn face_timeline(&self) -> Option<(f32, f32, f32)> {
        let track = self
            .tracks
            .iter()
            .find(|t| t.name.eq_ignore_ascii_case("FaceFX"))?;
        let clip = track.clip.as_ref()?;
        let scale = track.time_scale.max(0.01);
        let local = (self.time - track.offset).clamp(0.0, clip.duration_seconds / scale);
        Some((local * scale, clip.duration_seconds, clip.frame_rate))
    }

    pub fn load_animation(&mut self, bytes: &[u8], json: bool) -> Result<String> {
        use treovl_core::engine::assets::animation::{
            import_animation_from_json, parse_animation_clip,
        };
        let clip = if json {
            let raw = import_animation_from_json(std::str::from_utf8(bytes)?, &[])?;
            parse_animation_clip(&raw)?
        } else {
            parse_animation_clip(bytes)?
        };
        let name = clip.name.clone();
        if let Some(track) = self.tracks.first_mut() {
            track.clip = Some(clip.clone());
            track.offset = 0.0;
            track.time_scale = 1.0;
            track.muted = false;
        } else {
            let mut track = NlaTrack::new(0, "Body", [0.30, 0.65, 1.0, 1.0]);
            track.clip = Some(clip.clone());
            self.tracks.push(track);
        }
        self.time = 0.0;
        self.playing = true;
        self.refresh_master();
        self.dirty = true;
        Ok(name)
    }
    pub fn toggle_play(&mut self) {
        self.playing = !self.playing;
        self.dirty = true;
    }
    pub fn play(&mut self) {
        self.playing = true;
        self.dirty = true;
    }
    pub fn is_playing(&self) -> bool {
        self.playing
    }
    pub fn timeline(&self) -> (f32, f32, f32) {
        (self.time, self.duration, self.frame_rate)
    }
    /// One master playhead; every NLA strip samples its own local time.
    pub fn set_time(&mut self, t: f32) {
        self.time = t.clamp(0.0, self.duration);
        self.dirty = true;
    }

}

/// FaceFX discovery yields a ready `AnimationClip` serialized as JSON. It is
/// NOT a raw PRP chunk, so it must never go through `import_animation_from_json`.
pub(crate) fn parse_face_clip(bytes: &[u8], json: bool) -> anyhow::Result<AnimationClip> {
    if json {
        Ok(serde_json::from_slice::<AnimationClip>(bytes)?)
    } else {
        Ok(treovl_core::engine::assets::animation::parse_animation_clip(bytes)?)
    }
}
