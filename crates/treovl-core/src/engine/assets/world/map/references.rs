//! Map reference helpers ported from TowerHeart
//! (`src/formats/map/src/references.cpp`).

use crate::engine::assets::logic::lua::model::parse_lua_chunk;
use crate::engine::assets::logic::lua::script_index::chunk_names;
use crate::engine::assets::world::map::cutscenes::CutsceneBody;
use crate::engine::assets::world::map::model::{Entity, Map};
use crate::engine::assets::world::map::script_index::MapScriptIndex;

/// Highest id among a list of entity ids (0 when empty).
pub fn highest_entity_id(ids: &[u32]) -> u32 {
    ids.iter().copied().max().unwrap_or(0)
}

/// "entity 33554700 (SPAWN_1)": the id and the name the scripts use, or the
/// display name of a logic entity.
pub fn entity_label(entity: &Entity) -> String {
    let name = if !entity.script_name.is_empty() {
        &entity.script_name
    } else {
        &entity.display_name
    };
    if name.is_empty() {
        format!("entity {}", entity.id)
    } else {
        format!("entity {} ({})", entity.id, name)
    }
}

/// The names an entity answers to.
pub fn names_of(entity: &Entity) -> Vec<String> {
    let mut out = Vec::new();
    for name in [&entity.script_name, &entity.display_name] {
        if !name.is_empty() && !out.iter().any(|n: &String| n.eq_ignore_ascii_case(name)) {
            out.push(name.clone());
        }
    }
    out
}

/// Whether `names` contains `text` (case-insensitive).
pub fn names_one(names: &[String], text: &str) -> bool {
    !text.is_empty() && names.iter().any(|n| n.eq_ignore_ascii_case(text))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReferenceKind {
    Target,
    Link,
    Member,
    Script,
    MapChunk,
    CutsceneEvent,
    CutsceneScript,
    CutsceneBody,
}

pub fn reference_kind_name(kind: ReferenceKind) -> &'static str {
    match kind {
        ReferenceKind::Target => "Target",
        ReferenceKind::Link => "Link",
        ReferenceKind::Member => "Member",
        ReferenceKind::Script => "Script",
        ReferenceKind::MapChunk => "MapChunk",
        ReferenceKind::CutsceneEvent => "CutsceneEvent",
        ReferenceKind::CutsceneScript => "CutsceneScript",
        ReferenceKind::CutsceneBody => "CutsceneBody",
    }
}

/// Whether the string constants of a Lua chunk mention one of `names`.
fn bytecode_mentions(bytecode: &[u8], names: &[String]) -> bool {
    if bytecode.is_empty() {
        return false;
    }
    let Ok(chunk) = parse_lua_chunk(bytecode) else {
        return false;
    };
    chunk_names(&chunk.main)
        .strings
        .iter()
        .any(|value| names_one(names, value))
}

/// Whether a script source mentions one of `names` as a whole token.
fn source_mentions(source: &str, names: &[String]) -> bool {
    source
        .split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .any(|token| names_one(names, token))
}

#[derive(Debug, Clone)]
pub struct EntityReference {
    pub kind: ReferenceKind,
    pub from_entity: u32,
    pub what: String,
}

fn entity_with_id(map: &Map, id: u32) -> Option<Entity> {
    for group in &map.groups {
        for e in &group.entities {
            if e.id == id {
                return Some(e.clone());
            }
        }
    }
    None
}

fn label(e: &Entity) -> String {
    let name = if !e.script_name.is_empty() {
        &e.script_name
    } else {
        &e.display_name
    };
    if name.is_empty() {
        format!("entity {}", e.id)
    } else {
        format!("entity {} ({})", e.id, name)
    }
}

/// Whether the map carries `id` at all: an entity with this id exists.
///
/// TowerHeart also checks spawn-group, camera, cutscene and script ids; the
/// minimal TREOVL model only stores entities and named scripts, so those
/// record kinds have no id to compare yet.
pub fn carries_id(map: &Map, id: u32) -> bool {
    entity_with_id(map, id).is_some()
}

