//! Particle effects and sound actions.
//!
//! An effect is a record of class `(52,0,115,0)` whose payload lists particle
//! types (`(4,0,115,0)`); every particle type keeps numbers and the events
//! (`(8,0,115,0)`) that spawn another type of the same effect or play a sound.
//! A sound action (`(176,0,0,4)`) is the same event list under field 40, one
//! event per recording. Item 71 of `System.psp` holds the target priority sets
//! and item 86 the particle-map atlas.
//!
//! This module follows TowerHeart's `formats/effect/effect.cpp` (MIT).

use anyhow::{Result, bail};
use serde::Serialize;
use treovl_base::{
    build_chunk_from_elements, build_typed_container, parse_chunk_elements, parse_typed_container,
};

use crate::engine::format::read_length_prefixed_string;

/// Class of an effect record.
pub const EFFECT_CLASS: u32 = 0x0073_0034;
/// Class of one particle type of an effect.
pub const EMITTER_CLASS: u32 = 0x0073_0004;
/// Class of one event of a particle type or a sound action.
pub const EVENT_CLASS: u32 = 0x0073_0008;
/// Class of a sound action record.
pub const ACTION_CLASS: u32 = 0x0400_00B0;
/// Class of one target priority set of item 71.
pub const PRIORITY_SET_CLASS: u32 = 0x0046_003B;
/// Class of a template link that names an effect.
pub const EFFECT_LINK_CLASS: u32 = 0x0046_0756;
/// Class of a template link that names a sound action.
pub const SOUND_LINK_CLASS: u32 = 0x0046_0758;
/// Top level item of `System.psp` that holds the particle map.
pub const PARTICLE_MAP_ITEM: u32 = 86;
/// Top level item of `System.psp` that holds the target priority sets.
pub const TARGET_PRIORITIES_ITEM: u32 = 71;

type Fields = Vec<(u32, Vec<u8>)>;

/// One stored field of an emitter or an event, read by its size.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FieldKind {
    Number,
    Vec3,
    Text,
    Byte,
    List,
    Raw,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Field {
    pub id: u32,
    pub kind: FieldKind,
    pub size: usize,
    pub as_int: i32,
    pub as_float: f32,
    pub vec3: [f32; 3],
    pub text: String,
    pub byte: u8,
}

impl Default for Field {
    fn default() -> Self {
        Self {
            id: 0,
            kind: FieldKind::Raw,
            size: 0,
            as_int: 0,
            as_float: 0.0,
            vec3: [0.0; 3],
            text: String::new(),
            byte: 0,
        }
    }
}

/// A colour as the records pack it: red in the low byte.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Event {
    pub id: i32,
    pub name: String,
    pub fields: Vec<Field>,
    /// Field 50 when it is not -1: the particle type this event spawns.
    pub target_emitter: Option<i32>,
    /// Chunk of the sound record the event plays, from field 70.
    pub sound_chunk: String,
    pub sound_name: String,
}

impl Event {
    pub fn field(&self, id: u32) -> Option<&Field> {
        find_field(&self.fields, id)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Emitter {
    pub id: i32,
    pub name: String,
    pub fields: Vec<Field>,
    pub next_event_id: i32,
    pub events: Vec<Event>,
}

impl Emitter {
    pub fn field(&self, id: u32) -> Option<&Field> {
        find_field(&self.fields, id)
    }

    /// Cells of the particle map, when the record names one.
    pub fn image_min(&self) -> Option<i32> {
        number_of(&self.fields, 52)
    }

    pub fn image_max(&self) -> Option<i32> {
        number_of(&self.fields, 59)
    }

    pub fn color_min(&self) -> Option<Rgb> {
        number_of(&self.fields, 58).map(unpack_rgb)
    }

    pub fn color_max(&self) -> Option<Rgb> {
        number_of(&self.fields, 69).map(unpack_rgb)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Effect {
    pub name: String,
    pub global_id: u32,
    pub flag: u8,
    pub next_emitter_id: i32,
    pub emitters: Vec<Emitter>,
}

impl Effect {
    pub fn emitter(&self, id: i32) -> Option<&Emitter> {
        self.emitters.iter().find(|emitter| emitter.id == id)
    }

    pub fn event_count(&self) -> usize {
        self.emitters
            .iter()
            .map(|emitter| emitter.events.len())
            .sum()
    }
}

/// A sound action: the events it is made of, each playing one recording.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Action {
    pub name: String,
    pub global_id: u32,
    pub flag: u8,
    pub next_event_id: i32,
    pub max_simultaneous: Option<i32>,
    pub next_delay: Option<f32>,
    pub next_delay_spread: Option<f32>,
    pub events: Vec<Event>,
}

/// One set of item 71: the weights a character gives its target kinds.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TargetPrioritySet {
    pub id: i32,
    pub name: String,
    pub brown: Option<i32>,
    pub red: Option<i32>,
    pub green: Option<i32>,
    pub blue: Option<i32>,
    pub others: Option<i32>,
    pub overlord: Option<i32>,
    pub fields: Vec<Field>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TargetPriorities {
    pub range: f32,
    pub flag: u8,
    pub next_set_id: i32,
    pub range_two: f32,
    pub sets: Vec<TargetPrioritySet>,
}

/// One cell of the particle map: the left and right u, the bottom and top v,
/// v growing downwards, each edge half a texel inside the cell.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct AtlasCell {
    pub left: f32,
    pub bottom: f32,
    pub right: f32,
    pub top: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ParticleMap {
    pub magic: String,
    pub cells: Vec<AtlasCell>,
}

/// A behaviour of a character template that names a target priority set.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PriorityLink {
    pub behaviour_class: u32,
    pub behaviour_name: String,
    pub set_id: i32,
}

/// One slot of item 78 of `System.psp`: an engine event bound to a record.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ActionSlot {
    pub slot: u32,
    pub target_id: u32,
    pub name: String,
}

/// Item 78 of `System.psp`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ActionSlots {
    pub version: i32,
    pub parameters: Vec<Field>,
    pub entries: Vec<ActionSlot>,
}

/// An effect or a sound action an object template names.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct EffectLink {
    pub host_field: u32,
    pub sound: bool,
    pub global_id: u32,
    pub name: String,
    pub bone: String,
    pub offset: [f32; 3],
}

fn u32_at(data: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(data.get(at..at + 4)?.try_into().ok()?))
}

fn i32_at(data: &[u8], at: usize) -> Option<i32> {
    Some(i32::from_le_bytes(data.get(at..at + 4)?.try_into().ok()?))
}

fn f32_at(data: &[u8], at: usize) -> Option<f32> {
    Some(f32::from_le_bytes(data.get(at..at + 4)?.try_into().ok()?))
}

fn read_u32(data: &[u8]) -> Option<u32> {
    u32_at(data, 0)
}

fn read_i32(data: &[u8]) -> Option<i32> {
    i32_at(data, 0)
}

fn read_f32(data: &[u8]) -> Option<f32> {
    f32_at(data, 0)
}

fn read_string(data: &[u8]) -> String {
    read_length_prefixed_string(data).unwrap_or_default()
}

fn field(fields: &Fields, id: u32) -> Option<&[u8]> {
    fields
        .iter()
        .find(|(field_id, _)| *field_id == id)
        .map(|(_, payload)| payload.as_slice())
}

fn find_field(fields: &[Field], id: u32) -> Option<&Field> {
    fields.iter().find(|field| field.id == id)
}

fn number_of(fields: &[Field], id: u32) -> Option<i32> {
    find_field(fields, id)
        .filter(|field| field.kind == FieldKind::Number)
        .map(|field| field.as_int)
}

fn list(payload: &[u8]) -> Option<Fields> {
    parse_chunk_elements(payload)
        .ok()
        .map(|(_, elements)| elements)
}

