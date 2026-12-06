//! Cutscene bodies authored in an OMP level package.
//!
//! A body is a record `(83,6,70,0)` of main list item 120, its tracks are
//! records `(84,6,70,0)` of the body's field 20, and the events of a track are
//! records of its field 34, classed by the first byte of the record flag.
//! Ported from TowerHeart's `parseCutsceneBodies` / `parseCutsceneEvent`
//! (`src/formats/map/src/map.cpp`, MIT).
//!
//! The game ships 248 bodies on 29 maps, 386 tracks and 5 919 events between
//! them.

use super::package::find_omp_master_table_offset;
use super::types::*;
use crate::engine::assets::{parse_chunk_elements, parse_typed_container};
use crate::engine::format::read_length_prefixed_string;
use crate::engine::math::Vector3;

/// Main list item holding the cutscene bodies of a map.
pub const MAP_ITEM_CUTSCENE_BODIES: u32 = 120;

/// Body record class, flag bytes `(83,6,70,0)`.
const BODY_CLASS: u32 = 0x0046_0653;
/// Track record class, flag bytes `(84,6,70,0)`.
const TRACK_CLASS: u32 = 0x0046_0654;

/// Record classes of the events on the timeline of a cutscene body. The class
/// is the first flag byte; the other three are always `6,70,0`.
pub mod event_class {
    /// An actor plays an animation record.
    pub const ANIMATION: u8 = 92;
    /// A face expression, a FaceFX clip named by a text key.
    pub const FACE: u8 = 93;
    /// Camera shake.
    pub const SHAKE: u8 = 94;
    /// Fade from a colour.
    pub const FADE_IN: u8 = 95;
    /// Cut or move to a camera of item 102.
    pub const CAMERA: u8 = 96;
    /// A Lua chunk of its own, source and byte code.
    pub const SCRIPT: u8 = 97;
    /// A spoken line, a key of the string tables.
    pub const DIALOGUE: u8 = 99;
    /// A sound record plays.
    pub const SOUND: u8 = 100;
    /// Fade to a colour.
    pub const FADE_OUT: u8 = 104;
    /// The end point: its time is the length of the scene.
    pub const END: u8 = 106;
    /// Minions spawn at a named entity.
    pub const SPAWN_MINION: u8 = 110;
    /// The scene centres on a named entity.
    pub const CENTER: u8 = 113;
    /// A video file plays.
    pub const VIDEO: u8 = 116;
}

/// The `{21 source, 22 size, 23 byte code}` block a script event and a script
/// record of item 25 both store.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CutsceneScript {
    /// Lua source lines joined with `\n`.
    pub source: String,
    /// Lua 5.0 byte code as stored, empty when the block carries none.
    pub bytecode: Vec<u8>,
}

impl CutsceneScript {
    pub fn is_empty(&self) -> bool {
        self.source.is_empty() && self.bytecode.is_empty()
    }
}

/// A Lua block embedded in an event, track or conditional field: the source
/// lines the editor kept, plus the exact bytes it was read from.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CutsceneLuaBlock {
    /// Field 21 of the block: line count and length-prefixed lines.
    pub source: String,
    /// The untouched payload.
    pub raw: Vec<u8>,
}

/// One field that TREOVL does not model semantically, typed by its wire shape.
/// `raw` always holds the exact payload, so an unknown field can be inspected
/// or rewritten without losing bytes.
#[derive(Debug, Clone, PartialEq)]
pub struct CutsceneField {
    /// Field id inside its record.
    pub id: u32,
    /// The interpreted payload.
    pub value: CutsceneValue,
    /// The exact payload as shipped.
    pub raw: Vec<u8>,
}

/// Wire type of an otherwise unknown cutscene field. The type comes from the
/// per-class table in `docs/rea/cutscene-rea-findings.md`; the meaning of the
/// id is still not asserted.
#[derive(Debug, Clone, PartialEq)]
pub enum CutsceneValue {
    /// One byte.
    U8(u8),
    /// Little-endian signed 32-bit integer.
    I32(i32),
    /// Little-endian unsigned 32-bit integer.
    U32(u32),
    /// Little-endian finite f32.
    F32(f32),
    /// Length-prefixed string.
    Text(String),
    /// Nested chunk table, parsed one level.
    Structure(Vec<CutsceneField>),
    /// Embedded Lua source block.
    Lua(CutsceneLuaBlock),
    /// Payload whose shape is not known; `raw` is authoritative.
    Bytes,
}

/// Camera shake parameters of a SHAKE event, field 50. The inner ids and
/// ranges follow the executable's shake table (`docs/towerheart/guide/system-pack.md`):
/// `{20 Iterations, 21 Min Frequency, 22 Max Frequency, 23 Min Amplitude,
/// 24 Max Amplitude, 25 Relaxation, 26 Direction x y z}`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CutsceneShake {
    /// Field 50/20: iterations, 1 to 5 on shipped data.
    pub iterations: u8,
    /// Field 50/21: minimum frequency.
    pub min_frequency: f32,
    /// Field 50/22: maximum frequency.
    pub max_frequency: f32,
    /// Field 50/23: minimum amplitude.
    pub min_amplitude: f32,
    /// Field 50/24: maximum amplitude.
    pub max_amplitude: f32,
    /// Field 50/25: relaxation.
    pub relaxation: f32,
    /// Field 50/26: direction, three f32.
    pub direction: [f32; 3],
}

