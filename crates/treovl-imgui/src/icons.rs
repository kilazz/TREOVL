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

// Resource kind icons — short readable abbreviations.
pub const KIND_PARTICLE: &str = "FX";
pub const KIND_MESH: &str = "MSH";
pub const KIND_TEXTURE: &str = "TEX";
pub const KIND_SHADER: &str = "SHD";
pub const KIND_ANIM: &str = "ANM";
pub const KIND_AUDIO: &str = "SND";
pub const KIND_VOICE: &str = "VOC";
pub const KIND_MATERIAL: &str = "MAT";
pub const KIND_CHARACTER: &str = "CHR";
pub const KIND_OBJECT: &str = "OBJ";
pub const KIND_ITEM: &str = "ITM";
pub const KIND_PROJECTILE: &str = "PRJ";
pub const KIND_FACEFX: &str = "FAC";
pub const KIND_EVENT: &str = "EVT";
pub const KIND_PARAM: &str = "PRM";
pub const KIND_COLLISION: &str = "CLB";
pub const KIND_FONT: &str = "FNT";
pub const KIND_LUA: &str = "LUA";
pub const KIND_UI: &str = "UI";
pub const KIND_ENV: &str = "ENV";
pub const KIND_MAP: &str = "MAP";
pub const KIND_DTA: &str = "DTA";
pub const KIND_DEFAULT: &str = "GEN";

/// Pick a readable tag for a sniffer `kind_name`. More specific names must be
/// checked first (e.g. FaceFX before generic FX).
pub fn resource_icon(kind_name: &str) -> &'static str {
    let k = kind_name.to_lowercase();
    if k.contains("facefx") || k.contains("voice package") {
        if k.contains("facefx") {
            return KIND_FACEFX;
        }
        return KIND_VOICE;
    }
    if k.contains("collision") {
        return KIND_COLLISION;
    }
    if k.contains("event marker") {
        return KIND_EVENT;
    }
    if k.contains("skeletal animation") {
        return KIND_ANIM;
    }
    if k.contains("sound") || k.contains("audio") || k.contains("wav") {
        return KIND_AUDIO;
    }
    if k.contains("particle") || k.contains("vfx") {
        return KIND_PARTICLE;
    }
    if k.contains("mesh geometry") || k.contains("mesh resource") {
        return KIND_MESH;
    }
    if k.contains("texture") || k.contains("cubemap") || k.contains("interface image") {
        return KIND_TEXTURE;
    }
    if k.contains("shader material") || k.contains("material") {
        return KIND_MATERIAL;
    }
    if k.contains("shader") {
        return KIND_SHADER;
    }
    if k.contains("character") || k.contains("actor") || k.contains("critters") {
        return KIND_CHARACTER;
    }
    if k.contains("model resource") || k.contains("mechanism") || k.contains("door") {
        return KIND_OBJECT;
    }
    if k.contains("projectile") || k.contains("spell") {
        return KIND_PROJECTILE;
    }
    if k.contains("item") || k.contains("equipment") || k.contains("weapon") {
        return KIND_ITEM;
    }
    if k.contains("light") {
        return "LGT";
    }
    if k.contains("parameter") {
        return KIND_PARAM;
    }
    if k.contains("font") {
        return KIND_FONT;
    }
    if k.contains("scripted logic") || k.contains("lua") {
        return KIND_LUA;
    }
    if k.contains("ui ") || k.contains("ui sprite") || k.contains("menu layout") {
        return KIND_UI;
    }
    if k.contains("environment") || k.contains("sky profile") {
        return KIND_ENV;
    }
    if k.contains("level map") || k.contains("logic layer") {
        return KIND_MAP;
    }
    if k.contains("lighting set") || k.contains("binary data") {
        return KIND_DTA;
    }
    KIND_DEFAULT
}

// Viewport tool shelf — short readable labels instead of cryptic glyphs.
pub const TOOL_GLYPHS: [&str; 10] = [
    "SEL", "CUR", "MOV", "ROT", "SCL", "TRF", "ANT", "MEA", "CUB", "LGT",
];