/// A list parsed without dropping the `01 01 00` magic. A one entry list whose
/// entry is id 1 at offset 0 is byte for byte the magic, so the wrapper tables
/// of the effect records are read like the game's own parser reads them.
fn raw_list(payload: &[u8]) -> Option<Fields> {
    let table = treovl_base::format::parse_raw_container_table(payload, 0, false).ok()?;
    Some(treovl_base::format::extract_elements_from_table(
        payload, &table,
    ))
}

/// The empty wrapped list: a list of one entry holding an empty list.
fn is_empty_wrapped_list(payload: &[u8]) -> bool {
    payload == [1, 1, 0, 0]
}

fn read_field(id: u32, payload: &[u8]) -> Field {
    let size = payload.len();
    let mut field = Field {
        id,
        size,
        ..Field::default()
    };
    if size == 4 && !is_empty_wrapped_list(payload) {
        field.kind = FieldKind::Number;
        field.as_int = read_i32(payload).unwrap_or(0);
        field.as_float = read_f32(payload).unwrap_or(0.0);
        return field;
    }
    if size == 1 {
        field.kind = FieldKind::Byte;
        field.byte = payload[0];
        return field;
    }
    if let Some(text) = read_text(payload) {
        field.kind = FieldKind::Text;
        field.text = text;
        return field;
    }
    if size == 12 {
        field.kind = FieldKind::Vec3;
        field.vec3 = [
            f32_at(payload, 0).unwrap_or(0.0),
            f32_at(payload, 4).unwrap_or(0.0),
            f32_at(payload, 8).unwrap_or(0.0),
        ];
        return field;
    }
    if let Some(entries) = list(payload)
        && !entries.is_empty()
    {
        field.kind = FieldKind::List;
    }
    field
}

/// An i32 length followed by that many printable characters, a trailing zero
/// allowed inside the count.
fn read_text(payload: &[u8]) -> Option<String> {
    if payload.len() < 5 {
        return None;
    }
    let length = read_i32(payload)?;
    if length < 0 || length as usize + 4 != payload.len() {
        return None;
    }
    let mut text = &payload[4..4 + length as usize];
    while text.last() == Some(&0) {
        text = &text[..text.len() - 1];
    }
    let trimmed = text;
    if trimmed.is_empty()
        || !trimmed
            .iter()
            .all(|byte| byte.is_ascii_graphic() || *byte == b' ')
    {
        return None;
    }
    Some(String::from_utf8_lossy(trimmed).into_owned())
}

fn unpack_rgb(packed: i32) -> Rgb {
    let bits = packed as u32;
    Rgb {
        r: (bits & 0xFF) as u8,
        g: ((bits >> 8) & 0xFF) as u8,
        b: ((bits >> 16) & 0xFF) as u8,
    }
}

/// A record: its class and its fields.
struct Record {
    class: u32,
    fields: Fields,
}

fn record(blob: &[u8]) -> Option<Record> {
    let (class, fields) = parse_typed_container(blob).ok()?;
    Some(Record { class, fields })
}

/// The records of a wrapped list `{10 next id, 1 -> records}`.
struct WrappedRecords {
    next_id: i32,
    records: Vec<Record>,
}

fn wrapped_records(payload: &[u8], what: &str) -> Result<WrappedRecords> {
    // The empty list is stored as a one entry list holding a zero byte; the
    // chunk parser sees that as no entries at all, so it is handled here.
    if is_empty_wrapped_list(payload) {
        return Ok(WrappedRecords {
            next_id: 0,
            records: Vec::new(),
        });
    }
    let wrapper =
        raw_list(payload).ok_or_else(|| anyhow::anyhow!("the {what} wrapper is not a list"))?;
    let next_id = field(&wrapper, 10).and_then(read_i32).unwrap_or(0);
    let inner =
        field(&wrapper, 1).ok_or_else(|| anyhow::anyhow!("the {what} list has no entry 1"))?;
    if inner.len() <= 1 {
        return Ok(WrappedRecords {
            next_id,
            records: Vec::new(),
        });
    }
    let entries =
        raw_list(inner).ok_or_else(|| anyhow::anyhow!("the {what} records are not a list"))?;
    let mut records = Vec::with_capacity(entries.len());
    for (id, blob) in entries {
        let parsed = record(&blob)
            .ok_or_else(|| anyhow::anyhow!("entry {id} of the {what} list is not a record"))?;
        records.push(parsed);
    }
    Ok(WrappedRecords { next_id, records })
}

fn parse_event(record: Record) -> Result<Event> {
    if record.class != EVENT_CLASS {
        bail!("an event record has the class 0x{:08X}", record.class);
    }
    let fields: Vec<Field> = record
        .fields
        .iter()
        .map(|(id, payload)| read_field(*id, payload))
        .collect();
    let mut event = Event {
        id: number_of(&fields, 1).unwrap_or(-1),
        name: find_field(&fields, 2)
            .filter(|field| field.kind == FieldKind::Text)
            .map(|field| field.text.clone())
            .unwrap_or_default(),
        fields,
        target_emitter: number_of_current(&record.fields, 50).filter(|id| *id >= 0),
        sound_chunk: String::new(),
        sound_name: String::new(),
    };
    if let Some(payload) = field(&record.fields, 70)
        && payload.len() > 1
        && let Some(link) = list(payload)
    {
        event.sound_chunk = field(&link, 20).map(read_string).unwrap_or_default();
        event.sound_name = field(&link, 21).map(read_string).unwrap_or_default();
    }
    Ok(event)
}

fn number_of_current(fields: &Fields, id: u32) -> Option<i32> {
    field(fields, id).and_then(read_i32)
}

fn parse_emitter(record: Record) -> Result<Emitter> {
    if record.class != EMITTER_CLASS {
        bail!(
            "a particle type record has the class 0x{:08X}",
            record.class
        );
    }
    let fields: Vec<Field> = record
        .fields
        .iter()
        .map(|(id, payload)| read_field(*id, payload))
        .collect();
    let mut emitter = Emitter {
        id: number_of(&fields, 1).unwrap_or(-1),
        name: find_field(&fields, 2)
            .filter(|field| field.kind == FieldKind::Text)
            .map(|field| field.text.clone())
            .unwrap_or_default(),
        fields,
        next_event_id: 0,
        events: Vec::new(),
    };
    if let Some(payload) = field(&record.fields, 50)
        && !is_empty_wrapped_list(payload)
    {
        let wrapped = wrapped_records(payload, "event")?;
        emitter.next_event_id = wrapped.next_id;
        emitter.events = wrapped
            .records
            .into_iter()
            .map(parse_event)
            .collect::<Result<_>>()?;
    }
    Ok(emitter)
}

/// Reads an effect record. `name` is the record's cached name, when the caller
/// has one.
pub fn parse_effect(data: &[u8], name: &str) -> Result<Effect> {
    let record = record(data).ok_or_else(|| anyhow::anyhow!("not a typed container"))?;
    if record.class != EFFECT_CLASS {
        bail!("0x{:08X} is not an effect record", record.class);
    }
    let mut effect = Effect {
        name: name.to_string(),
        global_id: field(&record.fields, 22).and_then(read_u32).unwrap_or(0),
        flag: field(&record.fields, 23)
            .and_then(|payload| payload.first())
            .copied()
            .unwrap_or(0),
        next_emitter_id: 0,
        emitters: Vec::new(),
    };
    let payload =
        field(&record.fields, 1).ok_or_else(|| anyhow::anyhow!("no payload list in field 1"))?;
    let outer = list(payload).ok_or_else(|| anyhow::anyhow!("field 1 is not a list"))?;
    let emitters =
        field(&outer, 30).ok_or_else(|| anyhow::anyhow!("the payload holds no field 30"))?;
    let wrapped = wrapped_records(emitters, "particle type")?;
    effect.next_emitter_id = wrapped.next_id;
    effect.emitters = wrapped
        .records
        .into_iter()
        .map(parse_emitter)
        .collect::<Result<_>>()?;
    Ok(effect)
}