/// One event on the timeline of a cutscene body. Every event carries the common
/// head; the rest is filled by the class and left empty by the others.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CutsceneEvent {
    /// First flag byte, one of [`event_class`].
    pub record_class: u8,
    /// Field 20 is present; the first event of a scene usually carries none.
    pub has_time: bool,
    /// Field 20: seconds from the start of the scene.
    pub time: f32,
    /// Field 21: the label the editor shows, `Cam_1`, `Script - Preview`.
    pub name: String,
    /// Field 22: twice the place of the event among its siblings in the order
    /// the editor listed them; `0xFFFFFF` on the end point. `-1` when absent.
    pub order: i32,
    /// Camera event: field 30 `{10 -> id}` of a camera of item 102.
    pub camera_id: u32,
    /// Who the event happens to, by the script name of an entity: the actor of
    /// an animation (field 33) or a face (32), the speaker of a line (43), the
    /// entity a sound plays at (32), the entity minions spawn at (36).
    pub actor: String,
    /// What the event plays or names: the animation record (30/20/21), the text
    /// key of a face clip (30/31) or a line (40/20), the sound record (30/21),
    /// the spawn point (30), the centre entity (50), the video file (31).
    pub subject: String,
    /// Chunk of the record `subject` names: an animation (30/20/20) or a sound
    /// (30/20). Empty for the other classes.
    pub chunk: String,
    /// Fades: field 31, seconds. Shakes: field 50/27, seconds.
    pub duration: f32,
    /// Fades: field 30, the colour faded from or to.
    pub color: u32,
    /// Spawn minion: field 33, one byte between 1 and 128 on 109 events of the
    /// game, read as how many minions appear - a guess off its range.
    pub count: u32,
    /// Field 24: present on every event. `[0]` on most; a few carry an embedded
    /// `TScriptControlCSTI` conditional-script block. This flag reports a
    /// non-trivial payload; the block itself stays raw-preserved, semantics
    /// not fully asserted.
    pub conditional_script: bool,
    /// Script event: the chunk of field 30.
    pub script: Option<CutsceneScript>,
    /// Shake event: the parameters of field 50.
    pub shake: Option<CutsceneShake>,
    /// Spawn minion: field 31, the player group the event belongs to
    /// (`PLAYER1`). Empty for the other classes.
    pub player: String,
    /// Animation: field 34, script name of a marker entity the animation
    /// targets (TowerHeart labels it `target`, hypothesis). Empty otherwise.
    pub target: String,
    /// Animation field 35 / spawn field 35: 0, 1 or 2 (TowerHeart: `mode`,
    /// hypothesis). Zero when absent.
    pub mode: u32,
    /// Face: field 33, blend-in time (TowerHeart: `blendIn`, hypothesis).
    pub blend_in: f32,
    /// Face: field 34, blend-out time (TowerHeart: `blendOut`, hypothesis).
    pub blend_out: f32,
    /// Camera: field 33, field of view in degrees (TowerHeart:
    /// `fieldOfView`, hypothesis). Zero when absent.
    pub field_of_view: f32,
    /// Camera: field 31, move parameter (TowerHeart: `camera31`, hypothesis).
    pub camera_31: f32,
    /// Camera: field 32, move parameter (TowerHeart: `camera32`, hypothesis).
    pub camera_32: f32,
    /// Spawn: field 34, the minion colour/type mask (TowerHeart:
    /// `minionTypes`, hypothesis). Empty when absent.
    pub minion_types: Vec<u8>,
    /// Fields not covered by the typed view above, with their wire types.
    pub unmodeled: Vec<CutsceneField>,
}

impl CutsceneEvent {
    fn new(record_class: u8) -> Self {
        Self {
            record_class,
            order: -1,
            ..Self::default()
        }
    }
}

/// A script hook `TScriptControlCSTI`: record `(156,0,0,4)` with hook id in
/// field 10, stored in a slot list. Attached on cutscene body field 40, track
/// field 31, and cutscene field 31.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ScriptHook {
    /// Slot id (key of the slot in the list).
    pub slot: u32,
    /// Field 10: hook id.
    pub hook_id: u32,
}

/// Record class `(156,0,0,4)` of a script-hook record.
pub const SCRIPT_HOOK_CLASS: u32 = 0x0400_009C;

/// OMP `item 103`: a cut list / camera rail.
pub const MAP_ITEM_CUTSCENES: u32 = 103;
/// Record class of a cut list (`cutscene`).
pub const CUTSCENE_SEQUENCE_CLASS: u32 = 49;
/// Record class of a camera rail.
pub const CUTSCENE_RAIL_CLASS: u32 = 59;

/// One cut list (class 49) or camera rail (class 59) of OMP `item 103`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CutsceneSequence {
    /// `true` for camera rail class 59, `false` for cut list class 49.
    pub rail: bool,
    /// Field 10: id.
    pub id: u32,
    /// Field 12: name.
    pub name: String,
    /// Field 50: duration (f32), rail only.
    pub duration: f32,
    /// Field 21: camera reference `{10 id}` on a few; 0 otherwise.
    pub camera_id: u32,
    /// Field 31: script hooks.
    pub hooks: Vec<ScriptHook>,
    /// Field 20: steps (`CutsceneShot`).
    pub shots: Vec<CutsceneShot>,
}

/// One step of a cut list / camera rail (record in field 20).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct CutsceneShot {
    /// Field 50: from-camera `{10 id}`.
    pub from_camera: u32,
    /// Field 51: to-camera `{10 id}`.
    pub to_camera: u32,
    /// Field 52: duration (f32 seconds).
    pub duration: f32,
}

/// One track of a cutscene body: a record `(84,6,70,0)` of the body's field 20
/// with its own events, ending on an end point.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CutsceneTrack {
    /// Fields 20 and 21: a title (`EVENT0`, `START`) and a sentence of
    /// description; most tracks carry neither.
    pub title: String,
    pub description: String,
    /// Field 31: script hooks `(156,0,0,4)`.
    pub hooks: Vec<ScriptHook>,
    /// Field 34, in file order, which is the order of the editor.
    pub events: Vec<CutsceneEvent>,
    /// Fields not covered by the typed view above, with their wire types.
    pub unmodeled: Vec<CutsceneField>,
}

/// A cutscene body of main list item 120: record `(83,6,70,0)` wrapping the
/// tracks of the scene.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CutsceneBody {
    /// Field 10, an id space of its own.
    pub id: u32,
    /// Field 12, `CS1_START`, `FATTY`.
    pub name: String,
    /// Field 47, a block `{10 -> id}` of a camera of item 102 on 47 bodies of
    /// the game; zero when the record carries a byte instead.
    pub camera_id: u32,
    /// Field 48: the script name of the entity the scene is centred on.
    pub center_entity: String,
    /// Field 41: the id of the layer activated by the cutscene (the executable
    /// carries the string "ID of layer that will be activated in the CutScene";
    /// inferred from that and the id range, not runtime-proven).
    pub layer_id: u32,
    /// Field 40: script hooks `(156,0,0,4)`.
    pub hooks: Vec<ScriptHook>,
    /// Field 20: the tracks, in file order. Two bodies of the game wrap none.
    pub tracks: Vec<CutsceneTrack>,
    /// Fields not covered by the typed view above, with their wire types.
    pub unmodeled: Vec<CutsceneField>,
}

impl CutsceneBody {
    pub fn event_count(&self) -> usize {
        self.tracks.iter().map(|track| track.events.len()).sum()
    }
}

type Fields = Vec<(u32, Vec<u8>)>;

fn field(fields: &Fields, id: u32) -> Option<&[u8]> {
    fields
        .iter()
        .find(|(key, _)| *key == id)
        .map(|(_, payload)| payload.as_slice())
}

fn read_u32(data: &[u8], pos: usize) -> Option<u32> {
    let bytes = data.get(pos..pos + 4)?;
    Some(u32::from_le_bytes(bytes.try_into().ok()?))
}

fn read_i32(data: &[u8]) -> Option<i32> {
    read_u32(data, 0).map(|value| value as i32)
}

fn read_f32(data: &[u8]) -> Option<f32> {
    read_u32(data, 0)
        .map(f32::from_bits)
        .filter(|value| value.is_finite())
}

fn read_string(data: &[u8]) -> String {
    read_length_prefixed_string(data).unwrap_or_default()
}

