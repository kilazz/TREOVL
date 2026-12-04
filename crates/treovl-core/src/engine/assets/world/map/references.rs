//! Map reference helpers ported from TowerHeart
//! (`src/formats/map/src/references.cpp`).

use crate::engine::assets::world::map::model::Entity;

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn highest() {
        assert_eq!(highest_entity_id(&[]), 0);
        assert_eq!(highest_entity_id(&[3, 7, 1]), 7);
    }
}