/// Reads a sound action record.
pub fn parse_action(data: &[u8], name: &str) -> Result<Action> {
    let record = record(data).ok_or_else(|| anyhow::anyhow!("not a typed container"))?;
    if record.class != ACTION_CLASS {
        bail!("0x{:08X} is not a sound action record", record.class);
    }
    let mut action = Action {
        name: name.to_string(),
        global_id: field(&record.fields, 22).and_then(read_u32).unwrap_or(0),
        flag: field(&record.fields, 23)
            .and_then(|payload| payload.first())
            .copied()
            .unwrap_or(0),
        next_event_id: 0,
        max_simultaneous: None,
        next_delay: None,
        next_delay_spread: None,
        events: Vec::new(),
    };
    let payload =
        field(&record.fields, 40).ok_or_else(|| anyhow::anyhow!("no event list in field 40"))?;
    let holder = list(payload).ok_or_else(|| anyhow::anyhow!("field 40 is not a list"))?;
    action.max_simultaneous = field(&holder, 20).and_then(read_i32);
    action.next_delay = field(&holder, 21).and_then(read_f32);
    action.next_delay_spread = field(&holder, 22).and_then(read_f32);
    let wrapped = wrapped_records(payload, "event")?;
    action.next_event_id = wrapped.next_id;
    action.events = wrapped
        .records
        .into_iter()
        .map(parse_event)
        .collect::<Result<_>>()?;
    Ok(action)
}

fn parse_priority_set(record: Record) -> Result<TargetPrioritySet> {
    if record.class != PRIORITY_SET_CLASS {
        bail!("a target priority set has the class 0x{:08X}", record.class);
    }
    let fields: Vec<Field> = record
        .fields
        .iter()
        .map(|(id, payload)| read_field(*id, payload))
        .collect();
    Ok(TargetPrioritySet {
        id: number_of(&fields, 1).unwrap_or(-1),
        name: find_field(&fields, 2)
            .filter(|field| field.kind == FieldKind::Text)
            .map(|field| field.text.clone())
            .unwrap_or_default(),
        brown: number_of(&fields, 20),
        red: number_of(&fields, 21),
        green: number_of(&fields, 22),
        blue: number_of(&fields, 23),
        others: number_of(&fields, 25),
        overlord: number_of(&fields, 26),
        fields,
    })
}

/// Reads item 71 of `System.psp`: `{40 f32, 43 byte, 45 -> {10 next id, 1 -> sets}, 46 f32}`.
pub fn parse_target_priorities(data: &[u8]) -> Result<TargetPriorities> {
    let fields = list(data).ok_or_else(|| anyhow::anyhow!("item 71 is not a list"))?;
    let mut priorities = TargetPriorities {
        range: field(&fields, 40).and_then(read_f32).unwrap_or(0.0),
        flag: field(&fields, 43)
            .and_then(|payload| payload.first())
            .copied()
            .unwrap_or(0),
        next_set_id: 0,
        range_two: field(&fields, 46).and_then(read_f32).unwrap_or(0.0),
        sets: Vec::new(),
    };
    let sets = field(&fields, 45)
        .ok_or_else(|| anyhow::anyhow!("item 71 holds no set list in field 45"))?;
    let wrapped = wrapped_records(sets, "target priority set")?;
    priorities.next_set_id = wrapped.next_id;
    priorities.sets = wrapped
        .records
        .into_iter()
        .map(parse_priority_set)
        .collect::<Result<_>>()?;
    Ok(priorities)
}

/// Reads the particle map table: a magic, one byte, then sixteen bytes per cell.
pub fn parse_particle_map(table: &[u8]) -> Result<ParticleMap> {
    if table.len() < 5 {
        bail!("a particle map holds at least a magic and a version byte");
    }
    let magic = &table[..4];
    if !magic.iter().all(|byte| byte.is_ascii_graphic()) {
        bail!("a particle map starts with a printable magic");
    }
    let body = &table[5..];
    if !body.len().is_multiple_of(16) {
        bail!(
            "a particle map holds sixteen bytes per cell, {} bytes do not divide",
            body.len()
        );
    }
    let cells = body
        .as_chunks::<16>()
        .0
        .iter()
        .map(|cell| AtlasCell {
            left: f32_at(cell, 0).unwrap_or(0.0),
            bottom: f32_at(cell, 4).unwrap_or(0.0),
            right: f32_at(cell, 8).unwrap_or(0.0),
            top: f32_at(cell, 12).unwrap_or(0.0),
        })
        .collect();
    Ok(ParticleMap {
        magic: String::from_utf8_lossy(magic).into_owned(),
        cells,
    })
}

/// Every effect or sound link of an object template record.
pub fn effect_links_of(template: &[u8]) -> Vec<EffectLink> {
    let Some(template_record) = record(template) else {
        return Vec::new();
    };
    let mut links = Vec::new();
    for (host_field, payload) in &template_record.fields {
        if payload.len() < 8 {
            continue;
        }
        let Some(outer) = list(payload) else {
            continue;
        };
        if outer.len() != 1 || outer[0].0 != 1 || outer[0].1.len() <= 1 {
            continue;
        }
        let Some(records) = list(&outer[0].1) else {
            continue;
        };
        for (_, blob) in &records {
            let Some(inner) = record(blob) else {
                break;
            };
            let class = inner.class.to_le_bytes();
            if class[1] != 7 || class[2] != 70 || class[3] != 0 {
                break;
            }
            let sound = inner.class == SOUND_LINK_CLASS;
            if !sound && inner.class != EFFECT_LINK_CLASS {
                continue;
            }
            let mut link = EffectLink {
                host_field: *host_field,
                sound,
                global_id: 0,
                name: String::new(),
                bone: field(&inner.fields, 22)
                    .map(read_string)
                    .unwrap_or_default(),
                offset: [0.0; 3],
            };
            if let Some(target) = field(&inner.fields, 40)
                && let Some(target) = list(target)
            {
                if let Some(reference) = field(&target, 20)
                    && let Some(reference) = list(reference)
                {
                    link.global_id = field(&reference, 19).and_then(read_u32).unwrap_or(0);
                    link.name = field(&reference, 20).map(read_string).unwrap_or_default();
                }
                if let Some(offset) = field(&target, 21) {
                    link.offset = [
                        f32_at(offset, 0).unwrap_or(0.0),
                        f32_at(offset, 4).unwrap_or(0.0),
                        f32_at(offset, 8).unwrap_or(0.0),
                    ];
                }
            }
            links.push(link);
        }
    }
    links
}

/// Top level items that never hold asset records: the string tables and editor
/// data (19, 20, 22, 28) and item 26, the block the records themselves are
/// stored in. TowerHeart skips the same list before `recordsOf`.
const NAMESPACE_SKIP: [u32; 5] = [19, 20, 22, 26, 28];

/// One record stored in a namespace of a pack.
#[derive(Debug, Clone, PartialEq)]
pub struct PackRecord {
    /// The record's class dword.
    pub class: u32,
    /// Field 21, the name the pack caches for the record, when it has one.
    pub name: String,
    /// The record itself, class dword first.
    pub blob: Vec<u8>,
}

/// The records of one namespace item: a list `{20 number, 21 -> {1 -> records}}`.
/// The chunk parser drops the one-entry wrapper (`01 01 00`), so what is left
/// is the list of records itself.
fn records_in_item(payload: &[u8]) -> Vec<PackRecord> {
    let Some((_, outer)) = parse_chunk_elements(payload).ok() else {
        return Vec::new();
    };
    if field(&outer, 20).is_none() || field(&outer, 21).is_none() {
        // Other top level items are tables and editor data, not namespaces.
        return Vec::new();
    }
    let Some(entries) = field(&outer, 21).and_then(list) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (_, blob) in &entries {
        let Some(record) = record(blob) else {
            continue;
        };
        out.push(PackRecord {
            class: record.class,
            name: field(&record.fields, 21)
                .map(read_string)
                .unwrap_or_default(),
            blob: blob.clone(),
        });
    }
    out
}

