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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_preset() {
        let p = EnvironmentPreset::default();
        assert_eq!(p.id, 0);
        assert!(!p.has_sun);
    }
}
