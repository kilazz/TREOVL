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
                            build_chunk_from_elements(false, &[(1, event_record(1, "Hit", -1))]),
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
    let edited = replace_record_in_pack(&data, EFFECT_CLASS, effect.global_id, &renamed).unwrap();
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
