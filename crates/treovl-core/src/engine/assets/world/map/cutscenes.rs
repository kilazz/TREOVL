use super::types::*;
use crate::engine::format::read_length_prefixed_string;

fn extract_lua_source(data: &[u8]) -> Option<String> {
    let mut best_script = String::new();
    let mut pos = 0;
    while pos < data.len().saturating_sub(4) {
        let len =
            u32::from_le_bytes([data[pos], data[pos + 1], data[pos + 2], data[pos + 3]]) as usize;
        if len > 10 && len < 500_000 && pos + 4 + len <= data.len() {
            let slice = &data[pos + 4..pos + 4 + len];
            let clean = slice.strip_suffix(&[0]).unwrap_or(slice);

            if clean
                .iter()
                .all(|&b| b.is_ascii_whitespace() || (0x20..=0x7E).contains(&b))
                && let Ok(s) = std::str::from_utf8(clean)
            {
                let is_code = s.contains("--")
                    || s.contains("function ")
                    || s.contains("SetState")
                    || s.contains("if ")
                    || s.contains("GetMeta")
                    || s.contains("Print(");
                if is_code && s.len() > best_script.len() {
                    best_script = s.trim().to_string();
                }
            }
        }
        pos += 1;
    }

    if !best_script.is_empty() {
        Some(best_script)
    } else {
        None
    }
}

pub fn extract_all_cutscenes(data: &[u8]) -> Vec<CutsceneSequenceJson> {
    let mut cutscenes = Vec::new();
    let cs_marker = b"\x53\x06\x46\x00"; // 0x00460653 (Cutscene Container)
    let mut pos = 0;

    while let Some(rel) = data[pos..].windows(4).position(|w| w == cs_marker) {
        let abs_start = pos + rel;
        let end_pos = (abs_start + 64_000).min(data.len());
        let cs_data = &data[abs_start..end_pos];

        let mut seq_id = String::new();

        for i in 0..cs_data.len().saturating_sub(10) {
            if let Some(s) = read_length_prefixed_string(&cs_data[i..])
                && (s.ends_with("_CS") || s.starts_with("CS_") || s.contains("_PREVIEW"))
            {
                seq_id = s;
                break;
            }
        }

        if seq_id.is_empty() {
            seq_id = format!("Cutscene_{:08X}", abs_start);
        }

        let ev_marker = b"\x54\x06\x46\x00";
        let mut events = Vec::new();
        let mut ev_pos = 0;

        while let Some(ev_rel) = cs_data[ev_pos..].windows(4).position(|w| w == ev_marker) {
            let ev_abs = ev_pos + ev_rel;
            let ev_end = (ev_abs + 8000).min(cs_data.len());
            let ev_chunk = &cs_data[ev_abs..ev_end];

            if let Some(ev) = parse_cutscene_event(ev_chunk) {
                events.push(ev);
            }
            ev_pos = ev_abs + 4;
        }

        cutscenes.push(CutsceneSequenceJson { id: seq_id, events });
        pos = abs_start + 4;
    }

    cutscenes
}

fn parse_cutscene_event(data: &[u8]) -> Option<CutsceneEventJson> {
    let mut name = String::new();
    let description = None;
    let mut tracks = Vec::new();

    for i in 0..data.len().saturating_sub(10) {
        if let Some(s) = read_length_prefixed_string(&data[i..])
            && (s.starts_with("CS_")
                || s.starts_with("Event_")
                || s.contains("WIZARD")
                || s.contains("Gnarl")
                || s.len() < 35)
            && !s.contains("Animation")
            && !s.contains("Script")
            && !s.contains("Camera")
        {
            name = s;
            break;
        }
    }

    let mut tr_pos = 4;
    while tr_pos < data.len().saturating_sub(4) {
        let b = &data[tr_pos..tr_pos + 4];
        if b[1] == 0x06 && b[2] == 0x46 && b[3] == 0x00 && (0x50..=0x75).contains(&b[0]) {
            let tr_end = (tr_pos + 1500).min(data.len());
            let tr_chunk = &data[tr_pos..tr_end];
            if let Some(track) = parse_cutscene_track(tr_chunk) {
                tracks.push(track);
            }
        }
        tr_pos += 1;
    }

    if name.is_empty() && tracks.is_empty() {
        None
    } else {
        if name.is_empty() {
            name = String::from("CutsceneEvent");
        }
        Some(CutsceneEventJson {
            name,
            description,
            tracks,
        })
    }
}

fn parse_cutscene_track(data: &[u8]) -> Option<CutsceneTrackJson> {
    let type_id = u32::from_le_bytes([data[0], data[1], data[2], data[3]]);
    let mut label = String::new();
    let mut script_code = None;
    let mut target = None;
    let mut animation = None;

    let track_type = match type_id {
        0x00460660 => "CameraPosition",
        0x00460661 => "LuaScript",
        0x00460663 => "DialogueLine",
        0x0046065C => "ActorAnimation",
        0x0046065D => "FaceExpression",
        0x0046065E => "CameraShake",
        0x0046065F => "FadeIn",
        0x00460668 => "FadeOut",
        0x0046066A => "EndPoint",
        0x0046066E => "SpawnCharacter",
        0x00460664 => "SoundEffect",
        _ => "TrackAction",
    }
    .to_string();

    let mut i = 4;
    while i < data.len().saturating_sub(4) {
        if let Some(s) = read_length_prefixed_string(&data[i..]) {
            if label.is_empty() && !s.contains("Animation") && !s.contains("Script") {
                label = s;
            } else if target.is_none() {
                target = Some(s);
            } else if animation.is_none() && (s.contains('\\') || s.contains('_')) {
                animation = Some(s);
            }
        }
        i += 1;
    }

    if (track_type == "LuaScript"
        || type_id == 0x00460661
        || data
            .windows(6)
            .any(|w| w == b"SetState" || w == b"PlaySo" || w == b"MoveCh"))
        && let Some(src) = extract_lua_source(data)
    {
        script_code = Some(src);
    }

    Some(CutsceneTrackJson {
        track_type,
        label,
        script_code,
        target,
        animation,
    })
}