/// Every record a pack keeps in its namespaces, in file order.
///
/// The namespace items nest their records inside their own containers, so the
/// containers are walked instead of the bytes being scanned: a record that is
/// not stored on the four byte grid is still found.
pub fn records_of_pack(data: &[u8]) -> Result<Vec<PackRecord>> {
    let items = crate::engine::assets::logic::text_tables::pack_items(data)?;
    let mut records = Vec::new();
    for (id, payload) in items {
        if NAMESPACE_SKIP.contains(&id) {
            continue;
        }
        records.extend(records_in_item(&payload));
    }
    Ok(records)
}

/// A record of the expected class that the pack walk could not parse.
#[derive(Debug, Clone, PartialEq)]
pub struct UnparsedRecord {
    /// Field 21 name, when the record has one.
    pub name: String,
}

/// The effects a pack contains, plus the effect records that do not parse.
///
/// Every parseable effect record is listed, including the ones with `flag != 1`
/// and the stubs that store no emitters, the way TowerHeart's `EffectLoader`
/// filters by class only. Callers that want the active particle effects filter
/// on `flag` and `emitters` themselves.
pub fn effects_of_pack_with_unparsed(data: &[u8]) -> Result<(Vec<Effect>, Vec<UnparsedRecord>)> {
    let mut effects = Vec::new();
    let mut unparsed = Vec::new();
    for stored in records_of_pack(data)? {
        if stored.class != EFFECT_CLASS {
            continue;
        }
        match parse_effect(&stored.blob, &stored.name) {
            Ok(effect) => effects.push(effect),
            Err(_) => unparsed.push(UnparsedRecord {
                name: stored.name.clone(),
            }),
        }
    }
    Ok((effects, unparsed))
}

/// The effects a pack contains.
pub fn effects_of_pack(data: &[u8]) -> Result<Vec<Effect>> {
    Ok(effects_of_pack_with_unparsed(data)?.0)
}

/// The sound actions a pack contains, plus the ones that do not parse.
///
/// Like [`effects_of_pack_with_unparsed`], every parseable action record is
/// listed, including actions that store no events.
pub fn actions_of_pack_with_unparsed(data: &[u8]) -> Result<(Vec<Action>, Vec<UnparsedRecord>)> {
    let mut actions = Vec::new();
    let mut unparsed = Vec::new();
    for stored in records_of_pack(data)? {
        if stored.class != ACTION_CLASS {
            continue;
        }
        match parse_action(&stored.blob, &stored.name) {
            Ok(action) => actions.push(action),
            Err(_) => unparsed.push(UnparsedRecord {
                name: stored.name.clone(),
            }),
        }
    }
    Ok((actions, unparsed))
}

/// The sound actions a pack contains.
pub fn actions_of_pack(data: &[u8]) -> Result<Vec<Action>> {
    Ok(actions_of_pack_with_unparsed(data)?.0)
}

/// The behaviours of a template that name a target priority set, in file order.
pub fn priority_links_of(template: &[u8]) -> Vec<PriorityLink> {
    let Some(template_record) = record(template) else {
        return Vec::new();
    };
    let Some(payload) = field(&template_record.fields, 112) else {
        return Vec::new();
    };
    let Some(outer) = list(payload) else {
        return Vec::new();
    };
    let Some(list_entry) = field(&outer, 20) else {
        return Vec::new();
    };
    // The behaviour list is wrapped in a one-entry container; the chunk
    // parser drops that wrapper, so what is left is the records themselves.
    let Some(records) = list(list_entry) else {
        return Vec::new();
    };
    if records.is_empty() {
        return Vec::new();
    }
    let mut links = Vec::new();
    for (_, blob) in &records {
        let Some(behaviour) = record(blob) else {
            break;
        };
        let Some(set) = field(&behaviour.fields, 32) else {
            continue;
        };
        let Some(set) = list(set) else {
            continue;
        };
        let Some(set_id) = field(&set, 20).and_then(read_i32) else {
            continue;
        };
        links.push(PriorityLink {
            behaviour_class: behaviour.class,
            behaviour_name: field(&behaviour.fields, 20)
                .map(read_string)
                .unwrap_or_default(),
            set_id,
        });
    }
    links
}

/// Every behaviour of every template of a pack that names a target priority
/// set, in file order.
pub fn priority_links_of_pack(data: &[u8]) -> Result<Vec<PriorityLink>> {
    let mut links = Vec::new();
    for stored in records_of_pack(data)? {
        links.extend(priority_links_of(&stored.blob));
    }
    Ok(links)
}

/// Reads item 78 of `System.psp`: the engine events bound to a record.
pub fn parse_action_slots(data: &[u8]) -> Result<ActionSlots> {
    let fields = list(data).ok_or_else(|| anyhow::anyhow!("item 78 is not a list"))?;
    let mut slots = ActionSlots {
        version: 0,
        parameters: Vec::new(),
        entries: Vec::new(),
    };
    for (id, payload) in &fields {
        if payload.len() <= 4 {
            let field = read_field(*id, payload);
            if *id == 40 && payload.len() == 4 {
                slots.version = field.as_int;
            }
            slots.parameters.push(field);
            continue;
        }
        let Some(slot) = list(payload) else {
            bail!("slot {id} of item 78 is not a list");
        };
        let Some(reference) = field(&slot, 20) else {
            bail!("slot {id} holds no entry 20");
        };
        let Some(reference) = list(reference) else {
            bail!("slot {id}: entry 20 is not a list");
        };
        slots.entries.push(ActionSlot {
            slot: *id,
            target_id: field(&reference, 19).and_then(read_u32).unwrap_or(0),
            name: field(&reference, 20).map(read_string).unwrap_or_default(),
        });
    }
    Ok(slots)
}

/// Replace one field of a record and rebuild it, keeping every field the
/// parser does not interpret. `None` removes the field.
pub fn set_record_field(record: &[u8], id: u32, payload: Option<&[u8]>) -> Result<Vec<u8>> {
    let (class, mut fields) = parse_typed_container(record)?;
    match payload {
        Some(payload) => match fields.iter_mut().find(|(field, _)| *field == id) {
            Some(field) => field.1 = payload.to_vec(),
            None => fields.push((id, payload.to_vec())),
        },
        None => fields.retain(|(field, _)| *field != id),
    }
    Ok(build_typed_container(class, &fields))
}

/// Rename a record: field 21 is the name a pack caches for it.
pub fn set_record_name(record: &[u8], name: &str) -> Result<Vec<u8>> {
    let payload = crate::engine::format::write_length_prefixed_string(name);
    set_record_field(record, 21, Some(&payload))
}

/// Rebuild a record without changing it. Every field the parser keeps is
/// written back as it was read, which is the identity an edit starts from.
pub fn rebuild_record(record: &[u8]) -> Result<Vec<u8>> {
    let (class, fields) = parse_typed_container(record)?;
    Ok(build_typed_container(class, &fields))
}

/// The record of a pack whose field 22 is `global_id`, class dword first.
pub fn record_of_pack(data: &[u8], class: u32, global_id: u32) -> Result<Vec<u8>> {
    for stored in records_of_pack(data)? {
        if stored.class != class {
            continue;
        }
        if let Some(parsed) = record(&stored.blob)
            && field(&parsed.fields, 22).and_then(read_u32) == Some(global_id)
        {
            return Ok(stored.blob);
        }
    }
    bail!("the pack has no record of class 0x{class:08X} with global id {global_id}")
}