/// Parses a chunk table held in a field payload.
fn list(data: &[u8]) -> Option<Fields> {
    parse_chunk_elements(data)
        .ok()
        .map(|(_, elements)| elements)
}

fn is_record_class(class: u32) -> bool {
    matches!(class, BODY_CLASS | TRACK_CLASS) || (0x0046_065C..=0x0046_0674).contains(&class)
}

/// Reads one record out of `blob`; `blob` is the record itself, not a wrapper.
fn record(blob: &[u8]) -> Option<(u32, Fields)> {
    let (class, fields) = parse_typed_container(blob).ok()?;
    is_record_class(class).then_some((class, fields))
}

/// Collects the records of a list, unwrapping the one-record wrappers the map
/// stores around them at any depth (`34 -> {30 -> {1 -> events}}`).
fn collect_records(blob: &[u8], depth: u8, out: &mut Vec<(u32, Fields)>) {
    if depth > 4 {
        return;
    }
    if let Some(record) = record(blob) {
        out.push(record);
        return;
    }
    if let Some(entries) = list(blob) {
        for (_, inner) in entries {
            collect_records(&inner, depth + 1, out);
        }
    }
}

/// Parses script hooks (`TScriptControlCSTI`, `(156,0,0,4)`, hook id field 10)
/// from a slot list, unwrapping one-record wrappers at any depth.
fn parse_script_hooks(payload: &[u8]) -> Vec<ScriptHook> {
    let mut out = Vec::new();
    let Some(slots) = list(payload) else {
        return out;
    };
    for (slot, slot_payload) in slots {
        let Some(inner) = list(&slot_payload) else {
            continue;
        };
        for (id, ten) in inner.iter().filter(|(id, _)| *id == 10) {
            let _ = id;
            collect_hook(ten, slot, 0, &mut out);
        }
    }
    out
}

fn collect_hook(blob: &[u8], slot: u32, depth: u8, out: &mut Vec<ScriptHook>) {
    if depth > 4 {
        return;
    }
    if let Ok((class, fields)) = parse_typed_container(blob)
        && class == SCRIPT_HOOK_CLASS
    {
        if let Some(hook_id) = field(&fields, 10).and_then(|payload| read_u32(payload, 0)) {
            out.push(ScriptHook { slot, hook_id });
        }
        return;
    }
    if let Some(entries) = list(blob) {
        for (_, inner) in entries {
            collect_hook(&inner, slot, depth + 1, out);
        }
    }
}

/// Reads a `{10 -> id}` field that may be either a byte or a reference.
fn read_ref(payload: &[u8]) -> Option<u32> {
    let fields = list(payload)?;
    read_u32(field(&fields, 10)?, 0)
}

/// Reads a SHAKE event's field 50. Missing inner fields stay at defaults.
fn parse_shake(payload: &[u8]) -> Option<CutsceneShake> {
    let fields = list(payload)?;
    let number = |id| field(&fields, id).and_then(read_f32);
    let mut direction = [0.0; 3];
    if let Some(bytes) = field(&fields, 26) {
        for (index, slot) in direction.iter_mut().enumerate() {
            let start = index * 4;
            let chunk = bytes.get(start..start + 4)?;
            *slot = f32::from_bits(u32::from_le_bytes(chunk.try_into().ok()?));
        }
    }
    Some(CutsceneShake {
        iterations: field(&fields, 20)
            .and_then(|payload| payload.first())
            .copied()
            .unwrap_or(0),
        min_frequency: number(21).unwrap_or(0.0),
        max_frequency: number(22).unwrap_or(0.0),
        min_amplitude: number(23).unwrap_or(0.0),
        max_amplitude: number(24).unwrap_or(0.0),
        relaxation: number(25).unwrap_or(0.0),
        direction,
    })
}

/// Reads a `{20 chunk, 21 name}` record pair.
fn record_pair(payload: &[u8]) -> (String, String) {
    let Some(fields) = list(payload) else {
        return (String::new(), String::new());
    };
    (
        field(&fields, 20).map(read_string).unwrap_or_default(),
        field(&fields, 21).map(read_string).unwrap_or_default(),
    )
}

/// Field 21 of a script block: a line count followed by the lines.
fn script_source(payload: &[u8]) -> Option<String> {
    let count = read_i32(payload)?;
    if !(0..=4096).contains(&count) {
        return None;
    }
    let mut pos = 4;
    let mut lines = Vec::with_capacity(count as usize);
    for _ in 0..count {
        let len = read_u32(payload, pos)? as usize;
        let start = pos.checked_add(4)?;
        let end = start.checked_add(len)?;
        let line = payload.get(start..end)?;
        lines.push(
            String::from_utf8_lossy(line)
                .trim_end_matches('\0')
                .to_string(),
        );
        pos = end;
    }
    Some(lines.join("\n"))
}

fn script_block(fields: &Fields) -> CutsceneScript {
    CutsceneScript {
        source: field(fields, 21)
            .and_then(script_source)
            .unwrap_or_default(),
        bytecode: field(fields, 23).map(<[u8]>::to_vec).unwrap_or_default(),
    }
}

/// Table of unmodeled event fields: class -> id -> wire type. Derived from every
/// shipped OMP (see `docs/rea/cutscene-rea-findings.md`); a `None` means the
/// field is already modeled above or its shape is not asserted.
fn event_extra_kind(class: u8, id: u32) -> Option<CutsceneValueKind> {
    if id == 23 {
        return Some(CutsceneValueKind::U8);
    }
    if id == 24 {
        return Some(CutsceneValueKind::Lua);
    }
    let kind = match class {
        event_class::ANIMATION => return None,
        event_class::FACE => {
            if id == 35 {
                CutsceneValueKind::U8
            } else if id == 36 {
                CutsceneValueKind::F32
            } else {
                return None;
            }
        }
        event_class::CAMERA => return None,
        event_class::SCRIPT => {
            if id == 32 {
                CutsceneValueKind::Structure
            } else {
                return None;
            }
        }
        event_class::SOUND => {
            if id == 33 {
                CutsceneValueKind::U32
            } else {
                return None;
            }
        }
        event_class::SPAWN_MINION => return None,
        _ => return None,
    };
    Some(kind)
}

fn track_extra_kind(id: u32) -> Option<CutsceneValueKind> {
    match id {
        30 => Some(CutsceneValueKind::U8),
        32 | 33 => Some(CutsceneValueKind::Lua),
        _ => None,
    }
}

fn body_extra_kind(id: u32) -> Option<CutsceneValueKind> {
    match id {
        11 => Some(CutsceneValueKind::I32),
        42 | 43 | 45 | 49 | 51 => Some(CutsceneValueKind::U8),
        46 => Some(CutsceneValueKind::F32),
        _ => None,
    }
}

#[derive(Clone, Copy)]
enum CutsceneValueKind {
    U8,
    I32,
    U32,
    F32,
    Structure,
    Lua,
}

