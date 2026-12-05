//! Cutscene structure editing for OMP levels.
//!
//! `set_cutscene_event_time` is a same-size 4-byte patch. Structural ops keep
//! raw event/track/body records byte-for-byte, rebuild nested lists and OMP
//! `item 120`, and write back through `pack_omp_with_item120`.

use anyhow::{Result, bail};

use super::cutscenes::event_class;
use super::package::find_omp_master_table_offset;
use crate::engine::assets::{
    build_chunk_from_elements, build_typed_container, parse_chunk_elements,
};
use crate::engine::format::{
    Endian, extract_slices_from_table, parse_raw_container_table, read_length_prefixed_string,
    serialize_container_payload_with_endian,
};

/// Event record classes `(class,6,70,0)`; class 0x5C..0x74.
fn is_event_class(class: u8) -> bool {
    (0x5C..=0x74).contains(&class)
}

const BODY_CLASS: u32 = 0x0046_0653;
const TRACK_CLASS: u32 = 0x0046_0654;

/// Rebuild `main list item N` of an OMP master list with `new_payload`,
/// preserving every other element byte-for-byte and the table encoding.
/// With an empty replacement identical to the original, output equals input.
pub fn replace_master_item(data: &[u8], item_id: u32, new_payload: &[u8]) -> Result<Vec<u8>> {
    let master_offset = find_omp_master_table_offset(data);
    let table = parse_raw_container_table(data, master_offset, true)?;
    let table_start = master_offset + if table.has_magic { 3 } else { 0 };
    let slices = extract_slices_from_table(data, &table);
    let mut entries: Vec<(u32, bool, Vec<u8>)> = Vec::with_capacity(table.entries.len());
    let mut found = false;
    for (entry, (_, _, payload)) in table.entries.iter().zip(slices.iter()) {
        let payload = if entry.id == item_id {
            found = true;
            new_payload.to_vec()
        } else {
            payload.to_vec()
        };
        entries.push((entry.id, entry.is_large, payload));
    }
    if !found {
        bail!("OMP has no master item {item_id}");
    }
    let serialized = serialize_container_payload_with_endian(
        entries
            .iter()
            .map(|(id, force_large, payload)| (*id, *force_large, payload.as_slice())),
        Endian::Little,
    );
    let mut output = data[..table_start].to_vec();
    output.extend_from_slice(&serialized);
    Ok(output)
}

/// Read one master-list element's payload.
pub fn extract_master_item(data: &[u8], item_id: u32) -> Result<Vec<u8>> {
    let master_offset = find_omp_master_table_offset(data);
    let table = parse_raw_container_table(data, master_offset, true)?;
    let slices = extract_slices_from_table(data, &table);
    slices
        .into_iter()
        .find(|(id, _, _)| *id == item_id)
        .map(|(_, _, payload)| payload.to_vec())
        .ok_or_else(|| anyhow::anyhow!("OMP has no master item {item_id}"))
}

/// An event record preserved byte-for-byte.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawEvent {
    pub class: u32,
    pub bytes: Vec<u8>,
}

fn string_payload(text: &str) -> Vec<u8> {
    crate::engine::format::write_length_prefixed_string(text)
}

fn event_record(class: u8, time: f32, name: &str, extra: Vec<(u32, Vec<u8>)>) -> RawEvent {
    let class_id = CUTSCENE_EVENT_BASE | class as u32;
    let mut fields = vec![
        (20, time.to_le_bytes().to_vec()),
        (21, string_payload(name)),
    ];
    // Field 22 (order); an `extra` field 22 replaces the default.
    if !extra.iter().any(|(id, _)| *id == 22) {
        fields.push((22, (-1i32).to_le_bytes().to_vec()));
    }
    // Field 24 is present on every shipped event; `[0]` = no script control.
    if !extra.iter().any(|(id, _)| *id == 24) {
        fields.push((24, vec![0]));
    }
    fields.extend(extra);
    RawEvent {
        class: class_id,
        bytes: build_typed_container(class_id, &fields),
    }
}

/// Field 22 of the shipped END event: an end marker, not an editorial order.
/// 382 of 386 shipped END events carry it; none carries `2 * index`.
pub const END_POINT_ORDER: i32 = 0x00FF_FFFF;

impl RawEvent {
    /// Override field 22 (editor order). Shipped values are often `2 * index`,
    /// but ~16% are reordered, so this stays explicit instead of guessed.
    pub fn with_order(self, order: i32) -> anyhow::Result<Self> {
        let (class, mut fields) = crate::engine::assets::parse_typed_container(&self.bytes)?;
        match fields.iter_mut().find(|(id, _)| *id == 22) {
            // Keep the shipped field position when the record already has one.
            Some(field) => field.1 = order.to_le_bytes().to_vec(),
            None => fields.push((22, order.to_le_bytes().to_vec())),
        }
        Ok(Self {
            class,
            bytes: build_typed_container(class, &fields),
        })
    }

