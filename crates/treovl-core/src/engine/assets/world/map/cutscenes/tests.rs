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
