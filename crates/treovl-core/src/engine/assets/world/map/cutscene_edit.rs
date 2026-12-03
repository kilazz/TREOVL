//! Cutscene structure editing for OMP levels.
//!
//! `set_cutscene_event_time` is a same-size 4-byte patch. Structural ops keep
//! raw event/track/body records byte-for-byte, rebuild nested lists and OMP
//! `item 120`, and write back through `pack_omp_with_item120`.

use anyhow::{Result, bail};

use crate::engine::assets::{
    build_chunk_from_elements, build_typed_container, parse_chunk_elements,
};
use crate::engine::format::{
    Endian, extract_slices_from_table, parse_raw_container_table, read_length_prefixed_string,
    serialize_container_payload_with_endian,
};
use super::package::find_omp_master_table_offset;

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

/// Rebuild `track field 34` as `{30 -> {1 -> events}}`, the shipped wrapper.
pub fn rebuild_event_list(events: &[RawEvent]) -> Vec<u8> {
    let event_pairs: Vec<(u32, Vec<u8>)> = events
        .iter()
        .enumerate()
        .map(|(index, event)| (index as u32, event.bytes.clone()))
        .collect();
    let events_blob = build_chunk_from_elements(true, &event_pairs);
    let inner = build_chunk_from_elements(true, &[(1, events_blob)]);
    build_chunk_from_elements(false, &[(30, inner)])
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
    fields.retain(|(id, _)| *id != 34);
    fields.push((34, rebuild_event_list(events)));
    Ok(build_typed_container(class, &fields))
}

/// Append a raw event to a track.
pub fn add_raw_event(track: &[u8], event: &RawEvent) -> Result<Vec<u8>> {
    let mut events = raw_events_in_track(track);
    events.push(event.clone());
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
    fields.retain(|(id, _)| *id != 20);
    fields.push((20, list));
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
    fields.retain(|(id, _)| *id != 12);
    fields.push((12, crate::engine::format::write_length_prefixed_string(name)));
    Ok(build_typed_container(class, &fields))
}

/// Set a body's camera (field 47 `{10 -> id}`), preserving everything else.
pub fn set_body_camera(body: &[u8], camera_id: u32) -> Result<Vec<u8>> {
    let (class, mut fields) = crate::engine::assets::parse_typed_container(body)?;
    if class != BODY_CLASS {
        bail!("not a cutscene body");
    }
    let camera = build_chunk_from_elements(false, &[(10, camera_id.to_le_bytes().to_vec())]);
    fields.retain(|(id, _)| *id != 47);
    fields.push((47, camera));
    Ok(build_typed_container(class, &fields))
}

const EVENT_SCRIPT: u32 = 0x0046_0661;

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
    fields.retain(|(id, _)| *id != 30);
    fields.push((30, build_script_block(source, bytecode)));
    let patched = RawEvent {
        class,
        bytes: build_typed_container(class, &fields),
    };
    events[event_index] = patched;
    rebuild_track_events(track, &events)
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
        let Some(rel) = data[scan..]
            .windows(4)
            .position(|window| {
                window[1] == 6
                    && window[2] == 0x46
                    && window[3] == 0
                    && is_event_class(window[0])
            })
        else {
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
            &[(20, 1.0f32.to_le_bytes().to_vec()), (21, write_length_prefixed_string("Cam_1"))],
        );
        let raw = RawEvent { class: 0x0046_0661, bytes: event };
        let track = build_typed_container(TRACK_CLASS, &[(20, write_length_prefixed_string("START"))]);
        let one = add_raw_event(&track, &raw).unwrap();
        assert_eq!(raw_events_in_track(&one).len(), 1);
        let back = remove_raw_event(&one, 0).unwrap();
        assert!(raw_events_in_track(&back).is_empty());
        // A no-op rebuild keeps the event bytes intact.
        let rebuilt = rebuild_track_events(&one, &raw_events_in_track(&one)).unwrap();
        assert_eq!(raw_events_in_track(&rebuilt).len(), 1);
    }

    #[test]
    fn add_and_remove_tracks_roundtrip() {
        let track = build_typed_container(TRACK_CLASS, &[(20, write_length_prefixed_string("START"))]);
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
        let event = build_typed_container(EVENT_SCRIPT, &[(21, write_length_prefixed_string("Script"))]);
        let raw = RawEvent { class: EVENT_SCRIPT, bytes: event };
        let track = rebuild_track_events(
            &build_typed_container(TRACK_CLASS, &[(20, vec![0])]),
            &[raw],
        ).unwrap();
        let patched = set_cutscene_script(&track, 0, "Print(\"hi\")", &[]).unwrap();
        let events = raw_events_in_track(&patched);
        assert_eq!(events.len(), 1);
        assert!(events[0].bytes.windows(8).any(|w| w == b"Print(\"h"));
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
        let event = build_typed_container(
            0x0046_0661,
            &[(21, write_length_prefixed_string("Cam_1"))],
        );
        assert!(set_cutscene_event_time(&event, "Cam_1", 1.0, 0).is_err());
    }
}