fn find_lua_source(payload: &[u8], depth: u8) -> Option<String> {
    if depth > 4 {
        return None;
    }
    let fields = list(payload)?;
    if let Some(text) = field(&fields, 21).and_then(script_source) {
        return Some(text);
    }
    fields
        .iter()
        .find_map(|(_, inner)| find_lua_source(inner, depth + 1))
}

fn typed_value(kind: CutsceneValueKind, id: u32, raw: &[u8]) -> CutsceneValue {
    match kind {
        CutsceneValueKind::U8 => raw
            .first()
            .map_or(CutsceneValue::Bytes, |value| CutsceneValue::U8(*value)),
        CutsceneValueKind::I32 => read_i32(raw).map_or(CutsceneValue::Bytes, CutsceneValue::I32),
        CutsceneValueKind::U32 => read_u32(raw, 0).map_or(CutsceneValue::Bytes, CutsceneValue::U32),
        CutsceneValueKind::F32 => read_f32(raw).map_or(CutsceneValue::Bytes, CutsceneValue::F32),
        CutsceneValueKind::Structure => list(raw).map_or(CutsceneValue::Bytes, |entries| {
            CutsceneValue::Structure(
                entries
                    .into_iter()
                    .map(|(inner_id, payload)| CutsceneField {
                        id: inner_id,
                        // SPAWN 34 carries five single-byte slots (20..24); their
                        // wire type is u8. Their meaning is still unasserted.
                        value: if id == 34 {
                            payload
                                .first()
                                .map_or(CutsceneValue::Bytes, |value| CutsceneValue::U8(*value))
                        } else {
                            CutsceneValue::Bytes
                        },
                        raw: payload,
                    })
                    .collect(),
            )
        }),
        CutsceneValueKind::Lua => CutsceneValue::Lua(CutsceneLuaBlock {
            source: find_lua_source(raw, 0).unwrap_or_default(),
            raw: raw.to_vec(),
        }),
    }
}

fn extra_fields(
    fields: &Fields,
    kind: impl Fn(u32) -> Option<CutsceneValueKind>,
) -> Vec<CutsceneField> {
    fields
        .iter()
        .filter_map(|(id, raw)| {
            let kind = kind(*id)?;
            Some(CutsceneField {
                id: *id,
                value: typed_value(kind, *id, raw),
                raw: raw.clone(),
            })
        })
        .collect()
}

fn parse_event(class: u32, fields: &Fields) -> CutsceneEvent {
    let mut event = CutsceneEvent::new((class & 0xFF) as u8);
    if let Some(payload) = field(fields, 20)
        && let Some(time) = read_f32(payload)
    {
        event.time = time;
        event.has_time = true;
    }
    event.name = field(fields, 21).map(read_string).unwrap_or_default();
    if let Some(payload) = field(fields, 22) {
        event.order = read_i32(payload).unwrap_or(-1);
    }
    // Field 24: `[0]` on most; non-trivial payload = embedded script control.
    event.conditional_script = match field(fields, 24) {
        Some(payload) => payload.len() > 1 || payload.first().is_some_and(|byte| *byte != 0),
        None => false,
    };

    match event.record_class {
        event_class::ANIMATION => {
            if let Some(payload) = field(fields, 30)
                && let Some(pair) = list(payload)
                && let Some(reference) = field(&pair, 20)
                && let Some(inner) = list(reference)
            {
                event.chunk = field(&inner, 20).map(read_string).unwrap_or_default();
                event.subject = field(&inner, 21).map(read_string).unwrap_or_default();
            }
            event.actor = field(fields, 33).map(read_string).unwrap_or_default();
            event.target = field(fields, 34).map(read_string).unwrap_or_default();
            event.mode = field(fields, 35)
                .and_then(|payload| read_u32(payload, 0))
                .unwrap_or(0);
        }
        event_class::FACE => {
            if let Some(payload) = field(fields, 30)
                && let Some(inner) = list(payload)
            {
                event.subject = field(&inner, 31).map(read_string).unwrap_or_default();
            }
            event.actor = field(fields, 32).map(read_string).unwrap_or_default();
            event.blend_in = field(fields, 33).and_then(read_f32).unwrap_or(0.0);
            event.blend_out = field(fields, 34).and_then(read_f32).unwrap_or(0.0);
        }
        event_class::SHAKE => {
            if let Some(payload) = field(fields, 50) {
                event.shake = parse_shake(payload);
                if let Some(inner) = list(payload) {
                    event.duration = field(&inner, 27).and_then(read_f32).unwrap_or(0.0);
                }
            }
        }
        event_class::FADE_IN | event_class::FADE_OUT => {
            event.color = field(fields, 30)
                .and_then(|payload| read_u32(payload, 0))
                .unwrap_or(0);
            event.duration = field(fields, 31).and_then(read_f32).unwrap_or(0.0);
        }
        event_class::CAMERA => {
            event.camera_id = field(fields, 30).and_then(read_ref).unwrap_or(0);
            event.field_of_view = field(fields, 33).and_then(read_f32).unwrap_or(0.0);
            event.camera_31 = field(fields, 31).and_then(read_f32).unwrap_or(0.0);
            event.camera_32 = field(fields, 32).and_then(read_f32).unwrap_or(0.0);
        }
        event_class::SCRIPT => {
            event.script = field(fields, 30)
                .and_then(list)
                .map(|inner| script_block(&inner));
        }
        event_class::DIALOGUE => {
            if let Some(payload) = field(fields, 40)
                && let Some(inner) = list(payload)
            {
                event.subject = field(&inner, 20).map(read_string).unwrap_or_default();
            }
            event.actor = field(fields, 43).map(read_string).unwrap_or_default();
        }
        event_class::SOUND => {
            if let Some(payload) = field(fields, 30) {
                let (chunk, name) = record_pair(payload);
                event.chunk = chunk;
                event.subject = name;
            }
            event.actor = field(fields, 32).map(read_string).unwrap_or_default();
        }
        event_class::SPAWN_MINION => {
            event.subject = field(fields, 30).map(read_string).unwrap_or_default();
            event.actor = field(fields, 36).map(read_string).unwrap_or_default();
            event.player = field(fields, 31).map(read_string).unwrap_or_default();
            event.target = field(fields, 36).map(read_string).unwrap_or_default();
            event.mode = field(fields, 35)
                .and_then(|payload| read_u32(payload, 0))
                .unwrap_or(0);
            if let Some(payload) = field(fields, 34)
                && let Some(entries) = list(payload)
            {
                event.minion_types = entries
                    .into_iter()
                    .filter_map(|(_, raw)| raw.first().copied())
                    .collect();
            }
            event.count = field(fields, 33)
                .and_then(|payload| payload.first())
                .copied()
                .unwrap_or(0) as u32;
        }
        event_class::CENTER => {
            event.subject = field(fields, 50).map(read_string).unwrap_or_default();
        }
        event_class::VIDEO => {
            event.subject = field(fields, 31).map(read_string).unwrap_or_default();
        }
        _ => {}
    }

    event.unmodeled = extra_fields(fields, |id| event_extra_kind(event.record_class, id));
    event
}

