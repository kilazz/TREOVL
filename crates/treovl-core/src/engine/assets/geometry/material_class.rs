//! Geometry material classes ported from TowerHeart
//! (`src/formats/geometry`): the shading-model table behind a material's
//! shader class byte, plus the names and helpers TowerHeart exposes for it.
//!
//! TREOVL keeps its material records as typed containers, so this module is
//! the classification layer only: it answers "what shading model does this
//! shader class byte select, and which field ids carry which slot/number"
//! without depending on any particular material representation.

/// Shading model a material class selects. Names are the editor's type names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShadingModel {
    Unknown,
    DefaultVertexLit,
    DefaultPerPixel,
    ReflectiveVertexLit,
    ReflectivePerPixel,
    Fill,
    WindVertexLit,
    Unlit,
    Metal,
    Relief,
    Tree,
    WindPerPixel,
    Lava,
    Waterfall,
    Overlord,
}

impl ShadingModel {
    pub fn as_str(self) -> &'static str {
        match self {
            ShadingModel::Unknown => "unknown",
            ShadingModel::DefaultVertexLit => "defaultVertexLit",
            ShadingModel::DefaultPerPixel => "defaultPerPixel",
            ShadingModel::ReflectiveVertexLit => "reflectiveVertexLit",
            ShadingModel::ReflectivePerPixel => "reflectivePerPixel",
            ShadingModel::Fill => "fill",
            ShadingModel::WindVertexLit => "windVertexLit",
            ShadingModel::Unlit => "unlit",
            ShadingModel::Metal => "metal",
            ShadingModel::Relief => "relief",
            ShadingModel::Tree => "tree",
            ShadingModel::WindPerPixel => "windPerPixel",
            ShadingModel::Lava => "lava",
            ShadingModel::Waterfall => "waterfall",
            ShadingModel::Overlord => "overlord",
        }
    }
}

/// Blend mode from field 40; Opaque when absent or unknown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlendMode {
    Opaque = 0x00,
    Blend = 0x01,
    Effect = 0x06,
    AlphaTest = 0x7f,
}

impl BlendMode {
    pub fn as_str(self) -> &'static str {
        match self {
            BlendMode::Opaque => "opaque",
            BlendMode::Blend => "blend",
            BlendMode::Effect => "effect",
            BlendMode::AlphaTest => "alphaTest",
        }
    }

    pub fn from_byte(b: u8) -> Self {
        match b {
            0x00 => BlendMode::Opaque,
            0x01 => BlendMode::Blend,
            0x06 => BlendMode::Effect,
            0x7f => BlendMode::AlphaTest,
            _ => BlendMode::Opaque,
        }
    }
}

/// How the vertex program reads the colour element of a vertex.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VertexColorUse {
    Ignored,
    Tint,
    LightOnly,
}

impl VertexColorUse {
    pub fn as_str(self) -> &'static str {
        match self {
            VertexColorUse::Ignored => "ignored",
            VertexColorUse::Tint => "tint",
            VertexColorUse::LightOnly => "lightOnly",
        }
    }
}

/// What one byte of the colour element becomes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VertexByteUse {
    Unread,
    Tint,
    Light,
    Alpha,
    WindFlutter,
    WindBend,
    WindPulse,
    BitangentSign,
}

impl VertexByteUse {
    pub fn as_str(self) -> &'static str {
        match self {
            VertexByteUse::Unread => "unread",
            VertexByteUse::Tint => "tint",
            VertexByteUse::Light => "light",
            VertexByteUse::Alpha => "alpha",
            VertexByteUse::WindFlutter => "windFlutter",
            VertexByteUse::WindBend => "windBend",
            VertexByteUse::WindPulse => "windPulse",
            VertexByteUse::BitangentSign => "bitangentSign",
        }
    }
}

pub type VertexBytes = [VertexByteUse; 4];

