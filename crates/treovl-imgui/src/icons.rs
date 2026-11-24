//! Central icon registry for the ImGui frontend.
//!
//! All glyphs are ASCII so they are guaranteed to exist in the embedded
//! Inter font — no missing-glyph `?` boxes and no external font dependency.

// Toolbox category icons (Slint originals).
pub const LOCALIZATION: &str = "[L]";
pub const LIGHTING: &str = "[*]";
pub const MAPS_3D: &str = "[#]";
pub const COLLISION: &str = "[X]";
pub const TEXTURES: &str = "[@]";

// Resource kind icons.
pub const KIND_PARTICLE: &str = "*";
pub const KIND_MESH: &str = "^";
pub const KIND_TEXTURE: &str = "@";
pub const KIND_SHADER: &str = "#";
pub const KIND_DEFAULT: &str = "+";

// Viewport tool shelf — short readable labels instead of cryptic glyphs.
pub const TOOL_GLYPHS: [&str; 10] = [
    "SEL", "CUR", "MOV", "ROT", "SCL", "TRF", "ANT", "MEA", "CUB", "LGT",
];