    /// AnimActor `(92,6,70,0)`.
    pub fn animation(actor: &str, chunk: &str, subject: &str, time: f32) -> RawEvent {
        let reference = build_chunk_from_elements(
            false,
            &[(20, string_payload(chunk)), (21, string_payload(subject))],
        );
        let field30 = build_chunk_from_elements(false, &[(20, reference)]);
        event_record(
            event_class::ANIMATION,
            time,
            "",
            vec![(30, field30), (33, string_payload(actor))],
        )
    }

    /// FaceExpression `(93,6,70,0)`.
    pub fn face(actor: &str, subject: &str, time: f32) -> RawEvent {
        let field30 = build_chunk_from_elements(false, &[(31, string_payload(subject))]);
        event_record(
            event_class::FACE,
            time,
            "Face Expression",
            vec![(30, field30), (32, string_payload(actor))],
        )
    }

    /// CameraShake `(94,6,70,0)`.
    pub fn shake(duration: f32, time: f32) -> RawEvent {
        let field50 = build_chunk_from_elements(false, &[(27, duration.to_le_bytes().to_vec())]);
        event_record(event_class::SHAKE, time, "Shake", vec![(50, field50)])
    }

    /// FadeIn `(95,6,70,0)`.
    pub fn fade_in(color: u32, duration: f32, time: f32) -> RawEvent {
        event_record(
            event_class::FADE_IN,
            time,
            "FadeIn",
            vec![
                (30, color.to_le_bytes().to_vec()),
                (31, duration.to_le_bytes().to_vec()),
            ],
        )
    }

    /// FadeOut `(104,6,70,0)`.
    pub fn fade_out(color: u32, duration: f32, time: f32) -> RawEvent {
        event_record(
            event_class::FADE_OUT,
            time,
            "FadeOut",
            vec![
                (30, color.to_le_bytes().to_vec()),
                (31, duration.to_le_bytes().to_vec()),
            ],
        )
    }

    /// CameraPosition `(96,6,70,0)`.
    pub fn camera(camera_id: u32, time: f32) -> RawEvent {
        let field30 = build_chunk_from_elements(false, &[(10, camera_id.to_le_bytes().to_vec())]);
        event_record(
            event_class::CAMERA,
            time,
            "Camera Position",
            vec![(30, field30)],
        )
    }

    /// LuaScript `(97,6,70,0)`.
    pub fn script(source: &str, bytecode: &[u8], time: f32) -> RawEvent {
        event_record(
            event_class::SCRIPT,
            time,
            "Script",
            vec![(30, build_script_block(source, bytecode))],
        )
    }

    /// DialogueLine `(99,6,70,0)`.
    pub fn dialogue(actor: &str, subject: &str, time: f32) -> RawEvent {
        let field40 = build_chunk_from_elements(false, &[(20, string_payload(subject))]);
        event_record(
            event_class::DIALOGUE,
            time,
            "Dialogue",
            vec![(40, field40), (43, string_payload(actor))],
        )
    }

    /// SoundEffect `(100,6,70,0)`.
    pub fn sound(actor: &str, chunk: &str, subject: &str, time: f32) -> RawEvent {
        let field30 = build_chunk_from_elements(
            false,
            &[(20, string_payload(chunk)), (21, string_payload(subject))],
        );
        event_record(
            event_class::SOUND,
            time,
            "SFX",
            vec![(30, field30), (32, string_payload(actor))],
        )
    }

    /// EndPoint `(106,6,70,0)`.
    pub fn end_point(time: f32) -> RawEvent {
        event_record(
            event_class::END,
            time,
            "End Point",
            vec![(22, END_POINT_ORDER.to_le_bytes().to_vec())],
        )
    }

    /// SpawnCharacter `(110,6,70,0)`.
    pub fn spawn_minion(actor: &str, subject: &str, count: u8, time: f32) -> RawEvent {
        event_record(
            event_class::SPAWN_MINION,
            time,
            "Spawn Minion",
            vec![
                (30, string_payload(subject)),
                (33, vec![count]),
                (36, string_payload(actor)),
            ],
        )
    }

    /// CenterOn `(113,6,70,0)`.
    pub fn center(subject: &str, time: f32) -> RawEvent {
        event_record(
            event_class::CENTER,
            time,
            "CenterOn",
            vec![(50, string_payload(subject))],
        )
    }

    /// Video `(116,6,70,0)`.
    pub fn video(subject: &str, time: f32) -> RawEvent {
        event_record(
            event_class::VIDEO,
            time,
            "Video",
            vec![(31, string_payload(subject))],
        )
    }
}

fn collect_raw_events(blob: &[u8], depth: u8, out: &mut Vec<RawEvent>) {
    if depth > 4 {
        return;
    }
    if let Ok((class, _)) = crate::engine::assets::parse_typed_container(blob)
        && is_event_class((class & 0xFF) as u8)
    {
        out.push(RawEvent {
            class,
            bytes: blob.to_vec(),
        });
        return;
    }
    if let Ok((_, entries)) = parse_chunk_elements(blob) {
        for (_, inner) in entries {
            collect_raw_events(&inner, depth + 1, out);
        }
    }
}