fn parse_body(fields: &Fields) -> CutsceneBody {
    let mut body = CutsceneBody {
        id: field(fields, 10)
            .and_then(|payload| read_u32(payload, 0))
            .unwrap_or(0),
        name: field(fields, 12).map(read_string).unwrap_or_default(),
        layer_id: field(fields, 41)
            .and_then(|payload| read_u32(payload, 0))
            .unwrap_or(0),
        camera_id: field(fields, 47).and_then(read_ref).unwrap_or(0),
        center_entity: field(fields, 48).map(read_string).unwrap_or_default(),
        hooks: field(fields, 40)
            .map(parse_script_hooks)
            .unwrap_or_default(),
        tracks: Vec::new(),
        unmodeled: Vec::new(),
    };

    body.unmodeled = extra_fields(fields, body_extra_kind);

    if let Some(payload) = field(fields, 20) {
        let mut records = Vec::new();
        collect_records(payload, 1, &mut records);
        body.tracks = records
            .iter()
            .filter(|(class, _)| *class == TRACK_CLASS)
            .map(|(_, fields)| parse_track(fields))
            .collect();
    }
    body
}

fn parse_track(fields: &Fields) -> CutsceneTrack {
    let mut track = CutsceneTrack {
        title: field(fields, 20).map(read_string).unwrap_or_default(),
        description: field(fields, 21).map(read_string).unwrap_or_default(),
        hooks: field(fields, 31)
            .map(parse_script_hooks)
            .unwrap_or_default(),
        events: Vec::new(),
        unmodeled: Vec::new(),
    };
    if let Some(payload) = field(fields, 34) {
        let mut records = Vec::new();
        collect_records(payload, 1, &mut records);
        track.events = records
            .into_iter()
            .filter(|(class, _)| {
                is_record_class(*class) && *class != BODY_CLASS && *class != TRACK_CLASS
            })
            .map(|(class, fields)| parse_event(class, &fields))
            .collect();
    }
    track.unmodeled = extra_fields(fields, track_extra_kind);
    track
}

/// Parses the bodies chunk of main list item 120.
pub fn parse_cutscene_body_chunk(chunk: &[u8]) -> Vec<CutsceneBody> {
    let mut records = Vec::new();
    collect_records(chunk, 0, &mut records);
    records
        .iter()
        .filter(|(class, _)| *class == BODY_CLASS)
        .map(|(_, fields)| parse_body(fields))
        .collect()
}

/// Parses OMP `item 103` cut lists (class 49) and camera rails (class 59).
pub fn parse_cutscene_sequences(chunk: &[u8]) -> Vec<CutsceneSequence> {
    fn collect(blob: &[u8], depth: u8, out: &mut Vec<(u32, Fields)>) {
        if depth > 4 {
            return;
        }
        if let Ok((class, fields)) = parse_typed_container(blob)
            && matches!(class, CUTSCENE_SEQUENCE_CLASS | CUTSCENE_RAIL_CLASS)
        {
            out.push((class, fields));
            return;
        }
        if let Some(entries) = list(blob) {
            for (_, inner) in entries {
                collect(&inner, depth + 1, out);
            }
        }
    }
    let mut records = Vec::new();
    collect(chunk, 0, &mut records);
    records
        .into_iter()
        .map(|(class, fields)| {
            let rail = class == CUTSCENE_RAIL_CLASS;
            let mut seq = CutsceneSequence {
                rail,
                id: field(&fields, 10)
                    .and_then(|payload| read_u32(payload, 0))
                    .unwrap_or(0),
                name: field(&fields, 12).map(read_string).unwrap_or_default(),
                duration: 0.0,
                camera_id: 0,
                hooks: field(&fields, 31)
                    .map(parse_script_hooks)
                    .unwrap_or_default(),
                shots: Vec::new(),
            };
            if rail
                && let Some(payload) = field(&fields, 50)
                && payload.len() >= 4
            {
                seq.duration = read_f32(payload).unwrap_or(0.0);
            }
            if let Some(payload) = field(&fields, 21)
                && payload.len() > 1
            {
                seq.camera_id = read_ref(payload).unwrap_or(0);
            }
            if let Some(steps) = field(&fields, 20) {
                let mut step_records = Vec::new();
                // unwrap any wrappers, accept any record class for steps
                fn collect_steps(blob: &[u8], depth: u8, out: &mut Vec<Fields>) {
                    if depth > 4 {
                        return;
                    }
                    if let Ok((_, fields)) = parse_typed_container(blob) {
                        out.push(fields);
                        return;
                    }
                    if let Some(entries) = list(blob) {
                        for (_, inner) in entries {
                            collect_steps(&inner, depth + 1, out);
                        }
                    }
                }
                collect_steps(steps, 1, &mut step_records);
                seq.shots = step_records
                    .into_iter()
                    .map(|f| CutsceneShot {
                        from_camera: field(&f, 50).and_then(read_ref).unwrap_or(0),
                        to_camera: field(&f, 51).and_then(read_ref).unwrap_or(0),
                        duration: field(&f, 52)
                            .filter(|p| p.len() >= 4)
                            .and_then(read_f32)
                            .unwrap_or(0.0),
                    })
                    .collect();
            }
            seq
        })
        .collect()
}

/// Parses every cutscene body of a level package. `data` may be a whole `.omp`
/// file or the container payload that follows its header.
pub fn parse_cutscene_bodies(data: &[u8]) -> Vec<CutsceneBody> {
    let offset = if data.starts_with(OMP_MAGIC) {
        find_omp_master_table_offset(data)
    } else {
        0
    };
    let Some(payload) = data.get(offset..) else {
        return Vec::new();
    };
    let Ok((_, elements)) = parse_chunk_elements(payload) else {
        return Vec::new();
    };
    let Some((_, chunk)) = elements
        .iter()
        .find(|(id, _)| *id == MAP_ITEM_CUTSCENE_BODIES)
    else {
        return Vec::new();
    };
    parse_cutscene_body_chunk(chunk)
}

fn track_type(class: u8) -> &'static str {
    match class {
        event_class::ANIMATION => "ActorAnimation",
        event_class::FACE => "FaceExpression",
        event_class::SHAKE => "CameraShake",
        event_class::FADE_IN => "FadeIn",
        event_class::CAMERA => "CameraPosition",
        event_class::SCRIPT => "LuaScript",
        event_class::DIALOGUE => "DialogueLine",
        event_class::SOUND => "SoundEffect",
        event_class::FADE_OUT => "FadeOut",
        event_class::END => "EndPoint",
        event_class::SPAWN_MINION => "SpawnCharacter",
        event_class::CENTER => "CenterOn",
        event_class::VIDEO => "Video",
        _ => "TrackAction",
    }
}