/// Replace that record, rebuilding its namespace list and the pack around it.
pub fn replace_record_in_pack(
    data: &[u8],
    class: u32,
    global_id: u32,
    edited: &[u8],
) -> Result<Vec<u8>> {
    let mut items = crate::engine::container::pack::pack_items(data)?;
    for (item_id, payload) in items.iter_mut() {
        if NAMESPACE_SKIP.contains(item_id) {
            continue;
        }
        let Ok((item_magic, outer)) = parse_chunk_elements(payload) else {
            continue;
        };
        if field(&outer, 20).is_none() {
            continue;
        }
        let Some(list_payload) = field(&outer, 21) else {
            continue;
        };
        let Ok((list_magic, entries)) = parse_chunk_elements(list_payload) else {
            continue;
        };
        let mut replaced = false;
        let mut new_entries = Vec::with_capacity(entries.len());
        for (entry_id, blob) in entries {
            let matches = record(&blob).is_some_and(|stored| {
                stored.class == class
                    && field(&stored.fields, 22).and_then(read_u32) == Some(global_id)
            });
            if matches {
                new_entries.push((entry_id, edited.to_vec()));
                replaced = true;
            } else {
                new_entries.push((entry_id, blob));
            }
        }
        if !replaced {
            continue;
        }
        let list = build_chunk_from_elements(list_magic, &new_entries);
        let new_outer: Vec<(u32, Vec<u8>)> = outer
            .into_iter()
            .map(|(entry_id, blob)| {
                if entry_id == 21 {
                    (entry_id, list.clone())
                } else {
                    (entry_id, blob)
                }
            })
            .collect();
        *payload = build_chunk_from_elements(item_magic, &new_outer);
        return crate::engine::container::pack::rebuild_pack(data, &items);
    }
    bail!("the pack has no record of class 0x{class:08X} with global id {global_id}")
}

/// Field 1 of a record of `class`, which is its id in the owning list.
fn record_id(blob: &[u8], class: u32) -> Option<i32> {
    let (stored_class, fields) = parse_typed_container(blob).ok()?;
    if stored_class != class {
        return None;
    }
    field(&fields, 1).and_then(read_i32)
}

fn is_emitter_record(blob: &[u8], id: i32) -> bool {
    record_id(blob, EMITTER_CLASS) == Some(id)
}

fn is_event_record(blob: &[u8], id: i32) -> bool {
    record_id(blob, EVENT_CLASS) == Some(id)
}

/// The records of a wrapped list `{10 next id, 1 -> records}`, ids kept.
fn wrapped_entries(payload: &[u8]) -> Result<Vec<(u32, Vec<u8>)>> {
    // An empty wrapped list is stored as the one entry marker itself.
    if is_empty_wrapped_list(payload) {
        return Ok(Vec::new());
    }
    let wrapper =
        raw_list(payload).ok_or_else(|| anyhow::anyhow!("a wrapped record list is not a list"))?;
    let inner = field(&wrapper, 1)
        .ok_or_else(|| anyhow::anyhow!("a wrapped record list has no entry 1"))?;
    // `wrapped_records` treats a body shorter than two bytes as no records.
    if inner.len() <= 1 {
        return Ok(Vec::new());
    }
    raw_list(inner).ok_or_else(|| anyhow::anyhow!("the entries of a wrapped list are not a list"))
}

/// Put edited entries back into their wrapper, keeping the other fields.
fn rebuild_wrapped(payload: &[u8], entries: &[(u32, Vec<u8>)]) -> Result<Vec<u8>> {
    // The shipped empty list is the marker itself; keep it verbatim.
    if is_empty_wrapped_list(payload) {
        return Ok(payload.to_vec());
    }
    let mut wrapper =
        raw_list(payload).ok_or_else(|| anyhow::anyhow!("a wrapped record list is not a list"))?;
    let Some(entry) = wrapper.iter_mut().find(|(id, _)| *id == 1) else {
        bail!("a wrapped record list has no entry 1");
    };
    // An emptied list keeps the one byte body the shipped records use for it.
    entry.1 = if entries.is_empty() {
        vec![0]
    } else {
        build_chunk_from_elements(false, entries)
    };
    Ok(build_chunk_from_elements(false, &wrapper))
}

/// Edit the particle types of an effect record and rebuild it.
fn map_emitters(
    record: &[u8],
    edit: impl FnOnce(&mut Vec<(u32, Vec<u8>)>) -> Result<()>,
) -> Result<Vec<u8>> {
    let (class, mut fields) = parse_typed_container(record)?;
    let position = fields
        .iter()
        .position(|(id, _)| *id == 1)
        .ok_or_else(|| anyhow::anyhow!("the effect record has no field 1"))?;
    let (outer_magic, mut outer) = parse_chunk_elements(&fields[position].1)?;
    let emitters = outer
        .iter()
        .position(|(id, _)| *id == 30)
        .ok_or_else(|| anyhow::anyhow!("the effect payload has no field 30"))?;
    let payload = outer[emitters].1.clone();
    let mut entries = wrapped_entries(&payload)?;
    edit(&mut entries)?;
    outer[emitters].1 = rebuild_wrapped(&payload, &entries)?;
    fields[position].1 = build_chunk_from_elements(outer_magic, &outer);
    Ok(build_typed_container(class, &fields))
}

/// Edit the events of one particle type and rebuild the effect record.
fn map_events(
    record: &[u8],
    emitter_id: i32,
    edit: impl FnOnce(&mut Vec<(u32, Vec<u8>)>) -> Result<()>,
) -> Result<Vec<u8>> {
    map_emitters(record, |entries| {
        let entry = entries
            .iter_mut()
            .find(|(_, blob)| is_emitter_record(blob, emitter_id))
            .ok_or_else(|| anyhow::anyhow!("the effect has no particle type {emitter_id}"))?;
        let (class, mut fields) = parse_typed_container(&entry.1)?;
        let position = fields
            .iter()
            .position(|(id, _)| *id == 50)
            .ok_or_else(|| anyhow::anyhow!("particle type {emitter_id} has no event list"))?;
        let payload = fields[position].1.clone();
        let mut events = wrapped_entries(&payload)?;
        edit(&mut events)?;
        fields[position].1 = rebuild_wrapped(&payload, &events)?;
        entry.1 = build_typed_container(class, &fields);
        Ok(())
    })
}

/// Replace one field (number, vec3, colour or text payload) of a particle type.
pub fn set_emitter_field(
    record: &[u8],
    emitter_id: i32,
    field_id: u32,
    payload: Option<&[u8]>,
) -> Result<Vec<u8>> {
    map_emitters(record, |entries| {
        let entry = entries
            .iter_mut()
            .find(|(_, blob)| is_emitter_record(blob, emitter_id))
            .ok_or_else(|| anyhow::anyhow!("the effect has no particle type {emitter_id}"))?;
        entry.1 = set_record_field(&entry.1, field_id, payload)?;
        Ok(())
    })
}

/// Replace one field of an event inside a particle type.
pub fn set_event_field(
    record: &[u8],
    emitter_id: i32,
    event_id: i32,
    field_id: u32,
    payload: Option<&[u8]>,
) -> Result<Vec<u8>> {
    map_events(record, emitter_id, |entries| {
        let entry = entries
            .iter_mut()
            .find(|(_, blob)| is_event_record(blob, event_id))
            .ok_or_else(|| anyhow::anyhow!("particle type {emitter_id} has no event {event_id}"))?;
        entry.1 = set_record_field(&entry.1, field_id, payload)?;
        Ok(())
    })
}

/// Drop a particle type from an effect.
pub fn remove_emitter(record: &[u8], emitter_id: i32) -> Result<Vec<u8>> {
    let mut removed = false;
    let edited = map_emitters(record, |entries| {
        let before = entries.len();
        entries.retain(|(_, blob)| !is_emitter_record(blob, emitter_id));
        removed = entries.len() != before;
        Ok(())
    })?;
    if !removed {
        bail!("the effect has no particle type {emitter_id}");
    }
    Ok(edited)
}

