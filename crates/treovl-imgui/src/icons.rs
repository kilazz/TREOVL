//! Central icon registry (Slint-style glyphs supported by the embedded Inter font).
// These unicode symbols render as monochrome glyphs with Inter — no emoji font needed.

// Toolbox category icons (Slint originals).
pub const LOCALIZATION: &str = "⚙"; // gear
pub const LIGHTING: &str = "☀"; // sun
pub const MAPS_3D: &str = "◈"; // diamond
pub const COLLISION: &str = "✕"; // cross
pub const TEXTURES: &str = "◉"; // circle

// Resource kind icons.
pub const KIND_PARTICLE: &str = "✦";
pub const KIND_MESH: &str = "▲";
pub const KIND_TEXTURE: &str = "◉";
pub const KIND_SHADER: &str = "◆";
pub const KIND_DEFAULT: &str = "⚙";

// Viewport tool shelf (Blender-style, Inter glyphs).
pub const TOOL_GLYPHS: [&str; 10] = [
    "□", "✛", "✥", "↻", "⤢", "◈", "✎", "⌖", "⬡", "☀",
];