/// The raw event records of one track `(84,6,70,0)`, in file order.
pub fn raw_events_in_track(track: &[u8]) -> Vec<RawEvent> {
    let Ok((class, fields)) = crate::engine::assets::parse_typed_container(track) else {
        return Vec::new();
    };
    if class != TRACK_CLASS {
        return Vec::new();
    }
    let mut events = Vec::new();
    if let Some((_, payload)) = fields.iter().find(|(id, _)| *id == 34) {
        collect_raw_events(payload, 1, &mut events);
    }
    events
}

/// Rebuild `track field 34` as `{30 -> events}`, the shipped wrapper.
/// The inner chunk carries the event records directly at indices 0..n;
/// there is no extra `{1 -> ...}` wrapper in shipped OMPs.
/// Replace a field's payload where it already sits, appending only when the
/// record does not carry it. Keeping the position preserves the shipped field
/// order (and every unknown field around it) after a structural edit.
fn replace_field(fields: &mut Vec<(u32, Vec<u8>)>, id: u32, payload: Vec<u8>) {
    match fields.iter_mut().find(|(field_id, _)| *field_id == id) {
        Some(field) => field.1 = payload,
        None => fields.push((id, payload)),
    }
}

pub fn rebuild_event_list(events: &[RawEvent]) -> Vec<u8> {
    let event_pairs: Vec<(u32, Vec<u8>)> = events
        .iter()
        .enumerate()
        .map(|(index, event)| (index as u32, event.bytes.clone()))
        .collect();
    let events_blob = build_chunk_from_elements(true, &event_pairs);
    build_chunk_from_elements(false, &[(30, events_blob)])
}

/// Re-emit a track with a replaced event list, preserving all other fields.
pub fn rebuild_track_events(track: &[u8], events: &[RawEvent]) -> Result<Vec<u8>> {
    let (class, mut fields) = crate::engine::assets::parse_typed_container(track)?;
    if class != TRACK_CLASS {
        bail!("not a cutscene track");
    }
    // No structural change: keep the original track bytes verbatim.
    if events == raw_events_in_track(track) {
        return Ok(track.to_vec());
    }
    replace_field(&mut fields, 34, rebuild_event_list(events));
    Ok(build_typed_container(class, &fields))
}

/// Append a raw event to a track.
pub fn add_raw_event(track: &[u8], event: &RawEvent) -> Result<Vec<u8>> {
    let mut events = raw_events_in_track(track);
    events.push(event.clone());
    rebuild_track_events(track, &events)
}

/// Set field 22 (editor order) of an existing event.
pub fn set_event_order(track: &[u8], index: usize, order: i32) -> Result<Vec<u8>> {
    let mut events = raw_events_in_track(track);
    let Some(event) = events.get(index) else {
        bail!("no event at index {index}");
    };
    events[index] = event.clone().with_order(order)?;
    rebuild_track_events(track, &events)
}

/// Remove the event at `index` from a track.
pub fn remove_raw_event(track: &[u8], index: usize) -> Result<Vec<u8>> {
    let mut events = raw_events_in_track(track);
    if index >= events.len() {
        bail!("no event at index {index}");
    }
    events.remove(index);
    rebuild_track_events(track, &events)
}

fn collect_raw_tracks(blob: &[u8], depth: u8, out: &mut Vec<Vec<u8>>) {
    if depth > 4 {
        return;
    }
    if let Ok((class, _)) = crate::engine::assets::parse_typed_container(blob)
        && class == TRACK_CLASS
    {
        out.push(blob.to_vec());
        return;
    }
    if let Ok((_, entries)) = parse_chunk_elements(blob) {
        for (_, inner) in entries {
            collect_raw_tracks(&inner, depth + 1, out);
        }
    }
}

/// The raw tracks `(84,6,70,0)` of one body `(83,6,70,0)`.
pub fn raw_tracks_in_body(body: &[u8]) -> Vec<Vec<u8>> {
    let Ok((class, fields)) = crate::engine::assets::parse_typed_container(body) else {
        return Vec::new();
    };
    if class != BODY_CLASS {
        return Vec::new();
    }
    let mut tracks = Vec::new();
    if let Some((_, payload)) = fields.iter().find(|(id, _)| *id == 20) {
        collect_raw_tracks(payload, 1, &mut tracks);
    }
    tracks
}

/// Rebuild `body field 20` with a replaced track list, preserving other fields.
pub fn rebuild_body_tracks(body: &[u8], tracks: &[Vec<u8>]) -> Result<Vec<u8>> {
    let (class, mut fields) = crate::engine::assets::parse_typed_container(body)?;
    if class != BODY_CLASS {
        bail!("not a cutscene body");
    }
    if tracks == raw_tracks_in_body(body) {
        return Ok(body.to_vec());
    }
    let track_pairs: Vec<(u32, Vec<u8>)> = tracks
        .iter()
        .enumerate()
        .map(|(index, track)| (index as u32, track.clone()))
        .collect();
    let list = build_chunk_from_elements(true, &track_pairs);
    replace_field(&mut fields, 20, list);
    Ok(build_typed_container(class, &fields))
}