/// Drop an event from a particle type.
pub fn remove_event(record: &[u8], emitter_id: i32, event_id: i32) -> Result<Vec<u8>> {
    let mut removed = false;
    let edited = map_events(record, emitter_id, |entries| {
        let before = entries.len();
        entries.retain(|(_, blob)| !is_event_record(blob, event_id));
        removed = entries.len() != before;
        Ok(())
    })?;
    if !removed {
        bail!("particle type {emitter_id} has no event {event_id}");
    }
    Ok(edited)
}

/// Copy a particle type under the next free id (field 1 and the entry key).
pub fn duplicate_emitter(record: &[u8], emitter_id: i32) -> Result<Vec<u8>> {
    map_emitters(record, |entries| {
        let source = entries
            .iter()
            .find(|(_, blob)| is_emitter_record(blob, emitter_id))
            .map(|(_, blob)| blob.clone())
            .ok_or_else(|| anyhow::anyhow!("the effect has no particle type {emitter_id}"))?;
        let next_id = entries
            .iter()
            .filter_map(|(_, blob)| record_id(blob, EMITTER_CLASS))
            .max()
            .unwrap_or(emitter_id)
            + 1;
        let next_key = entries.iter().map(|(key, _)| *key).max().unwrap_or(0) + 1;
        let copy = set_record_field(&source, 1, Some(&next_id.to_le_bytes()))?;
        entries.push((next_key, copy));
        Ok(())
    })
}

/// Copy an event of a particle type under the next free event id.
pub fn duplicate_event(record: &[u8], emitter_id: i32, event_id: i32) -> Result<Vec<u8>> {
    map_events(record, emitter_id, |entries| {
        let source = entries
            .iter()
            .find(|(_, blob)| is_event_record(blob, event_id))
            .map(|(_, blob)| blob.clone())
            .ok_or_else(|| anyhow::anyhow!("particle type {emitter_id} has no event {event_id}"))?;
        let next_id = entries
            .iter()
            .filter_map(|(_, blob)| record_id(blob, EVENT_CLASS))
            .max()
            .unwrap_or(event_id)
            + 1;
        let next_key = entries.iter().map(|(key, _)| *key).max().unwrap_or(0) + 1;
        let copy = set_record_field(&source, 1, Some(&next_id.to_le_bytes()))?;
        entries.push((next_key, copy));
        Ok(())
    })
}

/// Replace one field of an event of a sound action (field 40 list).
pub fn set_action_event_field(
    record: &[u8],
    event_id: i32,
    field_id: u32,
    payload: Option<&[u8]>,
) -> Result<Vec<u8>> {
    let (class, mut fields) = parse_typed_container(record)?;
    let position = fields
        .iter()
        .position(|(id, _)| *id == 40)
        .ok_or_else(|| anyhow::anyhow!("the action record has no field 40"))?;
    let (holder_magic, mut holder) = parse_chunk_elements(&fields[position].1)?;
    let wrap_position = holder
        .iter()
        .position(|(id, _)| *id == 1)
        .ok_or_else(|| anyhow::anyhow!("the action event list has no entry 1"))?;
    let payload_bytes = holder[wrap_position].1.clone();
    let mut entries = wrapped_entries(&payload_bytes)?;
    let entry = entries
        .iter_mut()
        .find(|(_, blob)| is_event_record(blob, event_id))
        .ok_or_else(|| anyhow::anyhow!("the action has no event {event_id}"))?;
    entry.1 = set_record_field(&entry.1, field_id, payload)?;
    holder[wrap_position].1 = rebuild_wrapped(&payload_bytes, &entries)?;
    fields[position].1 = build_chunk_from_elements(holder_magic, &holder);
    Ok(build_typed_container(class, &fields))
}

/// Replace or drop one field of a sound action's event-list holder (fields 20,
/// 21 and 22: max simultaneous, next delay and its spread).
pub fn set_action_property(
    record: &[u8],
    field_id: u32,
    payload: Option<&[u8]>,
) -> Result<Vec<u8>> {
    let (class, mut fields) = parse_typed_container(record)?;
    let position = fields
        .iter()
        .position(|(id, _)| *id == 40)
        .ok_or_else(|| anyhow::anyhow!("the action record has no field 40"))?;
    let (holder_magic, mut holder) = parse_chunk_elements(&fields[position].1)?;
    match payload {
        Some(payload) => match holder.iter_mut().find(|(id, _)| *id == field_id) {
            Some(field) => field.1 = payload.to_vec(),
            None => holder.push((field_id, payload.to_vec())),
        },
        None => holder.retain(|(id, _)| *id != field_id),
    }
    fields[position].1 = build_chunk_from_elements(holder_magic, &holder);
    Ok(build_typed_container(class, &fields))
}

/// Drop one event from a sound action.
pub fn remove_action_event(record: &[u8], event_id: i32) -> Result<Vec<u8>> {
    let (class, mut fields) = parse_typed_container(record)?;
    let position = fields
        .iter()
        .position(|(id, _)| *id == 40)
        .ok_or_else(|| anyhow::anyhow!("the action record has no field 40"))?;
    let (holder_magic, mut holder) = parse_chunk_elements(&fields[position].1)?;
    let wrap_position = holder
        .iter()
        .position(|(id, _)| *id == 1)
        .ok_or_else(|| anyhow::anyhow!("the action event list has no entry 1"))?;
    let payload_bytes = holder[wrap_position].1.clone();
    let mut entries = wrapped_entries(&payload_bytes)?;
    let before = entries.len();
    entries.retain(|(_, blob)| !is_event_record(blob, event_id));
    if entries.len() == before {
        bail!("the action has no event {event_id}");
    }
    holder[wrap_position].1 = rebuild_wrapped(&payload_bytes, &entries)?;
    fields[position].1 = build_chunk_from_elements(holder_magic, &holder);
    Ok(build_typed_container(class, &fields))
}

/// Copy one event of a sound action under the next free event id.
pub fn duplicate_action_event(record: &[u8], event_id: i32) -> Result<Vec<u8>> {
    let (class, mut fields) = parse_typed_container(record)?;
    let position = fields
        .iter()
        .position(|(id, _)| *id == 40)
        .ok_or_else(|| anyhow::anyhow!("the action record has no field 40"))?;
    let (holder_magic, mut holder) = parse_chunk_elements(&fields[position].1)?;
    let wrap_position = holder
        .iter()
        .position(|(id, _)| *id == 1)
        .ok_or_else(|| anyhow::anyhow!("the action event list has no entry 1"))?;
    let payload_bytes = holder[wrap_position].1.clone();
    let mut entries = wrapped_entries(&payload_bytes)?;
    let source = entries
        .iter()
        .find(|(_, blob)| is_event_record(blob, event_id))
        .map(|(_, blob)| blob.clone())
        .ok_or_else(|| anyhow::anyhow!("the action has no event {event_id}"))?;
    let next_id = entries
        .iter()
        .filter_map(|(_, blob)| record_id(blob, EVENT_CLASS))
        .max()
        .unwrap_or(event_id)
        + 1;
    let next_key = entries.iter().map(|(key, _)| *key).max().unwrap_or(0) + 1;
    let copy = set_record_field(&source, 1, Some(&next_id.to_le_bytes()))?;
    entries.push((next_key, copy));
    holder[wrap_position].1 = rebuild_wrapped(&payload_bytes, &entries)?;
    fields[position].1 = build_chunk_from_elements(holder_magic, &holder);
    Ok(build_typed_container(class, &fields))
}

