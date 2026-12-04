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

/// Field ids for a palette row.
pub mod row_field {
    pub const NAME: u32 = 20;
    pub const COVER_A: u32 = 21;
    pub const PER_SQUARE_METER: u32 = 22;
    pub const PROBABILITY: u32 = 23;
    pub const COVER_B: u32 = 24;
    pub const TILE: u32 = 25;
    pub const FOOTSTEP: u32 = 26;
}

/// A cover piece entry.
#[derive(Debug, Clone, Default)]
pub struct TerrainCoverItem {
    pub mesh: TextureRef,
    pub label: String,
    pub weight: f32,
    pub fade_start: f32,
    pub color_variation: u32,
    pub fade_end: f32,
    pub size_min: f32,
    pub size_max: f32,
}

/// A palette row entry.
#[derive(Debug, Clone, Default)]
pub struct TerrainPaletteEntry {
    pub name: String,
    pub tile: u8,
    pub has_cover: bool,
    pub cover: Vec<TerrainCoverItem>,
    pub cover_per_square_meter: u8,
    pub cover_probability: u8,
    pub footstep_type: i32,
}

/// A terrain texture set (atlas/side/palette/soil/minimap refs).
#[derive(Debug, Clone, Default)]
pub struct TextureSet {
    pub atlas_colour: TextureRef,
    pub atlas_normal: TextureRef,
    pub side: Vec<TextureRef>, // 42..53
    pub soil: TextureRef,
    pub minimap: TextureRef,
    pub palette: Vec<TerrainPaletteEntry>,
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
                ts.palette = parse_palette(data);
            }
            _ => {}
        }
    }
    ts
}

use crate::engine::assets::{parse_typed_container};

fn read_f32_le(bytes: &[u8], off: usize) -> f32 {
    if off + 4 > bytes.len() {
        return 0.0;
    }
    f32::from_le_bytes([bytes[off], bytes[off + 1], bytes[off + 2], bytes[off + 3]])
}

fn string_field(data: &[u8]) -> String {
    String::from_utf8_lossy(data).trim_matches('\0').to_string()
}

fn parse_cover(data: &[u8]) -> Vec<TerrainCoverItem> {
    let mut out = Vec::new();
    // data is a wrapped list: outer container with a list at id 1
    let Ok((_, outer_fields)) = parse_typed_container(data) else {
        return out;
    };
    // find first field whose data parses as a list of records
    for (_, of) in &outer_fields {
        let Ok((_, rows)) = parse_typed_container(of) else {
            continue;
        };
        for (_, row_data) in &rows {
            let Ok((_, rfields)) = parse_typed_container(row_data) else {
                continue;
            };
            // check flag? skip flag check (unknown)
            let mut item = TerrainCoverItem::default();
            for (id, d) in &rfields {
                match *id {
                    cover_field::MESH => item.mesh = texture_ref_of(d),
                    cover_field::LABEL => item.label = string_field(d),
                    cover_field::WEIGHT => item.weight = read_f32_le(d, 0),
                    cover_field::FADE_START => item.fade_start = read_f32_le(d, 0),
                    cover_field::COLOR_VARIATION => {
                        if d.len() >= 4 {
                            item.color_variation = u32::from_le_bytes([d[0], d[1], d[2], d[3]]);
                        }
                    }
                    cover_field::FADE_END => item.fade_end = read_f32_le(d, 0),
                    cover_field::SIZE_MIN => item.size_min = read_f32_le(d, 0),
                    cover_field::SIZE_MAX => item.size_max = read_f32_le(d, 0),
                    _ => {}
                }
            }
            out.push(item);
        }
        break;
    }
    out
}

pub fn parse_palette(data: &[u8]) -> Vec<TerrainPaletteEntry> {
    let mut out = Vec::new();
    let Ok((_, outer_fields)) = parse_typed_container(data) else {
        return out;
    };
    for (_, of) in &outer_fields {
        let Ok((_, rows)) = parse_typed_container(of) else {
            continue;
        };
        for (_, row_data) in &rows {
            let Ok((_, rfields)) = parse_typed_container(row_data) else {
                continue;
            };
            let mut entry = TerrainPaletteEntry::default();
            for (id, d) in &rfields {
                match *id {
                    row_field::NAME => entry.name = string_field(d),
                    row_field::TILE => {
                        if !d.is_empty() {
                            entry.tile = d[0] & 0x0F;
                        }
                    }
                    row_field::COVER_A | row_field::COVER_B => {
                        if d.len() > 4 {
                            entry.has_cover = true;
                            if entry.cover.is_empty() {
                                entry.cover = parse_cover(d);
                            }
                        }
                    }
                    row_field::PER_SQUARE_METER => {
                        if !d.is_empty() {
                            entry.cover_per_square_meter = d[0];
                        }
                    }
                    row_field::PROBABILITY => {
                        if !d.is_empty() {
                            entry.cover_probability = d[0];
                        }
                    }
                    row_field::FOOTSTEP if d.len() >= 4 => {
                        entry.footstep_type =
                            i32::from_le_bytes([d[0], d[1], d[2], d[3]]);
                    }
                    _ => {}
                }
            }
            out.push(entry);
        }
        break;
    }
    out
}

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
