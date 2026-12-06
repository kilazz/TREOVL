//! Map environment preset scaffold ported from TowerHeart
//! (`src/formats/map/src/environment.cpp`). Only the data structure and field
//! ids are provided here; full parsing requires TowerHeart's container List
//! API, which TREOVL does not mirror. This is the first step toward making
//! TREOVL a full map editor.

/// Field ids used by environment preset records (TowerHeart envField).
pub mod env_field {
    pub const GLOBAL_ID: u32 = 22;
    pub const RANGE_START: u32 = 3020;
    pub const RANGE_END: u32 = 3021;
    pub const FOG_COLOUR: u32 = 3022;
    pub const FOG_START: u32 = 3023;
    pub const FOG_END: u32 = 3024;
    pub const AMBIENT: u32 = 3025;
    pub const LIGHT0_COLOUR: u32 = 3026;
    pub const LIGHT0_DIR: u32 = 3027; // x, y, z
    pub const LIGHT1_COLOUR: u32 = 3030;
    pub const LIGHT1_DIR: u32 = 3031;
    pub const SUN_COLOUR: u32 = 3038;
    pub const GLARE_ADDITIVE: u32 = 3039;
    pub const AVATAR_LIGHT_COLOUR: u32 = 3042;
    pub const SKY: u32 = 3050;
    pub const WATER_COLOUR: u32 = 3057;
    pub const WATER_ALPHA: u32 = 3058;
    pub const WAVE_SCALE_A: u32 = 3059;
    pub const WAVE_SCALE_B: u32 = 3067;
    pub const WATER_SPECULAR_COLOUR: u32 = 3070;
    pub const WATER_SPECULAR_POWER: u32 = 3071;
    pub const AVATAR_LIGHT_RADIUS: u32 = 4301;
}

use byteorder::{LittleEndian, ReadBytesExt};
use std::io::Cursor;

use super::model::Map;
use crate::engine::assets::logic::effect::records_of_pack;
use crate::engine::assets::parse_typed_container;
use crate::engine::math::Vector3;

/// An environment preset (lighting/fog/water/sky). Fields mirror TowerHeart
/// `EnvironmentPreset`.
#[derive(Debug, Clone, Default)]
pub struct EnvironmentPreset {
    pub id: u32,
    pub name: String,
    pub chunk: String,
    pub range_start: f32,
    pub range_end: f32,
    pub fog_colour: [f32; 3],
    pub fog_start: f32,
    pub fog_end: f32,
    pub ambient: [f32; 3],
    pub light0_colour: [f32; 3],
    pub light0_dir: [f32; 3],
    pub light1_colour: [f32; 3],
    pub light1_dir: [f32; 3],
    pub sun_colour: [f32; 3],
    pub has_sun: bool,
    pub glare_additive: f32,
    pub avatar_light_colour: [f32; 3],
    pub avatar_light_radius: f32,
    pub water_colour: [f32; 3],
    pub water_alpha: f32,
    pub has_water: bool,
    pub water_specular_colour: [f32; 3],
    pub water_specular_power: f32,
    pub wave_scale_a: f32,
    pub wave_scale_b: f32,
    pub sky: Vec<[f32; 3]>,
}

pub const SKY_CELLS: usize = 5 * 8;

fn find_field(fields: &[(u32, Vec<u8>)], id: u32) -> Option<&[u8]> {
    fields
        .iter()
        .find(|(fid, _)| *fid == id)
        .map(|(_, d)| d.as_slice())
}

fn read_f32_le(bytes: &[u8], off: usize) -> Option<f32> {
    if off + 4 > bytes.len() {
        return None;
    }
    let mut c = Cursor::new(&bytes[off..off + 4]);
    c.read_f32::<LittleEndian>().ok()
}

fn float_field(fields: &[(u32, Vec<u8>)], id: u32, fallback: f32) -> f32 {
    find_field(fields, id)
        .and_then(|d| read_f32_le(d, 0))
        .unwrap_or(fallback)
}

fn colour_field(fields: &[(u32, Vec<u8>)], id: u32) -> [f32; 3] {
    match find_field(fields, id) {
        Some(d) if d.len() >= 3 => [
            d[0] as f32 / 255.0,
            d[1] as f32 / 255.0,
            d[2] as f32 / 255.0,
        ],
        _ => [0.0; 3],
    }
}

fn vector_field(fields: &[(u32, Vec<u8>)], id: u32) -> [f32; 3] {
    [
        float_field(fields, id, 0.0),
        float_field(fields, id + 1, 0.0),
        float_field(fields, id + 2, 0.0),
    ]
}