fn non_empty(value: &str) -> Option<String> {
    (!value.is_empty()).then(|| value.to_string())
}

fn event_track_json(event: &CutsceneEvent) -> CutsceneTrackJson {
    let track_type = track_type(event.record_class);
    // An animation record is named by its chunk (`[MINION_MASTER]ANIM\1`),
    // which is the identity the actor bindings key on.
    let label = match event.record_class {
        event_class::ANIMATION if !event.chunk.is_empty() => event.chunk.clone(),
        event_class::ANIMATION if !event.subject.is_empty() => event.subject.clone(),
        _ if !event.name.is_empty() => event.name.clone(),
        _ => track_type.to_string(),
    };
    CutsceneTrackJson {
        track_type: track_type.to_string(),
        label,
        script_code: event
            .script
            .as_ref()
            .map(|script| script.source.clone())
            .filter(|source| !source.is_empty()),
        target: non_empty(&event.actor),
        animation: match event.record_class {
            event_class::ANIMATION | event_class::FACE => non_empty(&event.subject),
            _ => None,
        },
        subject: non_empty(&event.subject),
        time: event.has_time.then_some(event.time),
        camera_id: (event.camera_id != 0).then_some(event.camera_id),
        order: (event.order != -1).then_some(event.order),
        duration: (event.duration != 0.0).then_some(event.duration),
    }
}

/// Cutscene bodies in the JSON shape the level panel consumes: one sequence per
/// body, one event per track.
pub fn extract_all_cutscenes(data: &[u8]) -> Vec<CutsceneSequenceJson> {
    parse_cutscene_bodies(data)
        .into_iter()
        .map(|body| CutsceneSequenceJson {
            id: if body.name.is_empty() {
                format!("Cutscene_{}", body.id)
            } else {
                body.name.clone()
            },
            events: body
                .tracks
                .iter()
                .map(|track| CutsceneEventJson {
                    name: if track.title.is_empty() {
                        body.name.clone()
                    } else {
                        track.title.clone()
                    },
                    description: non_empty(&track.description),
                    tracks: track.events.iter().map(event_track_json).collect(),
                })
                .collect(),
        })
        .collect()
}

/// A camera of main list item 102, the ones cutscenes cut between.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MapCamera {
    /// Field 10, referenced by cutscene events and rails.
    pub id: u32,
    /// Field 12.
    pub name: String,
    /// Field 20.
    pub position: Vector3,
    /// Field 21.
    pub forward: Vector3,
    /// Field 22.
    pub up: Vector3,
    /// A few shipped cameras carry no vectors.
    pub has_transform: bool,
}

fn vec3_field(fields: &[(u32, &[u8])], id: u32) -> Option<Vector3> {
    let data = fields.iter().find(|(fid, _)| *fid == id)?.1;
    if data.len() < 12 {
        return None;
    }
    Some(Vector3 {
        x: f32::from_le_bytes(data[0..4].try_into().ok()?),
        y: f32::from_le_bytes(data[4..8].try_into().ok()?),
        z: f32::from_le_bytes(data[8..12].try_into().ok()?),
    })
}

