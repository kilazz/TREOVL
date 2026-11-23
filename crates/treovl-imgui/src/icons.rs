//! Central icon/text-glyph registry for the ImGui frontend.
//!
//! All symbols are plain ASCII so they work with the embedded Inter font
//! (no emoji glyphs are available). Swap these constants for proper icon-font
//! codepoints once an icon font is bundled.

// Viewport tool shelf (Blender-style vertical strip)
pub const TOOLS: [&str; 8] = ["*", ">", "+", "#", "@", "?", "=", "$"];

// Resource kind icons
pub const KIND_PARTICLE: &str = "*";
pub const KIND_MESH: &str = "^";
pub const KIND_TEXTURE: &str = "@";
pub const KIND_SHADER: &str = "#";
pub const KIND_DEFAULT: &str = "+";