/// Parse an EnvironmentPreset from a list of (field_id, data) pairs, mirroring
/// TowerHeart `presetOf`.
pub fn preset_of(fields: &[(u32, Vec<u8>)]) -> EnvironmentPreset {
    use env_field::*;
    let mut p = EnvironmentPreset::default();
    p.range_start = float_field(fields, RANGE_START, 0.0);
    p.range_end = float_field(fields, RANGE_END, 0.0);
    p.fog_colour = colour_field(fields, FOG_COLOUR);
    p.fog_start = float_field(fields, FOG_START, 0.0);
    p.fog_end = float_field(fields, FOG_END, 0.0);
    p.ambient = colour_field(fields, AMBIENT);
    p.light0_colour = colour_field(fields, LIGHT0_COLOUR);
    p.light0_dir = vector_field(fields, LIGHT0_DIR);
    p.light1_colour = colour_field(fields, LIGHT1_COLOUR);
    p.light1_dir = vector_field(fields, LIGHT1_DIR);
    p.sun_colour = colour_field(fields, SUN_COLOUR);
    p.has_sun = find_field(fields, SUN_COLOUR).is_some();
    p.glare_additive = float_field(fields, GLARE_ADDITIVE, 0.0);
    p.avatar_light_colour = colour_field(fields, AVATAR_LIGHT_COLOUR);
    p.avatar_light_radius = float_field(fields, AVATAR_LIGHT_RADIUS, 0.0);
    p.water_colour = colour_field(fields, WATER_COLOUR);
    p.water_alpha = float_field(fields, WATER_ALPHA, 0.0);
    p.has_water = find_field(fields, WATER_COLOUR).is_some();
    p.water_specular_colour = colour_field(fields, WATER_SPECULAR_COLOUR);
    p.water_specular_power = float_field(fields, WATER_SPECULAR_POWER, 0.0);
    p.wave_scale_a = float_field(fields, WAVE_SCALE_A, 1.0);
    p.wave_scale_b = float_field(fields, WAVE_SCALE_B, p.wave_scale_a);
    if let Some(d) = find_field(fields, SKY)
        && d.len() >= SKY_CELLS * 4
    {
        for cell in 0..SKY_CELLS {
            let off = cell * 4;
            p.sky.push([
                d[off] as f32 / 255.0,
                d[off + 1] as f32 / 255.0,
                d[off + 2] as f32 / 255.0,
            ]);
        }
    }
    p
}

/// Class dword of an environment preset record.
pub const ENV_PRESET_CLASS: u32 = 0x0400_0083;

/// Read a u32 from a field's data (little-endian), if present.
fn read_u32_field(data: &[u8]) -> Option<u32> {
    if data.len() < 4 {
        return None;
    }
    let mut c = Cursor::new(&data[..4]);
    c.read_u32::<LittleEndian>().ok()
}

/// All environment presets in a pack.
pub fn environment_presets(data: &[u8]) -> Vec<EnvironmentPreset> {
    let mut out = Vec::new();
    let Ok(records) = records_of_pack(data) else {
        return out;
    };
    for stored in records {
        if stored.class != ENV_PRESET_CLASS {
            continue;
        }
        let Ok((_, fields)) = parse_typed_container(&stored.blob) else {
            continue;
        };
        let Some(gid) = find_field(&fields, env_field::GLOBAL_ID).and_then(read_u32_field) else {
            continue;
        };
        let mut preset = preset_of(&fields);
        preset.id = gid;
        preset.name = stored.name.clone();
        preset.chunk = stored.class.to_string();
        out.push(preset);
    }
    out
}

/// Find one environment preset by global id in a pack.
pub fn find_environment_preset(data: &[u8], id: u32) -> Option<EnvironmentPreset> {
    environment_presets(data).into_iter().find(|p| p.id == id)
}

/// Loads an environment preset asset from the whole-game library.
///
/// `name` is the preset name a map stores in its main list (item 27/28) and
/// `id` its global id, used when the record itself carries none. The asset is
/// a single record `(131,0,0,4)` (`ENV_PRESET_CLASS`) whose fields are the
/// preset.
pub fn load_environment_preset(
    library: &crate::engine::project::AssetLibrary,
    name: &str,
    id: Option<u32>,
) -> Option<EnvironmentPreset> {
    let asset = library.resolve(name, None)?;
    let bytes = std::fs::read(&asset.chunk_path).ok()?;
    let (type_id, fields) = parse_typed_container(&bytes).ok()?;
    if type_id != ENV_PRESET_CLASS {
        return None;
    }
    let mut preset = preset_of(&fields);
    preset.id = find_field(&fields, env_field::GLOBAL_ID)
        .and_then(read_u32_field)
        .or(id)
        .unwrap_or(0);
    preset.name = asset.display_name.clone();
    preset.chunk = asset.key.clone();
    Some(preset)
}

/// Influencer flag (class dword) for environment influencer records.
pub const ENV_INFLUENCER_CLASS: u32 = 0x0046_2103;