/// Cutscene references to `id`: body centre, event actor and script source.
pub fn cutscene_references_to(
    id: u32,
    target_names: &[String],
    bodies: &[CutsceneBody],
) -> Vec<EntityReference> {
    let mut out = Vec::new();
    for body in bodies {
        if names_one(target_names, &body.center_entity) {
            out.push(EntityReference {
                kind: ReferenceKind::CutsceneBody,
                from_entity: id,
                what: format!(
                    "body {} centre (field 48)",
                    if body.name.is_empty() {
                        body.id.to_string()
                    } else {
                        body.name.clone()
                    }
                ),
            });
        }
        for track in &body.tracks {
            for event in &track.events {
                if let Some(script) = &event.script {
                    if bytecode_mentions(&script.bytecode, target_names)
                        || source_mentions(&script.source, target_names)
                    {
                        out.push(EntityReference {
                            kind: ReferenceKind::CutsceneScript,
                            from_entity: id,
                            what: format!("script event {} of body {}", event.name, body.name),
                        });
                    }
                    continue;
                }
                if names_one(target_names, &event.actor) {
                    out.push(EntityReference {
                        kind: ReferenceKind::CutsceneEvent,
                        from_entity: id,
                        what: format!(
                            "event {} of body {} (actor)",
                            if event.name.is_empty() {
                                "?".to_string()
                            } else {
                                event.name.clone()
                            },
                            body.name
                        ),
                    });
                }
            }
        }
    }
    out
}

pub fn references_to(map: &Map, index: &MapScriptIndex, id: u32) -> Vec<EntityReference> {
    references_to_in(map, index, id, &[])
}