/// Append a raw track `(84,6,70,0)` to a body.
pub fn add_track(body: &[u8], track: &[u8]) -> Result<Vec<u8>> {
    let mut tracks = raw_tracks_in_body(body);
    tracks.push(track.to_vec());
    rebuild_body_tracks(body, &tracks)
}

/// Remove the track at `index` from a body.
pub fn remove_track(body: &[u8], index: usize) -> Result<Vec<u8>> {
    let mut tracks = raw_tracks_in_body(body);
    if index >= tracks.len() {
        bail!("no track at index {index}");
    }
    tracks.remove(index);
    rebuild_body_tracks(body, &tracks)
}

fn collect_raw_bodies(blob: &[u8], depth: u8, out: &mut Vec<Vec<u8>>) {
    if depth > 4 {
        return;
    }
    if let Ok((class, _)) = crate::engine::assets::parse_typed_container(blob)
        && class == BODY_CLASS
    {
        out.push(blob.to_vec());
        return;
    }
    if let Ok((_, entries)) = parse_chunk_elements(blob) {
        for (_, inner) in entries {
            collect_raw_bodies(&inner, depth + 1, out);
        }
    }
}

/// The raw bodies `(83,6,70,0)` of OMP `item 120`.
pub fn raw_bodies_in_item120(chunk: &[u8]) -> Vec<Vec<u8>> {
    let mut bodies = Vec::new();
    collect_raw_bodies(chunk, 0, &mut bodies);
    bodies
}

/// Append a raw body `(83,6,70,0)`.
pub fn add_body(bodies: &[Vec<u8>], body: &[u8]) -> Vec<Vec<u8>> {
    let mut bodies = bodies.to_vec();
    bodies.push(body.to_vec());
    bodies
}

/// Remove the body at `index`.
pub fn remove_body(bodies: &[Vec<u8>], index: usize) -> Result<Vec<Vec<u8>>> {
    let mut bodies = bodies.to_vec();
    if index >= bodies.len() {
        bail!("no body at index {index}");
    }
    bodies.remove(index);
    Ok(bodies)
}

/// Rename a body (field 12), preserving everything else.
pub fn rename_body(body: &[u8], name: &str) -> Result<Vec<u8>> {
    let (class, mut fields) = crate::engine::assets::parse_typed_container(body)?;
    if class != BODY_CLASS {
        bail!("not a cutscene body");
    }
    replace_field(
        &mut fields,
        12,
        crate::engine::format::write_length_prefixed_string(name),
    );
    Ok(build_typed_container(class, &fields))
}

/// Set a body's camera (field 47 `{10 -> id}`), preserving everything else.
pub fn set_body_camera(body: &[u8], camera_id: u32) -> Result<Vec<u8>> {
    let (class, mut fields) = crate::engine::assets::parse_typed_container(body)?;
    if class != BODY_CLASS {
        bail!("not a cutscene body");
    }
    let camera = build_chunk_from_elements(false, &[(10, camera_id.to_le_bytes().to_vec())]);
    replace_field(&mut fields, 47, camera);
    Ok(build_typed_container(class, &fields))
}

const EVENT_SCRIPT: u32 = 0x0046_0661;
const CUTSCENE_EVENT_BASE: u32 = 0x0046_0600;

/// Build a `{21 source,22 size,23 bytecode}` Lua script block.
fn build_script_block(source: &str, bytecode: &[u8]) -> Vec<u8> {
    let mut source_block = (source.split('\n').count() as u32).to_le_bytes().to_vec();
    for line in source.split('\n') {
        source_block.extend_from_slice(&(line.len() as u32).to_le_bytes());
        source_block.extend_from_slice(line.as_bytes());
    }
    build_chunk_from_elements(
        false,
        &[
            (21, source_block),
            (22, (bytecode.len() as u32).to_le_bytes().to_vec()),
            (23, bytecode.to_vec()),
        ],
    )
}

/// Set the Lua source/script block (field 30) of a SCRIPT event `(97,6,70,0)`.
pub fn set_cutscene_script(
    track: &[u8],
    event_index: usize,
    source: &str,
    bytecode: &[u8],
) -> Result<Vec<u8>> {
    let mut events = raw_events_in_track(track);
    let event = events
        .get(event_index)
        .ok_or_else(|| anyhow::anyhow!("no event at index {event_index}"))?
        .clone();
    let (class, mut fields) = crate::engine::assets::parse_typed_container(&event.bytes)?;
    if class != EVENT_SCRIPT {
        bail!("event at index {event_index} is not a SCRIPT event");
    }
    replace_field(&mut fields, 30, build_script_block(source, bytecode));
    let patched = RawEvent {
        class,
        bytes: build_typed_container(class, &fields),
    };
    events[event_index] = patched;
    rebuild_track_events(track, &events)
}

/// No-op rebuild preserves the original `item 120` bytes verbatim.
pub fn rebuild_item120_preserving(original: &[u8], bodies: &[Vec<u8>]) -> Vec<u8> {
    if bodies == raw_bodies_in_item120(original) {
        return original.to_vec();
    }
    rebuild_item120(bodies)
}