#[derive(Debug, Clone, Default)]
pub struct EnvironmentInfluencer {
    pub name: String,
    pub template_id: u32,
    pub environment_id: u32,
}

#[derive(Debug, Clone, Default)]
pub struct EnvironmentZone {
    pub entity_id: u32,
    pub group: u32,
    pub entity: u32,
    pub template_id: u32,
    pub environment_id: u32,
    pub template_name: String,
    pub script_name: String,
    pub position: Vector3,
    pub range_start: f32,
    pub range_end: f32,
    pub own_range: bool,
}

#[derive(Debug, Clone, Default)]
pub struct ResolvedZone {
    pub zone: EnvironmentZone,
    pub preset_name: String,
    pub preset_found: bool,
}

/// Parse environment influencers from a pack's bytes.
pub fn environment_influencers(data: &[u8]) -> Vec<EnvironmentInfluencer> {
    let mut out = Vec::new();
    let Ok(records) = records_of_pack(data) else {
        return out;
    };
    for stored in records {
        if stored.class != ENV_INFLUENCER_CLASS {
            continue;
        }
        let Ok((_, fields)) = parse_typed_container(&stored.blob) else {
            continue;
        };
        let template_id = find_field(&fields, env_field::GLOBAL_ID)
            .and_then(read_u32_field)
            .unwrap_or(0);
        if template_id == 0 {
            continue;
        }
        let mut environment_id = 0u32;
        if let Some(link) = find_field(&fields, 50)
            && let Ok((_, nested)) = parse_typed_container(link)
            && let Some(t) = find_field(&nested, 19).and_then(read_u32_field)
            && t != 0xFFFF_FFFF
        {
            environment_id = t;
        }
        out.push(EnvironmentInfluencer {
            name: stored.name.clone(),
            template_id,
            environment_id,
        });
    }
    out
}

/// Build environment zones from a map and its influencers.
pub fn environment_zones(map: &Map, influencers: &[EnvironmentInfluencer]) -> Vec<EnvironmentZone> {
    let by_template: std::collections::HashMap<u32, &EnvironmentInfluencer> =
        influencers.iter().map(|i| (i.template_id, i)).collect();
    let mut out = Vec::new();
    for (g, group) in map.groups.iter().enumerate() {
        for (i, entity) in group.entities.iter().enumerate() {
            let Some(inf) = by_template.get(&entity.template_id) else {
                continue;
            };
            let mut zone = EnvironmentZone {
                entity_id: entity.id,
                group: g as u32,
                entity: i as u32,
                template_id: entity.template_id,
                environment_id: inf.environment_id,
                template_name: inf.name.clone(),
                script_name: if !entity.script_name.is_empty() {
                    entity.script_name.clone()
                } else {
                    entity.display_name.clone()
                },
                position: entity.position,
                range_start: 0.0,
                range_end: 0.0,
                own_range: false,
            };
            if entity.has_zone_range {
                zone.range_start = entity.zone_start;
                zone.range_end = entity.zone_end;
                zone.own_range = true;
            }
            out.push(zone);
        }
    }
    out
}

/// Resolve environment zones: look up presets via `find_preset`.
pub fn resolve_environment_zones(
    map: &Map,
    influencers: &[EnvironmentInfluencer],
    find_preset: &dyn Fn(u32) -> Option<EnvironmentPreset>,
) -> Vec<ResolvedZone> {
    let mut presets: std::collections::HashMap<u32, Option<EnvironmentPreset>> =
        std::collections::HashMap::new();
    let mut out = Vec::new();
    for mut zone in environment_zones(map, influencers) {
        let found = presets
            .entry(zone.environment_id)
            .or_insert_with(|| find_preset(zone.environment_id));
        let mut entry = ResolvedZone {
            zone: zone.clone(),
            preset_name: String::new(),
            preset_found: false,
        };
        if let Some(preset) = found {
            entry.preset_name = preset.name.clone();
            entry.preset_found = true;
            if !zone.own_range {
                zone.range_start = preset.range_start;
                zone.range_end = preset.range_end;
            }
        }
        entry.zone = zone;
        out.push(entry);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_preset() {
        let p = EnvironmentPreset::default();
        assert_eq!(p.id, 0);
        assert!(!p.has_sun);
    }

    #[test]
    fn preset_of_reads_fields() {
        use env_field::*;
        let fields = vec![
            (RANGE_START, 2.0f32.to_le_bytes().to_vec()),
            (FOG_COLOUR, vec![10, 20, 30]),
            (WATER_COLOUR, vec![1, 2, 3]),
        ];
        let p = preset_of(&fields);
        assert!((p.range_start - 2.0).abs() < 1e-6);
        assert_eq!(p.fog_colour, [10.0 / 255.0, 20.0 / 255.0, 30.0 / 255.0]);
        assert!(p.has_water);
        assert!(!p.has_sun);
    }
}