/// Like [`references_to`], also scanning cutscene bodies for event, script and
/// body-centre references.
pub fn references_to_in(
    map: &Map,
    index: &MapScriptIndex,
    id: u32,
    bodies: &[CutsceneBody],
) -> Vec<EntityReference> {
    let mut out = Vec::new();
    let Some(target) = entity_with_id(map, id) else {
        return out;
    };
    let target_names = names_of(&target);
    // by-id references
    for group in &map.groups {
        for e in &group.entities {
            if e.id == id {
                continue;
            }
            if e.target == id {
                out.push(EntityReference {
                    kind: ReferenceKind::Target,
                    from_entity: e.id,
                    what: format!("field 42 of {}", label(e)),
                });
            }
            if e.link == id {
                out.push(EntityReference {
                    kind: ReferenceKind::Link,
                    from_entity: e.id,
                    what: format!("field 70 of {}", label(e)),
                });
            }
            let times = e.members.iter().filter(|m| **m == id).count();
            if times > 0 {
                out.push(EntityReference {
                    kind: ReferenceKind::Member,
                    from_entity: e.id,
                    what: format!(
                        "field 61 of {}{}",
                        label(e),
                        if times > 1 {
                            format!(", {times} times")
                        } else {
                            String::new()
                        }
                    ),
                });
            }
        }
    }
    // script names
    for (i, script) in map.scripts.iter().enumerate() {
        for m in index.mentions(i) {
            if m.entities.contains(&id) {
                out.push(EntityReference {
                    kind: ReferenceKind::Script,
                    from_entity: 0,
                    what: format!("script {} (item 25)", script.name),
                });
                break;
            }
        }
    }
    // map chunks
    for chunk in &map.map_chunks {
        if names_one(&target_names, chunk) {
            out.push(EntityReference {
                kind: ReferenceKind::MapChunk,
                from_entity: 0,
                what: format!("chunk {} (item 33/36/127)", chunk),
            });
        }
    }
    out.extend(cutscene_references_to(id, &target_names, bodies));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::assets::world::map::model::{Entity, EntityGroup, Map};

    #[test]
    fn highest() {
        assert_eq!(highest_entity_id(&[]), 0);
        assert_eq!(highest_entity_id(&[3, 7, 1]), 7);
    }

    #[test]
    fn references_to_by_id() {
        let mut map = Map::default();
        let e1 = Entity {
            id: 1,
            target: 2,
            link: 2,
            ..Default::default()
        };
        let e2 = Entity {
            id: 2,
            link: 3,
            ..Default::default()
        };
        let e3 = Entity {
            id: 3,
            members: vec![2],
            ..Default::default()
        };
        map.groups.push(EntityGroup {
            name: String::new(),
            entities: vec![e1, e2, e3],
        });
        let index = MapScriptIndex::build(&map);
        let refs = references_to(&map, &index, 2);
        assert!(refs.iter().any(|r| r.kind == ReferenceKind::Target));
        assert!(refs.iter().any(|r| r.kind == ReferenceKind::Link));
        assert!(refs.iter().any(|r| r.kind == ReferenceKind::Member));
    }

    #[test]
    fn carries_id_basic() {
        let mut map = Map::default();
        let e = Entity {
            id: 7,
            ..Default::default()
        };
        map.groups.push(EntityGroup {
            name: String::new(),
            entities: vec![e],
        });
        assert!(carries_id(&map, 7));
        assert!(!carries_id(&map, 99));
    }
    #[test]
    fn self_references_are_skipped() {
        let mut map = Map::default();
        let e = Entity {
            id: 5,
            target: 5,
            link: 5,
            members: vec![5],
            ..Default::default()
        };
        map.groups.push(EntityGroup {
            name: String::new(),
            entities: vec![e],
        });
        let index = MapScriptIndex::build(&map);
        assert!(references_to(&map, &index, 5).is_empty());
    }

    #[test]
    fn references_to_cutscene_event_script_and_body() {
        use crate::engine::assets::world::map::cutscenes::{
            CutsceneBody, CutsceneEvent, CutsceneScript, CutsceneTrack,
        };
        let mut map = Map::default();
        let e = Entity {
            id: 9,
            script_name: "CHEST".to_string(),
            ..Default::default()
        };
        map.groups.push(EntityGroup {
            name: String::new(),
            entities: vec![e],
        });
        let index = MapScriptIndex::build(&map);
        let body = CutsceneBody {
            id: 4,
            name: "CS_TEST".into(),
            center_entity: "chest".into(),
            tracks: vec![CutsceneTrack {
                events: vec![
                    CutsceneEvent {
                        actor: "CHEST".into(),
                        name: "Face".into(),
                        ..Default::default()
                    },
                    CutsceneEvent {
                        name: "Script".into(),
                        script: Some(CutsceneScript {
                            source: "local x = CHEST; chest_2 = 1".into(),
                            bytecode: Vec::new(),
                        }),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            }],
            ..Default::default()
        };
        let refs = references_to_in(&map, &index, 9, &[body]);
        assert!(refs.iter().any(|r| r.kind == ReferenceKind::CutsceneBody));
        assert!(refs.iter().any(|r| r.kind == ReferenceKind::CutsceneEvent));
        assert!(refs.iter().any(|r| r.kind == ReferenceKind::CutsceneScript));
        assert_eq!(
            refs.iter()
                .filter(|r| r.kind == ReferenceKind::CutsceneScript)
                .count(),
            1,
            "chest_2 is a different token"
        );
    }

    #[test]
    fn references_to_map_chunk() {
        let mut map = Map::default();
        let e = Entity {
            id: 9,
            script_name: "CHEST".to_string(),
            ..Default::default()
        };
        map.groups.push(EntityGroup {
            name: String::new(),
            entities: vec![e],
        });
        map.map_chunks = vec!["chest".to_string()];
        let index = MapScriptIndex::build(&map);
        let refs = references_to(&map, &index, 9);
        assert!(refs.iter().any(|r| r.kind == ReferenceKind::MapChunk));
    }
}