/// Parses main list item 102 of an OMP: the cameras of the map.
pub fn parse_map_cameras(data: &[u8]) -> Vec<MapCamera> {
    let Some(chunk) = super::package::omp_item_chunk(data, 102) else {
        return Vec::new();
    };
    let mut cameras = Vec::new();
    super::entities::for_each_wrapped_record(&chunk, |record, file| {
        let fields: Vec<(u32, &[u8])> = record
            .list
            .entries
            .iter()
            .map(|entry| (entry.id, entry.data(file)))
            .collect();
        let mut camera = MapCamera::default();
        for (fid, field) in &fields {
            match *fid {
                10 if field.len() >= 4 => {
                    camera.id = u32::from_le_bytes(field[..4].try_into().unwrap());
                }
                12 => {
                    camera.name = read_length_prefixed_string(field).unwrap_or_default();
                }
                _ => {}
            }
        }
        camera.position = vec3_field(&fields, 20).unwrap_or_default();
        camera.forward = vec3_field(&fields, 21).unwrap_or_default();
        camera.up = vec3_field(&fields, 22).unwrap_or_default();
        camera.has_transform =
            fields.iter().any(|(fid, _)| *fid == 20) && fields.iter().any(|(fid, _)| *fid == 21);
        cameras.push(camera);
    });
    cameras
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::assets::{build_chunk_from_elements, build_typed_container};

    fn text(value: &str) -> Vec<u8> {
        let mut out = (value.len() as u32).to_le_bytes().to_vec();
        out.extend_from_slice(value.as_bytes());
        out
    }

    fn f32_bytes(value: f32) -> Vec<u8> {
        value.to_bits().to_le_bytes().to_vec()
    }

    fn table(entries: &[(u32, Vec<u8>)]) -> Vec<u8> {
        build_chunk_from_elements(true, entries)
    }

    fn animation_event() -> Vec<u8> {
        let pair = table(&[
            (20, text("[MINION_MASTER]ANIM\\1")),
            (21, text("d1_main@1@1")),
        ]);
        let payload = table(&[(20, pair)]);
        build_typed_container(
            0x0046_065C,
            &[
                (20, f32_bytes(2.5)),
                (21, text("Anim")),
                (22, 4i32.to_le_bytes().to_vec()),
                (30, payload),
                (33, text("minionmaster")),
            ],
        )
    }

    fn end_event() -> Vec<u8> {
        build_typed_container(
            0x0046_066A,
            &[
                (20, f32_bytes(90.0)),
                (21, text("End")),
                (22, vec![0xFF, 0xFF, 0xFF, 0xFF]),
            ],
        )
    }

    fn body_chunk() -> Vec<u8> {
        let events = table(&[(30, table(&[(1, animation_event()), (2, end_event())]))]);
        let track = build_typed_container(
            TRACK_CLASS,
            &[(20, text("EVENT0")), (21, text("start")), (34, events)],
        );
        let body = build_typed_container(
            BODY_CLASS,
            &[
                (10, 7u32.to_le_bytes().to_vec()),
                (12, text("CS1_START")),
                (20, table(&[(0, track)])),
                (47, table(&[(10, 42u32.to_le_bytes().to_vec())])),
                (48, text("THRONE")),
            ],
        );
        table(&[(0, body)])
    }

    #[test]
    fn reads_body_tracks_and_events() {
        let bodies = parse_cutscene_body_chunk(&body_chunk());
        assert_eq!(bodies.len(), 1);
        let body = &bodies[0];
        assert_eq!(body.id, 7);
        assert_eq!(body.name, "CS1_START");
        assert_eq!(body.camera_id, 42);
        assert_eq!(body.center_entity, "THRONE");
        assert_eq!(body.tracks.len(), 1);
        assert_eq!(body.event_count(), 2);

        let track = &body.tracks[0];
        assert_eq!(track.title, "EVENT0");
        assert_eq!(track.description, "start");

        let animation = &track.events[0];
        assert_eq!(animation.record_class, event_class::ANIMATION);
        assert!(animation.has_time);
        assert_eq!(animation.time, 2.5);
        assert_eq!(animation.order, 4);
        assert_eq!(animation.actor, "minionmaster");
        assert_eq!(animation.subject, "d1_main@1@1");
        assert_eq!(animation.chunk, "[MINION_MASTER]ANIM\\1");

        let end = &track.events[1];
        assert_eq!(end.record_class, event_class::END);
        assert_eq!(end.order, -1);
        assert_eq!(end.time, 90.0);
    }

    #[test]
    fn shake_spawn_and_body_layer_fields_are_decoded() {
        let mut direction = Vec::new();
        for value in [0.0f32, 0.5, -1.0] {
            direction.extend_from_slice(&value.to_le_bytes());
        }
        let shake = build_typed_container(
            event_class::SHAKE as u32 + 0x0046_0600,
            &[(
                50,
                table(&[
                    (20, vec![3]),
                    (21, 2.0f32.to_le_bytes().to_vec()),
                    (22, 5.0f32.to_le_bytes().to_vec()),
                    (23, 0.1f32.to_le_bytes().to_vec()),
                    (24, 0.2f32.to_le_bytes().to_vec()),
                    (25, 0.5f32.to_le_bytes().to_vec()),
                    (26, direction),
                    (27, 1.5f32.to_le_bytes().to_vec()),
                ]),
            )],
        );
        let spawn = build_typed_container(
            event_class::SPAWN_MINION as u32 + 0x0046_0600,
            &[
                (30, text("SPAWN_1")),
                (31, text("PLAYER1")),
                (36, text("TARGET")),
            ],
        );
        let track = build_typed_container(
            TRACK_CLASS,
            &[(34, table(&[(30, table(&[(1, shake), (2, spawn)]))]))],
        );
        let body = build_typed_container(
            BODY_CLASS,
            &[
                (10, 7u32.to_le_bytes().to_vec()),
                (41, 108u32.to_le_bytes().to_vec()),
                (20, table(&[(0, track)])),
            ],
        );
        let parsed = parse_cutscene_body_chunk(&table(&[(0, body)]));
        assert_eq!(parsed[0].layer_id, 108);

        let shake = parsed[0].tracks[0].events[0]
            .shake
            .as_ref()
            .expect("shake parameters");
        assert_eq!(shake.iterations, 3);
        assert_eq!(shake.min_frequency, 2.0);
        assert_eq!(shake.max_frequency, 5.0);
        assert_eq!(shake.min_amplitude, 0.1);
        assert_eq!(shake.max_amplitude, 0.2);
        assert_eq!(shake.relaxation, 0.5);
        assert_eq!(shake.direction, [0.0, 0.5, -1.0]);
        assert_eq!(parsed[0].tracks[0].events[0].duration, 1.5);

        let spawn = &parsed[0].tracks[0].events[1];
        assert_eq!(spawn.subject, "SPAWN_1");
        assert_eq!(spawn.player, "PLAYER1");
        assert_eq!(spawn.actor, "TARGET");
    }

    #[test]
    fn unmodeled_fields_are_typed_and_keep_raw() {
        let lua = |source: &str| {
            let mut payload = 1i32.to_le_bytes().to_vec();
            payload.extend_from_slice(&text(source));
            table(&[(21, payload)])
        };
        let event = build_typed_container(
            event_class::ANIMATION as u32 + 0x0046_0600,
            &[
                (24, lua("return true")),
                (34, text("GUARDLEFT")),
                (35, 2u32.to_le_bytes().to_vec()),
            ],
        );
        let track = build_typed_container(
            TRACK_CLASS,
            &[
                (30, vec![1]),
                (32, lua("StopCutScene()")),
                (34, table(&[(30, table(&[(1, event)]))])),
            ],
        );
        let body = build_typed_container(
            BODY_CLASS,
            &[
                (10, 7u32.to_le_bytes().to_vec()),
                (11, (-1i32).to_le_bytes().to_vec()),
                (41, 44u32.to_le_bytes().to_vec()),
                (45, vec![127]),
                (46, 0.5f32.to_le_bytes().to_vec()),
                (20, table(&[(0, track)])),
            ],
        );
        let parsed = parse_cutscene_body_chunk(&table(&[(0, body)]));
        let body = &parsed[0];
        assert_eq!(
            body.unmodeled.iter().map(|f| f.id).collect::<Vec<_>>(),
            vec![11, 45, 46]
        );
        assert_eq!(body.layer_id, 44);
        assert_eq!(body.unmodeled[0].value, CutsceneValue::I32(-1));
        assert_eq!(body.unmodeled[1].value, CutsceneValue::U8(127));
        assert_eq!(body.unmodeled[2].value, CutsceneValue::F32(0.5));
        assert_eq!(body.unmodeled[2].raw, 0.5f32.to_le_bytes());

        let track = &body.tracks[0];
        assert_eq!(
            track.unmodeled.iter().map(|f| f.id).collect::<Vec<_>>(),
            vec![30, 32]
        );
        assert_eq!(track.unmodeled[0].value, CutsceneValue::U8(1));
        let CutsceneValue::Lua(block) = &track.unmodeled[1].value else {
            panic!("track 32 is not a Lua block");
        };
        assert_eq!(block.source, "StopCutScene()");

        let event = &track.events[0];
        assert_eq!(
            event.unmodeled.iter().map(|f| f.id).collect::<Vec<_>>(),
            vec![24]
        );
        let CutsceneValue::Lua(block) = &event.unmodeled[0].value else {
            panic!("field 24 is not a Lua block");
        };
        assert_eq!(block.source, "return true");
        assert_eq!(event.target, "GUARDLEFT");
        assert_eq!(event.mode, 2);
    }

    #[test]
    fn script_events_carry_source_and_bytecode() {
        let mut source = 1i32.to_le_bytes().to_vec();
        source.extend_from_slice(&text("SetState(\"A\")"));
        let event = build_typed_container(
            event_class::SCRIPT as u32 + 0x0046_0600,
            &[
                (21, text("Script")),
                (30, table(&[(21, source), (23, b"\x1bLua".to_vec())])),
            ],
        );
        let bodies = parse_cutscene_body_chunk(&table(&[(
            0,
            build_typed_container(
                BODY_CLASS,
                &[(
                    20,
                    table(&[(
                        0,
                        build_typed_container(
                            TRACK_CLASS,
                            &[(34, table(&[(30, table(&[(1, event)]))]))],
                        ),
                    )]),
                )],
            ),
        )]));
        let script = bodies[0].tracks[0].events[0]
            .script
            .as_ref()
            .expect("script block");
        assert_eq!(script.source, "SetState(\"A\")");
        assert_eq!(script.bytecode, b"\x1bLua");
    }

    #[test]
    fn json_adapter_maps_tracks() {
        let sequences = extract_all_cutscenes(&table(&[(MAP_ITEM_CUTSCENE_BODIES, body_chunk())]));
        assert_eq!(sequences.len(), 1);
        assert_eq!(sequences[0].id, "CS1_START");
        assert_eq!(sequences[0].events.len(), 1);
        let tracks = &sequences[0].events[0].tracks;
        assert_eq!(tracks[0].track_type, "ActorAnimation");
        assert_eq!(tracks[0].label, "[MINION_MASTER]ANIM\\1");
        assert_eq!(tracks[0].target.as_deref(), Some("minionmaster"));
        assert_eq!(tracks[0].animation.as_deref(), Some("d1_main@1@1"));
        assert_eq!(tracks[0].time, Some(2.5));
        assert_eq!(tracks[1].track_type, "EndPoint");
        assert_eq!(tracks[1].time, Some(90.0));
        assert_eq!(tracks[1].order, None);
    }

    #[test]
    #[ignore = "scan shipped install"]
    fn scan_shipped_hooks_and_conditional() {
        fn walk(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            let Ok(rd) = std::fs::read_dir(dir) else {
                return;
            };
            for e in rd.flatten() {
                let p = e.path();
                if p.is_dir() {
                    walk(&p, out);
                } else if p
                    .extension()
                    .and_then(|x| x.to_str())
                    .is_some_and(|x| x.eq_ignore_ascii_case("omp"))
                {
                    out.push(p);
                }
            }
        }
        let root = treovl_base::data::test_game_root();
        let mut omps = Vec::new();
        walk(&root, &mut omps);
        let (mut hooks_b, mut hooks_t, mut cond, mut maps) = (0, 0, 0, 0);
        let (mut typed, mut bytes) = (0, 0);
        let (mut shakes, mut shakes_ok, mut spawns, mut layers) = (0, 0, 0, 0);
        for p in omps {
            let Ok(d) = std::fs::read(&p) else { continue };
            let bodies = parse_cutscene_bodies(&d);
            if bodies.is_empty() {
                continue;
            }
            maps += 1;
            for b in &bodies {
                typed += b.unmodeled.len();
                if b.layer_id != 0 {
                    layers += 1;
                }
                hooks_b += b.hooks.len();
                for t in &b.tracks {
                    typed += t.unmodeled.len();
                    hooks_t += t.hooks.len();
                    for e in &t.events {
                        if e.record_class == event_class::SHAKE {
                            shakes += 1;
                            if e.shake.is_some() {
                                shakes_ok += 1;
                            }
                        }
                        if e.record_class == event_class::SPAWN_MINION && !e.player.is_empty() {
                            spawns += 1;
                        }
                        typed += e.unmodeled.len();
                        bytes += e
                            .unmodeled
                            .iter()
                            .filter(|f| matches!(f.value, CutsceneValue::Bytes))
                            .count();
                        if e.conditional_script {
                            cond += 1;
                        }
                    }
                }
            }
        }
        assert_eq!(bytes, 0, "a typed event field did not parse");
        assert_eq!(shakes_ok, shakes, "a SHAKE event did not expose field 50");
        println!(
            "HOOK_SCAN maps={maps} body_hooks={hooks_b} track_hooks={hooks_t} conditional_script={cond} typed_fields={typed} unparsed_event_fields={bytes} body_layers={layers} shakes={shakes_ok}/{shakes} spawn_players={spawns}"
        );
    }

    #[test]
    #[ignore = "scan shipped install"]
    fn scan_shipped_cutscene_sequences() {
        fn walk(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            let Ok(rd) = std::fs::read_dir(dir) else {
                return;
            };
            for e in rd.flatten() {
                let p = e.path();
                if p.is_dir() {
                    walk(&p, out);
                } else if p
                    .extension()
                    .and_then(|x| x.to_str())
                    .is_some_and(|x| x.eq_ignore_ascii_case("omp"))
                {
                    out.push(p);
                }
            }
        }
        let root = treovl_base::data::test_game_root();
        let mut omps = Vec::new();
        walk(&root, &mut omps);
        let (mut seqs, mut rails, mut shots, mut hooks, mut maps) = (0, 0, 0, 0, 0);
        let mut have103 = 0;
        for p in omps {
            let Ok(d) = std::fs::read(&p) else { continue };
            let Ok(item103) =
                crate::engine::assets::world::map::extract_master_item(&d, MAP_ITEM_CUTSCENES)
            else {
                continue;
            };
            have103 += 1;
            let parsed = parse_cutscene_sequences(&item103);
            if parsed.is_empty() {
                continue;
            }
            maps += 1;
            for s in &parsed {
                if s.rail {
                    rails += 1;
                } else {
                    seqs += 1;
                }
                shots += s.shots.len();
                hooks += s.hooks.len();
            }
        }
        println!(
            "SEQ_SCAN have103={have103} maps={maps} cut_lists={seqs} rails={rails} shots={shots} hooks={hooks}"
        );
    }

    #[test]
    fn parses_synthetic_cut_list_and_rail() {
        // camera rail class 59 with field10 id, field50 duration, field21 camera ref,
        // field20 steps {50 from,51 to,52 duration}, field31 hooks.
        let cam1 = build_chunk_from_elements(true, &[(10, 1u32.to_le_bytes().to_vec())]);
        let cam2 = build_chunk_from_elements(true, &[(10, 2u32.to_le_bytes().to_vec())]);
        let shot = build_typed_container(
            0,
            &[(50, cam1), (51, cam2), (52, 1.5f32.to_le_bytes().to_vec())],
        );
        let steps = build_chunk_from_elements(true, &[(0, shot)]);
        let rail = build_typed_container(
            CUTSCENE_RAIL_CLASS,
            &[
                (10, 7u32.to_le_bytes().to_vec()),
                (12, vec![1, 0, 0, 0, b'R']),
                (50, 9.0f32.to_le_bytes().to_vec()),
                (20, steps),
            ],
        );
        let seqs = parse_cutscene_sequences(&rail);
        assert_eq!(seqs.len(), 1);
        let s = &seqs[0];
        assert!(s.rail && s.id == 7 && s.name == "R" && s.duration == 9.0);
        assert_eq!(s.shots.len(), 1);
        assert_eq!(s.shots[0].from_camera, 1);
        assert_eq!(s.shots[0].to_camera, 2);
        assert_eq!(s.shots[0].duration, 1.5);
        // cut list class 49, not a rail
        let cut = build_typed_container(
            CUTSCENE_SEQUENCE_CLASS,
            &[(10, 3u32.to_le_bytes().to_vec())],
        );
        let seqs = parse_cutscene_sequences(&cut);
        assert_eq!(seqs.len(), 1);
        assert!(!seqs[0].rail && seqs[0].id == 3);
    }
}
