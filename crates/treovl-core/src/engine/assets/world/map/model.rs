//! Minimal map/entity model scaffold for TowerHeart environment influencers and
//! zones. Only the fields needed by environment zones are provided; this is the
//! first step toward a full Map model in TREOVL.

use crate::engine::math::{Vector3, Vector4};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EntityScriptHook {
    pub slot: u32,
    pub script_id: u32,
    pub field: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum EntityFamily {
    #[default]
    Logic = 0,
    Item = 32,
    LightOrZone = 33,
    DestructibleProp = 48,
    Spawner = 64,
    Object = 70,
    Structure = 80,
}

impl EntityFamily {
    pub fn from_u8(v: u8) -> Self {
        match v {
            32 => Self::Item,
            33 => Self::LightOrZone,
            48 => Self::DestructibleProp,
            64 => Self::Spawner,
            70 => Self::Object,
            80 => Self::Structure,
            _ => Self::Logic,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ScriptEntry {
    pub name: String,
    pub bytecode: Vec<u8>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Entity {
    pub id: u32,
    pub template_id: u32,
    pub script_name: String,
    pub display_name: String,
    /// OMP field 11: `(dependency index, object index)` of the template.
    pub template_ref: Option<(u32, u32)>,
    pub destructible_prop: bool,
    pub family: u8,
    pub target: u32,
    pub link: u32,
    pub members: Vec<u32>,
    pub position: Vector3,
    /// Field 21 quaternion (x, y, z, w) when the record carries one.
    #[serde(default)]
    pub rotation: Option<Vector4>,
    pub has_zone_range: bool,
    pub zone_start: f32,
    pub zone_end: f32,
}

impl Entity {
    pub fn family(&self) -> EntityFamily {
        EntityFamily::from_u8(self.family)
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EntityGroup {
    /// Object group (layer) name of the map, "BASE" for the static level.
    pub name: String,
    pub entities: Vec<Entity>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Map {
    pub groups: Vec<EntityGroup>,
    pub scripts: Vec<ScriptEntry>,
    pub map_chunks: Vec<String>,
}

impl Map {
    pub fn highest_entity_id(&self) -> u32 {
        self.groups
            .iter()
            .flat_map(|g| g.entities.iter())
            .map(|e| e.id)
            .max()
            .unwrap_or(0)
    }

    pub fn entities(&self) -> impl Iterator<Item = &Entity> {
        self.groups.iter().flat_map(|g| g.entities.iter())
    }

    pub fn entities_mut(&mut self) -> impl Iterator<Item = &mut Entity> {
        self.groups.iter_mut().flat_map(|g| g.entities.iter_mut())
    }

    pub fn entity(&self, id: u32) -> Option<&Entity> {
        self.entities().find(|e| e.id == id)
    }

    pub fn entity_mut(&mut self, id: u32) -> Option<&mut Entity> {
        self.entities_mut().find(|e| e.id == id)
    }

    /// Moves the entity and returns whether it was found.
    pub fn move_entity(&mut self, id: u32, position: Vector3) -> bool {
        match self.entity_mut(id) {
            Some(e) => {
                e.position = position;
                true
            }
            None => false,
        }
    }

    /// Renames the editor-visible name and the script name.
    pub fn rename_entity(&mut self, id: u32, name: &str) -> bool {
        match self.entity_mut(id) {
            Some(e) => {
                e.display_name = name.to_owned();
                e.script_name = name.to_owned();
                true
            }
            None => false,
        }
    }

    pub fn remove_entity(&mut self, id: u32) -> Option<Entity> {
        for g in &mut self.groups {
            if let Some(pos) = g.entities.iter().position(|e| e.id == id) {
                return Some(g.entities.remove(pos));
            }
        }
        None
    }

    /// Adds the entity, assigning the next free id when `id` is zero.
    pub fn insert_entity(&mut self, mut entity: Entity) -> u32 {
        if entity.id == 0 {
            entity.id = self.highest_entity_id() + 1;
        }
        let id = entity.id;
        if let Some(g) = self.groups.first_mut() {
            g.entities.push(entity);
        } else {
            self.groups.push(EntityGroup {
                name: String::new(),
                entities: vec![entity],
            });
        }
        id
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_map() -> Map {
        let mut m = Map::default();
        m.groups.push(EntityGroup {
            name: String::new(),
            entities: vec![
                Entity {
                    id: 1,
                    display_name: "a".into(),
                    ..Default::default()
                },
                Entity {
                    id: 2,
                    display_name: "b".into(),
                    ..Default::default()
                },
            ],
        });
        m
    }

    #[test]
    fn moves_and_renames_entities() {
        let mut m = sample_map();
        let p = Vector3 {
            x: 1.0,
            y: 2.0,
            z: 3.0,
        };
        assert!(m.move_entity(2, p));
        assert_eq!(m.entity(2).unwrap().position, p);
        assert!(m.rename_entity(1, "renamed"));
        assert_eq!(m.entity(1).unwrap().display_name, "renamed");
        assert_eq!(m.entity(1).unwrap().script_name, "renamed");
        assert!(!m.move_entity(99, p));
    }

    #[test]
    fn inserts_and_removes_entities() {
        let mut m = sample_map();
        let id = m.insert_entity(Entity::default());
        assert_eq!(id, 3);
        assert_eq!(m.entity(id).unwrap().id, 3);
        assert_eq!(m.remove_entity(1).unwrap().id, 1);
        assert!(m.entity(1).is_none());
        assert!(m.remove_entity(1).is_none());
    }

    #[test]
    fn highest_id() {
        let mut m = Map::default();
        m.groups.push(EntityGroup {
            name: String::new(),
            entities: vec![Entity {
                id: 5,
                ..Default::default()
            }],
        });
        assert_eq!(m.highest_entity_id(), 5);
    }
}