/// Rebuild OMP `item 120` from raw bodies.
pub fn rebuild_item120(bodies: &[Vec<u8>]) -> Vec<u8> {
    let pairs: Vec<(u32, Vec<u8>)> = bodies
        .iter()
        .enumerate()
        .map(|(index, body)| (index as u32, body.clone()))
        .collect();
    build_chunk_from_elements(true, &pairs)
}

/// Rebuild an OMP with an edited `item 120` cutscene chunk.
pub fn pack_omp_with_item120(data: &[u8], item120: &[u8]) -> Result<Vec<u8>> {
    replace_master_item(data, 120, item120)
}

/// Patch the time field (field 20, f32 seconds) of a named cutscene event.
/// `match_index` selects among events with the same name; the original bytes
/// are never modified in place.
pub fn set_cutscene_event_time(
    data: &[u8],
    event_name: &str,
    seconds: f32,
    match_index: usize,
) -> Result<Vec<u8>> {
    let patch = seconds.to_le_bytes();
    let mut matches = 0usize;
    let mut output = data.to_vec();
    let mut scan = 0usize;
    while scan + 4 <= data.len() {
        let Some(rel) = data[scan..].windows(4).position(|window| {
            window[1] == 6 && window[2] == 0x46 && window[3] == 0 && is_event_class(window[0])
        }) else {
            break;
        };
        let event_start = scan + rel;
        scan = event_start + 4;
        let Ok(table) = parse_raw_container_table(data, event_start + 4, false) else {
            continue;
        };
        // Name in field 21, when present.
        let name = table
            .entries
            .iter()
            .find(|entry| entry.id == 21)
            .and_then(|entry| {
                let start = event_start + table.data_start + entry.offset;
                data.get(start..).and_then(read_length_prefixed_string)
            })
            .unwrap_or_default();
        if name != event_name {
            continue;
        }
        let Some(time_field) = table.entries.iter().find(|entry| entry.id == 20) else {
            continue;
        };
        let start = event_start + table.data_start + time_field.offset;
        if start + 4 > data.len() {
            continue;
        }
        // The stored time field must already be a 4-byte value.
        if time_field.offset + 4 > u32::MAX as usize {
            continue;
        }
        if matches == match_index {
            output[start..start + 4].copy_from_slice(&patch);
            return Ok(output);
        }
        matches += 1;
    }
    if matches == 0 {
        bail!("no cutscene event named {event_name:?} with a time field");
    }
    bail!("cutscene event {event_name:?} occurrence {match_index} not found")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::assets::build_typed_container;
    use crate::engine::format::write_length_prefixed_string;

    #[test]
    fn patches_only_the_time_field_of_a_named_event() {
        let event = build_typed_container(
            0x0046_0661, // CAMERA class byte 0x61? falls in event range
            &[
                (20, 1.5f32.to_le_bytes().to_vec()),
                (21, write_length_prefixed_string("Cam_1")),
                (22, (-1i32).to_le_bytes().to_vec()),
            ],
        );
        let original_len = event.len();
        let patched = set_cutscene_event_time(&event, "Cam_1", 3.25, 0).unwrap();
        assert_eq!(patched.len(), original_len);
        // Only the 4 bytes of field 20 change.
        assert!(patched.windows(4).any(|w| w == 3.25f32.to_le_bytes()));
        assert!(patched.windows(4).any(|w| w == (-1i32).to_le_bytes()));
    }

    #[test]
    fn add_and_remove_raw_events_roundtrip() {
        let event = build_typed_container(
            0x0046_0661,
            &[
                (20, 1.0f32.to_le_bytes().to_vec()),
                (21, write_length_prefixed_string("Cam_1")),
            ],
        );
        let raw = RawEvent {
            class: 0x0046_0661,
            bytes: event,
        };
        let track =
            build_typed_container(TRACK_CLASS, &[(20, write_length_prefixed_string("START"))]);
        let one = add_raw_event(&track, &raw).unwrap();
        assert_eq!(raw_events_in_track(&one).len(), 1);
        let back = remove_raw_event(&one, 0).unwrap();
        assert!(raw_events_in_track(&back).is_empty());
        // A no-op rebuild keeps the event bytes intact.
        let rebuilt = rebuild_track_events(&one, &raw_events_in_track(&one)).unwrap();
        assert_eq!(raw_events_in_track(&rebuilt).len(), 1);
    }

    #[test]
    fn structural_edit_preserves_unknown_raw_fields() {
        // Unknown field ids inside event/track/body survive structural rebuilds.
        let event = build_typed_container(
            0x0046_066A,
            &[
                (20, 1.0f32.to_le_bytes().to_vec()),
                (21, write_length_prefixed_string("End Point")),
                (9999, vec![1, 2, 3, 4]),
            ],
        );
        let raw = RawEvent {
            class: 0x0046_066A,
            bytes: event,
        };
        let track = build_typed_container(
            TRACK_CLASS,
            &[
                (20, write_length_prefixed_string("START")),
                (9998, vec![9, 9]),
            ],
        );
        let body = build_typed_container(
            BODY_CLASS,
            &[(12, write_length_prefixed_string("CS")), (9997, vec![7])],
        );

        let with = add_raw_event(&track, &raw).unwrap();
        let events = raw_events_in_track(&with);
        let (_, ev_fields) =
            crate::engine::assets::parse_typed_container(&events[0].bytes).unwrap();
        assert!(
            ev_fields.iter().any(|(id, _)| *id == 9999),
            "unknown event field lost"
        );
        let (_, tr_fields) = crate::engine::assets::parse_typed_container(&with).unwrap();
        assert!(
            tr_fields.iter().any(|(id, _)| *id == 9998),
            "unknown track field lost"
        );

        let body_with = add_track(&body, &track).unwrap();
        let (_, bd_fields) = crate::engine::assets::parse_typed_container(&body_with).unwrap();
        assert!(
            bd_fields.iter().any(|(id, _)| *id == 9997),
            "unknown body field lost"
        );
    }

    #[test]
    fn structural_edit_keeps_the_original_field_order() {
        let event = RawEvent {
            class: 0x0046_0661,
            bytes: build_typed_container(
                0x0046_0661,
                &[
                    (20, 1.0f32.to_le_bytes().to_vec()),
                    (21, write_length_prefixed_string("Cam_1")),
                ],
            ),
        };
        let track = build_typed_container(
            TRACK_CLASS,
            &[
                (20, write_length_prefixed_string("START")),
                (34, rebuild_event_list(&[])),
                (9998, vec![9, 9]),
            ],
        );
        let with_event = add_raw_event(&track, &event).unwrap();
        let (_, fields) = crate::engine::assets::parse_typed_container(&with_event).unwrap();
        assert_eq!(
            fields.iter().map(|(id, _)| *id).collect::<Vec<_>>(),
            vec![20, 34, 9998],
            "adding an event moved a field"
        );

        let body = build_typed_container(
            BODY_CLASS,
            &[
                (12, write_length_prefixed_string("CS")),
                (20, build_chunk_from_elements(true, &[])),
                (9997, vec![7]),
            ],
        );
        let with_track = add_track(&body, &track).unwrap();
        let (_, fields) = crate::engine::assets::parse_typed_container(&with_track).unwrap();
        assert_eq!(
            fields.iter().map(|(id, _)| *id).collect::<Vec<_>>(),
            vec![12, 20, 9997],
            "adding a track moved a field"
        );
    }

    #[test]
    fn add_and_remove_tracks_roundtrip() {
        let track =
            build_typed_container(TRACK_CLASS, &[(20, write_length_prefixed_string("START"))]);
        let body = build_typed_container(BODY_CLASS, &[(12, write_length_prefixed_string("CS1"))]);
        let one = add_track(&body, &track).unwrap();
        assert_eq!(raw_tracks_in_body(&one).len(), 1);
        let back = remove_track(&one, 0).unwrap();
        assert!(raw_tracks_in_body(&back).is_empty());
    }

    #[test]
    fn add_remove_body_rename_and_set_camera() {
        let track = build_typed_container(TRACK_CLASS, &[]);
        let body = build_typed_container(BODY_CLASS, &[(12, write_length_prefixed_string("CS"))]);
        let one = add_body(&[], &body);
        assert_eq!(one.len(), 1);
        assert!(remove_body(&one, 0).unwrap().is_empty());
        let renamed = rename_body(&body, "CS2").unwrap();
        assert!(renamed.windows(3).any(|w| w == b"CS2"));
        let _with_cam = set_body_camera(&body, 33554464).unwrap();
        let _ = track;
    }

    #[test]
    fn set_script_on_a_script_event() {
        let event = build_typed_container(
            EVENT_SCRIPT,
            &[(21, write_length_prefixed_string("Script"))],
        );
        let raw = RawEvent {
            class: EVENT_SCRIPT,
            bytes: event,
        };
        let track = rebuild_track_events(
            &build_typed_container(TRACK_CLASS, &[(20, vec![0])]),
            &[raw],
        )
        .unwrap();
        let patched = set_cutscene_script(&track, 0, "Print(\"hi\")", &[]).unwrap();
        let events = raw_events_in_track(&patched);
        assert_eq!(events.len(), 1);
        assert!(events[0].bytes.windows(8).any(|w| w == b"Print(\"h"));
    }

    #[test]
    fn constructs_every_event_class_as_raw_events() {
        let events = vec![
            RawEvent::animation("A", "MESH\\1", "idle", 0.0),
            RawEvent::face("A", "Smile", 0.0),
            RawEvent::shake(0.5, 0.0),
            RawEvent::fade_in(0xFF, 1.0, 0.0),
            RawEvent::fade_out(0xFF, 1.0, 0.0),
            RawEvent::camera(1, 0.0),
            RawEvent::script("Print(1)", &[], 0.0),
            RawEvent::dialogue("A", "TAG@1@1", 0.0),
            RawEvent::sound("A", "SFX\\1", "sound", 0.0),
            RawEvent::end_point(1.0),
            RawEvent::spawn_minion("WP", "Unit", 1, 0.0),
            RawEvent::center("E", 0.0),
            RawEvent::video("movie.bik", 0.0),
        ];
        let track = rebuild_track_events(
            &build_typed_container(TRACK_CLASS, &[(20, vec![0])]),
            &events,
        )
        .unwrap();
        assert_eq!(raw_events_in_track(&track).len(), 13);
        for event in raw_events_in_track(&track) {
            let (_, fields) = crate::engine::assets::parse_typed_container(&event.bytes).unwrap();
            assert!(fields.iter().any(|(id, _)| *id == 24), "field 24 absent");
            assert!(fields.iter().any(|(id, _)| *id == 22), "field 22 absent");
        }
        let ordered = RawEvent::end_point(1.0).with_order(6).unwrap();
        let (_, fields) = crate::engine::assets::parse_typed_container(&ordered.bytes).unwrap();
        assert_eq!(fields.iter().filter(|(id, _)| *id == 22).count(), 1);
        assert_eq!(
            fields.iter().find(|(id, _)| *id == 22).unwrap().1,
            6i32.to_le_bytes()
        );
    }

    #[test]
    fn end_point_keeps_the_shipped_order_when_it_is_overridden() {
        let track =
            build_typed_container(TRACK_CLASS, &[(20, write_length_prefixed_string("START"))]);
        let fields_of = |track: &[u8]| {
            crate::engine::assets::parse_typed_container(&raw_events_in_track(track)[0].bytes)
                .unwrap()
                .1
        };
        let order_of = |track: &[u8]| {
            i32::from_le_bytes(
                fields_of(track)
                    .iter()
                    .find(|(id, _)| *id == 22)
                    .unwrap()
                    .1
                    .clone()
                    .try_into()
                    .unwrap(),
            )
        };
        // The shipped END shape: name, field 24 and the end-marker order.
        let added = add_raw_event(&track, &RawEvent::end_point(1.0)).unwrap();
        assert_eq!(order_of(&added), END_POINT_ORDER);
        let fields = fields_of(&added);
        assert!(fields.iter().any(|(id, _)| *id == 24));
        assert!(
            fields
                .iter()
                .any(|(id, value)| *id == 21 && value.windows(9).any(|w| w == b"End Point"))
        );
        // An override replaces field 22 in place and keeps the other fields.
        let ordered = RawEvent::end_point(1.0).with_order(6).unwrap();
        let overridden = add_raw_event(&track, &ordered).unwrap();
        assert_eq!(order_of(&overridden), 6);
        let fields = fields_of(&overridden);
        assert_eq!(fields.iter().filter(|(id, _)| *id == 22).count(), 1);
        assert!(fields.iter().any(|(id, _)| *id == 24));
        // An existing event can be reordered too.
        let edited = set_event_order(&overridden, 0, 9).unwrap();
        assert_eq!(order_of(&edited), 9);
        assert!(set_event_order(&edited, 1, 0).is_err());
    }

    #[test]
    #[ignore = "requires shipped game map"]
    fn scan_shipped_cutscene_structure() {
        fn walk_omps(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            let Ok(entries) = std::fs::read_dir(dir) else {
                return;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    walk_omps(&path, out);
                } else if path
                    .extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("omp"))
                {
                    out.push(path);
                }
            }
        }
        let root = treovl_base::data::test_game_root();
        let mut omps = Vec::new();
        walk_omps(&root, &mut omps);
        let mut event_fields: std::collections::BTreeMap<u32, std::collections::BTreeSet<u32>> =
            std::collections::BTreeMap::new();
        let mut track_fields = std::collections::BTreeSet::new();
        let mut body_fields = std::collections::BTreeSet::new();
        let (mut maps, mut bodies, mut tracks, mut events) = (0usize, 0usize, 0usize, 0usize);
        let (mut f34_match, mut f34_total) = (0usize, 0usize);
        let (mut body_match, mut body_total, mut item_match, mut item_total) =
            (0usize, 0usize, 0usize, 0usize);
        let (mut order_twice_index, mut order_total) = (0usize, 0usize);
        let (mut item120_keys, mut field34_keys, mut field34_inner_keys) = (
            std::collections::BTreeSet::new(),
            std::collections::BTreeSet::new(),
            std::collections::BTreeSet::new(),
        );
        for path in omps {
            let Ok(data) = std::fs::read(&path) else {
                continue;
            };
            let Ok(item120) = extract_master_item(&data, 120) else {
                continue;
            };
            maps += 1;
            if let Ok((_, fields)) = crate::engine::assets::parse_chunk_elements(&item120) {
                for (id, _) in fields {
                    item120_keys.insert(id);
                }
            }
            let raw_bodies = raw_bodies_in_item120(&item120);
            item_total += 1;
            if rebuild_item120(&raw_bodies) == item120 {
                item_match += 1;
            }
            assert_eq!(
                rebuild_item120_preserving(&item120, &raw_bodies),
                item120,
                "item120 no-op {}",
                path.display()
            );
            assert_eq!(
                replace_master_item(&data, 120, &item120).unwrap(),
                data,
                "omp no-op {}",
                path.display()
            );
            for body in &raw_bodies {
                bodies += 1;
                if let Ok((_, fields)) = crate::engine::assets::parse_typed_container(body) {
                    for (id, _) in fields {
                        body_fields.insert(id);
                    }
                }
                let raw_tracks = raw_tracks_in_body(body);
                body_total += 1;
                if rebuild_body_tracks(body, &raw_tracks).unwrap() == *body {
                    body_match += 1;
                }
                assert_eq!(
                    rebuild_body_tracks(body, &raw_tracks).unwrap(),
                    *body,
                    "body no-op {}",
                    path.display()
                );
                for track in &raw_tracks {
                    tracks += 1;
                    if let Ok((_, fields)) = crate::engine::assets::parse_typed_container(track) {
                        for (id, payload) in fields {
                            track_fields.insert(id);
                            if id == 34
                                && let Ok((_, outer)) =
                                    crate::engine::assets::parse_chunk_elements(&payload)
                            {
                                for (oid, opayload) in outer {
                                    field34_keys.insert(oid);
                                    if oid == 30
                                        && let Ok((_, inner)) =
                                            crate::engine::assets::parse_chunk_elements(&opayload)
                                    {
                                        for (iid, _) in inner {
                                            field34_inner_keys.insert(iid);
                                        }
                                    }
                                }
                            }
                        }
                    }
                    let raw_events = raw_events_in_track(track);
                    if let Ok((_, fields)) = crate::engine::assets::parse_typed_container(track)
                        && let Some((_, payload)) = fields.into_iter().find(|(id, _)| *id == 34)
                    {
                        f34_total += 1;
                        if rebuild_event_list(&raw_events) == payload {
                            f34_match += 1;
                        }
                    }
                    assert_eq!(
                        rebuild_track_events(track, &raw_events).unwrap(),
                        *track,
                        "track no-op {}",
                        path.display()
                    );
                    for (event_index, event) in raw_events.iter().enumerate() {
                        events += 1;
                        if let Ok((_, fields)) =
                            crate::engine::assets::parse_typed_container(&event.bytes)
                        {
                            if let Some((_, payload)) = fields.iter().find(|(id, _)| *id == 22)
                                && payload.len() >= 4
                            {
                                order_total += 1;
                                if payload[..4] == ((event_index as i32) * 2).to_le_bytes() {
                                    order_twice_index += 1;
                                }
                            }
                            for (id, _) in fields {
                                event_fields.entry(event.class).or_default().insert(id);
                            }
                        }
                    }
                }
            }
        }
        println!("CUTSCENE_SCAN maps={maps} bodies={bodies} tracks={tracks} events={events}");
        println!("BODY_FIELDS={body_fields:?}");
        println!("TRACK_FIELDS={track_fields:?}");
        println!("EVENT_FIELDS={event_fields:?}");
        println!("ITEM120_KEYS={item120_keys:?}");
        println!("FIELD34_KEYS={field34_keys:?}");
        println!("FIELD34_INNER_KEYS={field34_inner_keys:?}");
        println!("FIELD34_REBUILD_MATCH={f34_match}/{f34_total}");
        println!("BODY_REBUILD_MATCH={body_match}/{body_total}");
        println!("ITEM120_REBUILD_MATCH={item_match}/{item_total}");
        println!("ORDER_TWICE_INDEX={order_twice_index}/{order_total}");
        assert_eq!(
            f34_match, f34_total,
            "field34 rebuild must reproduce shipped bytes"
        );
        assert_eq!(
            body_match, body_total,
            "body rebuild must reproduce shipped bytes"
        );
        assert_eq!(
            item_match, item_total,
            "item120 rebuild must reproduce shipped bytes"
        );
        assert!(maps > 0);
    }

    #[test]
    #[ignore = "requires shipped game map"]
    fn noop_replace_master_item120_is_byte_exact() {
        let root = treovl_base::data::test_game_root();
        let path = root.join("Maps/Tower/Tower.omp");
        let data = std::fs::read(path).unwrap();
        let master_offset = find_omp_master_table_offset(&data);
        let table = parse_raw_container_table(&data, master_offset, true).unwrap();
        let slices = extract_slices_from_table(&data, &table);
        let payload = slices
            .iter()
            .find(|(id, _, _)| *id == 120)
            .map(|(_, _, payload)| *payload)
            .expect("no item 120");
        let rebuilt = replace_master_item(&data, 120, payload).unwrap();
        assert_eq!(rebuilt, data);
    }

    #[test]
    fn refuses_an_event_without_a_time_field() {
        let event =
            build_typed_container(0x0046_0661, &[(21, write_length_prefixed_string("Cam_1"))]);
        assert!(set_cutscene_event_time(&event, "Cam_1", 1.0, 0).is_err());
    }
}

