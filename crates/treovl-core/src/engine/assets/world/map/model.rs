//! Minimal map/entity model scaffold for TowerHeart environment influencers and
//! zones. Only the fields needed by environment zones are provided; this is the
//! first step toward a full Map model in TREOVL.

use crate::engine::math::Vector3;

#[derive(Debug, Clone, Default)]
pub struct ScriptEntry {
    pub name: String,
    pub bytecode: Vec<u8>,
}

#[derive(Debug, Clone, Default)]
pub struct Entity {
    pub id: u32,
    pub template_id: u32,
    pub script_name: String,
    pub display_name: String,
    pub destructible_prop: bool,
    pub position: Vector3,
    pub has_zone_range: bool,
    pub zone_start: f32,
    pub zone_end: f32,
}

#[derive(Debug, Clone, Default)]
pub struct EntityGroup {
    pub entities: Vec<Entity>,
}

#[derive(Debug, Clone, Default)]
pub struct Map {
    pub groups: Vec<EntityGroup>,
    pub scripts: Vec<ScriptEntry>,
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn highest_id() {
        let mut m = Map::default();
        m.groups.push(EntityGroup {
            entities: vec![Entity { id: 5, ..Default::default() }],
        });
        assert_eq!(m.highest_entity_id(), 5);
    }
}