/// Rebuild an effect record through its nested lists, byte for byte.
///
/// This is the identity every nested edit relies on: an untouched record is
/// written back exactly as it was read.
pub fn rebuild_nested(record: &[u8]) -> Result<Vec<u8>> {
    map_emitters(record, |entries| {
        for (_, blob) in entries.iter_mut() {
            let Ok((class, mut fields)) = parse_typed_container(blob) else {
                continue;
            };
            let Some(position) = fields.iter().position(|(id, _)| *id == 50) else {
                continue;
            };
            let payload = fields[position].1.clone();
            let events = wrapped_entries(&payload)?;
            fields[position].1 = rebuild_wrapped(&payload, &events)?;
            *blob = build_typed_container(class, &fields);
        }
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::assets::{build_chunk_from_elements, build_typed_container};

    fn table(entries: &[(u32, Vec<u8>)]) -> Vec<u8> {
        build_chunk_from_elements(true, entries)
    }

    fn record_bytes(class: u32, entries: &[(u32, Vec<u8>)]) -> Vec<u8> {
        build_typed_container(class, entries)
    }

    fn text(value: &str) -> Vec<u8> {
        let mut out = (value.len() as u32).to_le_bytes().to_vec();
        out.extend_from_slice(value.as_bytes());
        out
    }

    fn number(value: i32) -> Vec<u8> {
        value.to_le_bytes().to_vec()
    }

    fn wrapper(next: i32, records: Vec<Vec<u8>>) -> Vec<u8> {
        let records: Vec<_> = records
            .into_iter()
            .enumerate()
            .map(|(index, blob)| (index as u32 + 1, blob))
            .collect();
        // The shipped wrapper carries no magic: {10 next id, 1 -> records}.
        build_chunk_from_elements(
            false,
            &[
                (10, number(next)),
                (1, build_chunk_from_elements(false, &records)),
            ],
        )
    }

    fn event_record(id: i32, name: &str, target: i32) -> Vec<u8> {
        record_bytes(
            EVENT_CLASS,
            &[
                (1, number(id)),
                (2, text(name)),
                (50, number(target)),
                (
                    70,
                    table(&[(20, text("[OVERLORD]SFX\\304")), (21, text("Hit"))]),
                ),
            ],
        )
    }

    fn emitter_record(id: i32, name: &str) -> Vec<u8> {
        record_bytes(
            EMITTER_CLASS,
            &[
                (1, number(id)),
                (2, text(name)),
                (52, number(3)),
                (59, number(4)),
                (58, number(0x0011_2233)),
                (50, wrapper(3, vec![event_record(1, "Spawn", 2)])),
            ],
        )
    }

    fn effect_record() -> Vec<u8> {
        record_bytes(
            EFFECT_CLASS,
            &[
                (22, 77u32.to_le_bytes().to_vec()),
                (23, vec![1]),
                (
                    1,
                    table(&[(30, wrapper(2, vec![emitter_record(2, "Starter")]))]),
                ),
            ],
        )
    }

    #[test]
    fn effect_reads_particle_types_and_events() {
        let effect = parse_effect(&effect_record(), "Fire").unwrap();
        assert_eq!(effect.name, "Fire");
        assert_eq!(effect.global_id, 77);
        assert_eq!(effect.flag, 1);
        assert_eq!(effect.next_emitter_id, 2);
        assert_eq!(effect.emitters.len(), 1);
        let emitter = &effect.emitters[0];
        assert_eq!(emitter.id, 2);
        assert_eq!(emitter.name, "Starter");
        assert_eq!(emitter.image_min(), Some(3));
        assert_eq!(
            emitter.color_min(),
            Some(Rgb {
                r: 0x33,
                g: 0x22,
                b: 0x11
            })
        );
        assert_eq!(emitter.events.len(), 1);
        let event = &emitter.events[0];
        assert_eq!(event.name, "Spawn");
        assert_eq!(event.target_emitter, Some(2));
        assert_eq!(event.sound_name, "Hit");
        assert_eq!(effect.event_count(), 1);
    }

    #[test]
    fn action_reads_its_event_list() {
        let data = record_bytes(
            ACTION_CLASS,
            &[
                (22, 9u32.to_le_bytes().to_vec()),
                (
                    40,
                    build_chunk_from_elements(
                        false,
                        &[
                            (10, number(2)),
                            (20, number(4)),
                            (21, 0.5f32.to_le_bytes().to_vec()),
                            (22, 0.25f32.to_le_bytes().to_vec()),
                            (
                                1,
                                build_chunk_from_elements(
                                    false,
                                    &[(1, event_record(1, "Hit", -1))],
                                ),
                            ),
                        ],
                    ),
                ),
            ],
        );
        let action = parse_action(&data, "Beetle Walk").unwrap();
        assert_eq!(action.global_id, 9);
        assert_eq!(action.max_simultaneous, Some(4));
        assert_eq!(action.next_delay, Some(0.5));
        assert_eq!(action.next_delay_spread, Some(0.25));
        assert_eq!(action.next_event_id, 2);
        assert_eq!(action.events.len(), 1);
        assert_eq!(action.events[0].name, "Hit");
    }

    #[test]
    fn particle_map_reads_sixteen_bytes_per_cell() {
        let mut table = b"CPT_".to_vec();
        table.push(0);
        table.extend_from_slice(
            &[
                0.0f32.to_le_bytes(),
                1.0f32.to_le_bytes(),
                2.0f32.to_le_bytes(),
                3.0f32.to_le_bytes(),
            ]
            .concat(),
        );
        let map = parse_particle_map(&table).unwrap();
        assert_eq!(map.magic, "CPT_");
        assert_eq!(map.cells.len(), 1);
        assert_eq!(map.cells[0].right, 2.0);
        assert!(parse_particle_map(&table[..10]).is_err());
    }

    #[test]
    fn shipped_effects_parse() {
        let path = treovl_base::data::test_game_root().join("Resources/FXlibrary.prp");
        let Ok(data) = std::fs::read(path) else {
            return;
        };
        // Every effect is read where the pack keeps it, so the count is the
        // namespace walk's, not the number of containers on the four byte grid.
        let effects = effects_of_pack(&data).expect("read the effect pack");
        let events: usize = effects.iter().map(|effect| effect.event_count()).sum();
        println!("{} effects, {events} events", effects.len());
        assert!(effects.len() > 600, "only {} effects", effects.len());
        assert!(events > 900, "only {events} events");
        assert!(effects.iter().all(|effect| effect.flag == 1));
        assert!(
            effects
                .iter()
                .flat_map(|effect| &effect.emitters)
                .any(|emitter| emitter.events.len() > 1),
            "no emitter with a real event list"
        );
    }

    #[test]
    fn event_lists_of_every_stored_shape_parse() {
        let event = event_record(1, "Spawn", 2);
        // The plain form, no magic in front of the wrapper.
        let plain = emitter_record(2, "Starter");
        assert_eq!(
            parse_emitter(record(&plain).unwrap()).unwrap().events.len(),
            1
        );
        // The empty form: a one entry list holding a zero byte.
        let empty = record_bytes(EMITTER_CLASS, &[(1, number(2)), (50, vec![1, 1, 0, 0])]);
        assert!(
            parse_emitter(record(&empty).unwrap())
                .unwrap()
                .events
                .is_empty()
        );
        // A single event stored inside the one entry wrapper the magic bytes
        // look like.
        let single = record_bytes(
            EMITTER_CLASS,
            &[
                (1, number(2)),
                (50, {
                    let mut payload = vec![1, 1, 0, 1, 0, 0];
                    payload.extend_from_slice(&event);
                    payload
                }),
            ],
        );
        let parsed = parse_emitter(record(&single).unwrap()).unwrap();
        assert_eq!(parsed.events.len(), 1);
        assert_eq!(parsed.events[0].name, "Spawn");
        // A list of events with no `{10 next id, 1 -> records}` table: the
        // wrapper's single entry holds the event list itself.
        let bare = record_bytes(
            EMITTER_CLASS,
            &[
                (1, number(2)),
                (50, {
                    let mut payload = vec![1, 1, 0, 0x80, 1, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0];
                    payload.extend_from_slice(&event);
                    payload
                }),
            ],
        );
        let parsed = parse_emitter(record(&bare).unwrap()).unwrap();
        assert_eq!(parsed.events.len(), 1);
        assert_eq!(parsed.events[0].name, "Spawn");
    }

    #[test]
    fn priority_links_read_the_behaviour_field() {
        let behaviour = record_bytes(
            0x0040_003D,
            &[(20, text("Chase")), (32, table(&[(20, number(4))]))],
        );
        let template = record_bytes(
            0x0070_0028,
            &[(112, table(&[(20, table(&[(1, behaviour)]))]))],
        );
        let links = priority_links_of(&template);
        assert_eq!(links.len(), 1);
        assert_eq!(links[0].set_id, 4);
        assert_eq!(links[0].behaviour_name, "Chase");
    }

    #[test]
    fn shipped_packs_load_effects_actions_and_slots() {
        use crate::engine::assets::logic::text_tables::pack_items;
        let root = treovl_base::data::test_game_root();
        let Ok(fx) = std::fs::read(root.join("Resources/FXlibrary.prp")) else {
            return;
        };
        let effects = effects_of_pack(&fx).expect("read the effect pack");
        println!("{} effects in the pack", effects.len());
        assert!(effects.len() > 130, "only {} effects", effects.len());
        assert!(effects.iter().all(|effect| effect.flag == 1));
        assert!(
            effects
                .iter()
                .flat_map(|effect| &effect.emitters)
                .any(|emitter| !emitter.name.is_empty())
        );

        let Ok(system) = std::fs::read(root.join("Resources/System.psp")) else {
            return;
        };
        let actions = actions_of_pack(&system).expect("read the action pack");
        println!("{} actions in the pack", actions.len());
        assert!(!actions.is_empty());

        let items = pack_items(&system).expect("pack items");
        let slots = items
            .iter()
            .find(|(id, _)| *id == 78)
            .map(|(_, payload)| parse_action_slots(payload).expect("parse item 78"))
            .expect("item 78");
        println!("{} slots, version {}", slots.entries.len(), slots.version);
        assert!(!slots.entries.is_empty());
        assert!(slots.entries.iter().any(|slot| !slot.name.is_empty()));
    }

    #[test]
    fn effect_stubs_and_inactive_records_are_listed_not_dropped() {
        let stub = record_bytes(
            EFFECT_CLASS,
            &[
                (22, 5u32.to_le_bytes().to_vec()),
                (23, vec![1]),
                (1, table(&[(30, wrapper(2, vec![]))])),
            ],
        );
        let inactive = record_bytes(
            EFFECT_CLASS,
            &[
                (22, 6u32.to_le_bytes().to_vec()),
                (23, vec![0]),
                (
                    1,
                    table(&[(30, wrapper(2, vec![emitter_record(2, "Starter")]))]),
                ),
            ],
        );
        let parsed = parse_effect(&stub, "Hold").unwrap();
        assert!(parsed.emitters.is_empty());
        assert_eq!(parsed.flag, 1);
        let parsed = parse_effect(&inactive, "Old").unwrap();
        assert_eq!(parsed.flag, 0);
        assert_eq!(parsed.emitters.len(), 1);
        // The walk drops only what does not parse.
        let broken = record_bytes(EFFECT_CLASS, &[(22, 7u32.to_le_bytes().to_vec())]);
        assert!(parse_effect(&broken, "Broken").is_err());
    }

    #[test]
    fn effect_refuses_another_class() {
        let data = record_bytes(EVENT_CLASS, &[(1, number(1))]);
        assert!(parse_effect(&data, "").is_err());
    }
    #[test]
    #[ignore = "requires the shipped game packs"]
    fn shipped_effect_records_rebuild_byte_exact() {
        let root = treovl_base::data::test_game_root().join("Resources");
        let mut packs = 0;
        let mut records_checked = 0;
        for entry in std::fs::read_dir(&root).unwrap().flatten() {
            let path = entry.path();
            let extension = path
                .extension()
                .and_then(|ext| ext.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if extension != "prp" && extension != "psp" {
                continue;
            }
            let data = std::fs::read(&path).unwrap();
            for stored in records_of_pack(&data).unwrap() {
                // Only the classes this module edits: other record families
                // use container tables the generic parser reads lossily.
                if stored.class != EFFECT_CLASS && stored.class != ACTION_CLASS {
                    continue;
                }
                assert_eq!(
                    rebuild_record(&stored.blob).unwrap(),
                    stored.blob,
                    "{} {:08X} {}",
                    path.display(),
                    stored.class,
                    stored.name
                );
                records_checked += 1;
            }
            packs += 1;
        }
        println!("records rebuilt byte-exact: {records_checked} in {packs} packs");
        assert!(records_checked > 0);
    }

    #[test]
    #[ignore = "requires FXlibrary.prp from the shipped game"]
    fn effect_rename_roundtrip() {
        let path = treovl_base::data::test_game_root()
            .join("Resources")
            .join("FXlibrary.prp");
        let data = std::fs::read(&path).unwrap();
        let effects = effects_of_pack(&data).unwrap();
        let effect = effects.first().unwrap();
        let original = record_of_pack(&data, EFFECT_CLASS, effect.global_id).unwrap();
        let renamed = set_record_name(&original, "Renamed Effect").unwrap();
        let edited =
            replace_record_in_pack(&data, EFFECT_CLASS, effect.global_id, &renamed).unwrap();
        let reparsed = effects_of_pack(&edited).unwrap();
        assert_eq!(reparsed.len(), effects.len());
        assert_eq!(reparsed[0].name, "Renamed Effect");
        assert_eq!(reparsed[0].emitters.len(), effect.emitters.len());
        // Nothing else moved: putting the original record back gives the
        // source file byte for byte.
        let restored =
            replace_record_in_pack(&edited, EFFECT_CLASS, effect.global_id, &original).unwrap();
        assert_eq!(restored, data);
    }
    #[test]
    fn emitter_and_event_fields_are_editable() {
        let record = effect_record();
        let edited = set_emitter_field(&record, 2, 52, Some(&number(9))).unwrap();
        assert_eq!(
            parse_effect(&edited, "E").unwrap().emitters[0].image_min(),
            Some(9)
        );
        let edited = set_event_field(&record, 2, 1, 2, Some(&text("Boom"))).unwrap();
        assert_eq!(
            parse_effect(&edited, "E").unwrap().emitters[0].events[0].name,
            "Boom"
        );
        assert!(set_event_field(&record, 2, 7, 2, Some(&text("X"))).is_err());
    }

    #[test]
    fn emitters_and_events_can_be_copied_and_removed() {
        let record = effect_record();
        let copied = duplicate_emitter(&record, 2).unwrap();
        let effect = parse_effect(&copied, "E").unwrap();
        assert_eq!(effect.emitters.len(), 2);
        assert_eq!(effect.emitters[1].id, 3);
        let removed = remove_emitter(&copied, 3).unwrap();
        assert_eq!(parse_effect(&removed, "E").unwrap().emitters.len(), 1);
        assert!(remove_emitter(&record, 9).is_err());
        let copied_event = duplicate_event(&record, 2, 1).unwrap();
        let effect = parse_effect(&copied_event, "E").unwrap();
        assert_eq!(effect.emitters[0].events.len(), 2);
        assert_eq!(effect.emitters[0].events[1].id, 2);
        let removed = remove_event(&copied_event, 2, 2).unwrap();
        assert_eq!(
            parse_effect(&removed, "E").unwrap().emitters[0]
                .events
                .len(),
            1
        );
    }

    #[test]
    #[ignore = "requires FXlibrary.prp from the shipped game"]
    fn shipped_effects_rebuild_nested_byte_exact() {
        let path = treovl_base::data::test_game_root()
            .join("Resources")
            .join("FXlibrary.prp");
        let data = std::fs::read(&path).unwrap();
        let mut checked = 0;
        for stored in records_of_pack(&data).unwrap() {
            if stored.class != EFFECT_CLASS {
                continue;
            }
            assert_eq!(
                rebuild_nested(&stored.blob).unwrap(),
                stored.blob,
                "nested rebuild {}",
                stored.name
            );
            checked += 1;
        }
        println!("effects rebuilt through nested lists: {checked}");
        assert!(checked > 0);
    }
}