const TINT_AND_ALPHA: VertexBytes = [
    VertexByteUse::Tint,
    VertexByteUse::Tint,
    VertexByteUse::Tint,
    VertexByteUse::Alpha,
];
const NO_COLOUR: VertexBytes = [
    VertexByteUse::Unread,
    VertexByteUse::Unread,
    VertexByteUse::Unread,
    VertexByteUse::Unread,
];
const WIND_VERTEX_LIT: VertexBytes = [
    VertexByteUse::Light,
    VertexByteUse::WindFlutter,
    VertexByteUse::WindBend,
    VertexByteUse::WindPulse,
];
const WIND_PER_PIXEL: VertexBytes = [
    VertexByteUse::Light,
    VertexByteUse::WindFlutter,
    VertexByteUse::WindBend,
    VertexByteUse::BitangentSign,
];
const TREE: VertexBytes = [
    VertexByteUse::Light,
    VertexByteUse::WindFlutter,
    VertexByteUse::WindBend,
    VertexByteUse::Unread,
];
const DEFAULT_BYTES: VertexBytes = [
    VertexByteUse::Tint,
    VertexByteUse::Tint,
    VertexByteUse::Tint,
    VertexByteUse::Unread,
];

/// One material class: its type, shader family and field ids.
#[derive(Debug, Clone, Copy)]
pub struct MaterialClass {
    pub id: u8,
    pub model: ShadingModel,
    pub name: &'static str,
    pub vertex_shader: &'static str,
    pub pixel_shader: &'static str,
    pub normal_map_field: u32,
    pub reflection_map_field: u32,
    pub reflection_mask_field: u32,
    pub mask_field: u32,
    pub specular_color_map_field: u32,
    pub specular_power_field: u32,
    pub specular_strength_field: u32,
    pub fresnel_min_field: u32,
    pub fresnel_max_field: u32,
    pub fill_color_field: u32,
    pub alpha_from_mask: bool,
    pub lit: bool,
    pub vertex_color: VertexColorUse,
    pub vertex_alpha: bool,
    pub vertex_bytes: VertexBytes,
}

impl MaterialClass {
    pub fn has_normal_map(&self) -> bool {
        self.normal_map_field != 0
    }
    pub fn has_specular(&self) -> bool {
        self.specular_power_field != 0
    }
}

