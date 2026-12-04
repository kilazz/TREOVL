//! Map texture set scaffold ported from TowerHeart
//! (`src/formats/map/src/texture_set.cpp`). Provides data structures, field ids
//! and a small helper; full parsing of wrapped lists/palette/covers requires
//! TowerHeart's container API and is left for later.

/// A chunk + file name reference used by texture sets.
#[derive(Debug, Clone, Default)]
pub struct TextureRef {
    pub chunk: String,
    pub name: String,
}

/// Field ids for texture sets (TowerHeart setField).
pub mod set_field {
    pub const ATLAS_COLOUR: u32 = 40;
    pub const ATLAS_NORMAL: u32 = 41;
    pub const SIDE_FIRST: u32 = 42; // 42..53
    pub const PALETTE: u32 = 54;
    pub const SOIL: u32 = 61;
    pub const MINIMAP: u32 = 62;
}

/// Field ids for a cover row.
pub mod cover_field {
    pub const MESH: u32 = 30;
    pub const LABEL: u32 = 31;
    pub const WEIGHT: u32 = 32;
    pub const FADE_START: u32 = 33;
    pub const COLOR_VARIATION: u32 = 35;
    pub const FADE_END: u32 = 36;
    pub const SIZE_MIN: u32 = 37;
    pub const SIZE_MAX: u32 = 38;
}

/// A terrain texture set (atlas/side/palette/soil/minimap refs).
#[derive(Debug, Clone, Default)]
pub struct TextureSet {
    pub atlas_colour: TextureRef,
    pub atlas_normal: TextureRef,
    pub side: Vec<TextureRef>, // 42..53
    pub soil: TextureRef,
    pub minimap: TextureRef,
    /// Palette rows (field 54), parsed as raw (class, fields) pairs count.
    pub palette_row_count: usize,
}

/// Parse a TextureSet from a list of (field_id, data) pairs.
pub fn parse_texture_set(fields: &[(u32, Vec<u8>)]) -> TextureSet {
    let mut ts = TextureSet::default();
    for (id, data) in fields {
        match *id {
            set_field::ATLAS_COLOUR => ts.atlas_colour = texture_ref_of(data),
            set_field::ATLAS_NORMAL => ts.atlas_normal = texture_ref_of(data),
            x if (set_field::SIDE_FIRST..=set_field::SIDE_FIRST + 11).contains(&x) => {
                ts.side.push(texture_ref_of(data));
            }
            set_field::SOIL => ts.soil = texture_ref_of(data),
            set_field::MINIMAP => ts.minimap = texture_ref_of(data),
            set_field::PALETTE => {
                // Count wrapped rows: each row is a typed container; approximate
                // by counting top-level typed containers parseable.
                if let Ok((_, rows)) = parse_typed_container(data) {
                    ts.palette_row_count = rows.len();
                }
            }
            _ => {}
        }
    }
    ts
}

use crate::engine::assets::{parse_typed_container};

/// Read a TextureRef from a field whose data is a typed container with fields
/// 20 (chunk) and 21 (name) (TowerHeart refOf).
pub fn texture_ref_of(field_data: &[u8]) -> TextureRef {
    let mut r = TextureRef::default();
    if let Ok((_, fields)) = parse_typed_container(field_data) {
        for (id, data) in &fields {
            if *id == 20 {
                r.chunk = String::from_utf8_lossy(data).trim_matches('\0').to_string();
            } else if *id == 21 {
                r.name = String::from_utf8_lossy(data).trim_matches('\0').to_string();
            }
        }
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texture_ref_default() {
        let r = TextureRef::default();
        assert!(r.chunk.is_empty());
    }
}
