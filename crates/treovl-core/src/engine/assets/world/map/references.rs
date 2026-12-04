//! Minimal map reference helpers ported from TowerHeart
//! (`src/formats/map/src/references.cpp`). Only the self-contained pieces
//! that do not require TowerHeart's full Map/Entity model are provided.

/// Highest id among a list of entity ids (0 when empty).
pub fn highest_entity_id(ids: &[u32]) -> u32 {
    ids.iter().copied().max().unwrap_or(0)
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