// clang-format off (kept readable)
static CLASSES: [MaterialClass; 14] = [
    MaterialClass {
        id: 8,
        model: ShadingModel::DefaultVertexLit,
        name: "Default Vertex Lighting",
        vertex_shader: "DefaultVL",
        pixel_shader: "DefaultVL",
        normal_map_field: 0,
        reflection_map_field: 0,
        reflection_mask_field: 0,
        mask_field: 0,
        specular_color_map_field: 0,
        specular_power_field: 0,
        specular_strength_field: 0,
        fresnel_min_field: 0,
        fresnel_max_field: 0,
        fill_color_field: 0,
        alpha_from_mask: false,
        lit: true,
        vertex_color: VertexColorUse::Tint,
        vertex_alpha: false,
        vertex_bytes: DEFAULT_BYTES,
    },
    MaterialClass {
        id: 10,
        model: ShadingModel::DefaultPerPixel,
        name: "Default Per Pixel Lighting",
        vertex_shader: "DefaultPPL",
        pixel_shader: "DefaultPPL",
        normal_map_field: 50,
        reflection_map_field: 0,
        reflection_mask_field: 0,
        mask_field: 0,
        specular_color_map_field: 0,
        specular_power_field: 0,
        specular_strength_field: 0,
        fresnel_min_field: 0,
        fresnel_max_field: 0,
        fill_color_field: 0,
        alpha_from_mask: false,
        lit: true,
        vertex_color: VertexColorUse::Tint,
        vertex_alpha: false,
        vertex_bytes: DEFAULT_BYTES,
    },
    MaterialClass {
        id: 15,
        model: ShadingModel::ReflectiveVertexLit,
        name: "Reflective Vertex Lighting",
        vertex_shader: "ReflectiveVL",
        pixel_shader: "ReflectiveVL",
        normal_map_field: 0,
        reflection_map_field: 42,
        reflection_mask_field: 43,
        mask_field: 0,
        specular_color_map_field: 0,
        specular_power_field: 0,
        specular_strength_field: 0,
        fresnel_min_field: 0,
        fresnel_max_field: 0,
        fill_color_field: 0,
        alpha_from_mask: false,
        lit: true,
        vertex_color: VertexColorUse::Tint,
        vertex_alpha: false,
        vertex_bytes: DEFAULT_BYTES,
    },
    MaterialClass {
        id: 18,
        model: ShadingModel::ReflectivePerPixel,
        name: "Reflective Per Pixel Lighting",
        vertex_shader: "ReflectivePPL",
        pixel_shader: "ReflectivePPL",
        normal_map_field: 50,
        reflection_map_field: 42,
        reflection_mask_field: 43,
        mask_field: 0,
        specular_color_map_field: 0,
        specular_power_field: 0,
        specular_strength_field: 0,
        fresnel_min_field: 51,
        fresnel_max_field: 52,
        fill_color_field: 0,
        alpha_from_mask: false,
        lit: true,
        vertex_color: VertexColorUse::Tint,
        vertex_alpha: true,
        vertex_bytes: TINT_AND_ALPHA,
    },
    MaterialClass {
        id: 22,
        model: ShadingModel::Fill,
        name: "Fill",
        vertex_shader: "Default",
        pixel_shader: "Fill",
        normal_map_field: 0,
        reflection_map_field: 0,
        reflection_mask_field: 0,
        mask_field: 0,
        specular_color_map_field: 0,
        specular_power_field: 0,
        specular_strength_field: 0,
        fresnel_min_field: 0,
        fresnel_max_field: 0,
        fill_color_field: 42,
        alpha_from_mask: false,
        lit: false,
        vertex_color: VertexColorUse::Ignored,
        vertex_alpha: false,
        vertex_bytes: NO_COLOUR,
    },
    MaterialClass {
        id: 27,
        model: ShadingModel::WindVertexLit,
        name: "Wind Vertex Lighting",
        vertex_shader: "WindVL",
        pixel_shader: "DefaultVL",
        normal_map_field: 0,
        reflection_map_field: 0,
        reflection_mask_field: 0,
        mask_field: 0,
        specular_color_map_field: 0,
        specular_power_field: 0,
        specular_strength_field: 0,
        fresnel_min_field: 0,
        fresnel_max_field: 0,
        fill_color_field: 0,
        alpha_from_mask: false,
        lit: true,
        vertex_color: VertexColorUse::LightOnly,
        vertex_alpha: false,
        vertex_bytes: WIND_VERTEX_LIT,
    },
    MaterialClass {
        id: 32,
        model: ShadingModel::Unlit,
        name: "Default",
        vertex_shader: "Default",
        pixel_shader: "Default",
        normal_map_field: 0,
        reflection_map_field: 0,
        reflection_mask_field: 0,
        mask_field: 0,
        specular_color_map_field: 0,
        specular_power_field: 0,
        specular_strength_field: 0,
        fresnel_min_field: 0,
        fresnel_max_field: 0,
        fill_color_field: 0,
        alpha_from_mask: false,
        lit: false,
        vertex_color: VertexColorUse::Ignored,
        vertex_alpha: false,
        vertex_bytes: NO_COLOUR,
    },
    MaterialClass {
        id: 36,
        model: ShadingModel::Metal,
        name: "Metal",
        vertex_shader: "Metal",
        pixel_shader: "Metal",
        normal_map_field: 42,
        reflection_map_field: 43,
        reflection_mask_field: 0,
        mask_field: 44,
        specular_color_map_field: 49,
        specular_power_field: 47,
        specular_strength_field: 46,
        fresnel_min_field: 45,
        fresnel_max_field: 52,
        fill_color_field: 0,
        alpha_from_mask: true,
        lit: true,
        vertex_color: VertexColorUse::Tint,
        vertex_alpha: false,
        vertex_bytes: DEFAULT_BYTES,
    },
    MaterialClass {
        id: 38,
        model: ShadingModel::Relief,
        name: "Relief",
        vertex_shader: "Relief",
        pixel_shader: "Relief",
        normal_map_field: 42,
        reflection_map_field: 0,
        reflection_mask_field: 0,
        mask_field: 44,
        specular_color_map_field: 49,
        specular_power_field: 47,
        specular_strength_field: 0,
        fresnel_min_field: 0,
        fresnel_max_field: 0,
        fill_color_field: 0,
        alpha_from_mask: true,
        lit: true,
        vertex_color: VertexColorUse::Tint,
        vertex_alpha: false,
        vertex_bytes: DEFAULT_BYTES,
    },
    MaterialClass {
        id: 40,
        model: ShadingModel::Tree,
        name: "Tree",
        vertex_shader: "Tree",
        pixel_shader: "Tree",
        normal_map_field: 0,
        reflection_map_field: 0,
        reflection_mask_field: 0,
        mask_field: 0,
        specular_color_map_field: 0,
        specular_power_field: 0,
        specular_strength_field: 0,
        fresnel_min_field: 0,
        fresnel_max_field: 0,
        fill_color_field: 0,
        alpha_from_mask: false,
        lit: true,
        vertex_color: VertexColorUse::LightOnly,
        vertex_alpha: false,
        vertex_bytes: TREE,
    },
    MaterialClass {
        id: 42,
        model: ShadingModel::WindPerPixel,
        name: "Wind Per Pixel Lighting",
        vertex_shader: "WindPPL",
        pixel_shader: "DefaultPPL",
        normal_map_field: 50,
        reflection_map_field: 0,
        reflection_mask_field: 0,
        mask_field: 0,
        specular_color_map_field: 0,
        specular_power_field: 0,
        specular_strength_field: 0,
        fresnel_min_field: 0,
        fresnel_max_field: 0,
        fill_color_field: 0,
        alpha_from_mask: false,
        lit: true,
        vertex_color: VertexColorUse::LightOnly,
        vertex_alpha: false,
        vertex_bytes: WIND_PER_PIXEL,
    },
    MaterialClass {
        id: 48,
        model: ShadingModel::Lava,
        name: "Lava",
        vertex_shader: "Lava",
        pixel_shader: "Lava",
        normal_map_field: 0,
        reflection_map_field: 0,
        reflection_mask_field: 0,
        mask_field: 0,
        specular_color_map_field: 0,
        specular_power_field: 0,
        specular_strength_field: 0,
        fresnel_min_field: 0,
        fresnel_max_field: 0,
        fill_color_field: 0,
        alpha_from_mask: false,
        lit: true,
        vertex_color: VertexColorUse::Tint,
        vertex_alpha: false,
        vertex_bytes: DEFAULT_BYTES,
    },
    MaterialClass {
        id: 50,
        model: ShadingModel::Waterfall,
        name: "Waterfall",
        vertex_shader: "Waterfall",
        pixel_shader: "Waterfall",
        normal_map_field: 0,
        reflection_map_field: 0,
        reflection_mask_field: 0,
        mask_field: 0,
        specular_color_map_field: 0,
        specular_power_field: 0,
        specular_strength_field: 0,
        fresnel_min_field: 0,
        fresnel_max_field: 0,
        fill_color_field: 0,
        alpha_from_mask: false,
        lit: true,
        vertex_color: VertexColorUse::Tint,
        vertex_alpha: true,
        vertex_bytes: TINT_AND_ALPHA,
    },
    MaterialClass {
        id: 54,
        model: ShadingModel::Overlord,
        name: "Overlord",
        vertex_shader: "Overlord",
        pixel_shader: "Overlord",
        normal_map_field: 42,
        reflection_map_field: 43,
        reflection_mask_field: 0,
        mask_field: 44,
        specular_color_map_field: 0,
        specular_power_field: 47,
        specular_strength_field: 46,
        fresnel_min_field: 45,
        fresnel_max_field: 52,
        fill_color_field: 0,
        alpha_from_mask: true,
        lit: true,
        vertex_color: VertexColorUse::Tint,
        vertex_alpha: false,
        vertex_bytes: DEFAULT_BYTES,
    },
];

/// The class behind a shader class byte, or None for unknown.
pub fn material_class(id: u8) -> Option<&'static MaterialClass> {
    CLASSES.iter().find(|c| c.id == id)
}

/// Every class, ascending id.
pub fn material_classes() -> &'static [MaterialClass] {
    &CLASSES
}

/// Field ids shared by every class.
pub mod material_field {
    pub const DIFFUSE_MAP: u32 = 30;
    pub const DEPTH_WRITE_MODE: u32 = 31;
    pub const BLEND_MODE: u32 = 40;
    pub const BLEND_VALUE: u32 = 41;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fourteen_classes() {
        assert_eq!(material_classes().len(), 14);
    }

    #[test]
    fn known_lookup() {
        let c = material_class(36).unwrap();
        assert_eq!(c.model, ShadingModel::Metal);
        assert_eq!(c.name, "Metal");
        assert!(c.has_normal_map());
        assert!(c.has_specular());
        assert!(c.alpha_from_mask);
    }

    #[test]
    fn unknown_lookup() {
        assert!(material_class(55).is_none());
        assert!(material_class(0).is_none());
    }

    #[test]
    fn blend_mode_from_byte() {
        assert_eq!(BlendMode::from_byte(0x06), BlendMode::Effect);
        assert_eq!(BlendMode::from_byte(0x7f), BlendMode::AlphaTest);
        assert_eq!(BlendMode::from_byte(0xff), BlendMode::Opaque);
    }
}
