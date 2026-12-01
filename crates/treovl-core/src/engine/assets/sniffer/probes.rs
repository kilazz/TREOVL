//! The probes that recognise an asset format.
//!
//! Every probe gets the raw chunk and the file name hint and answers with the asset it
//! recognised, or with `None` when it does not apply. [`super::probes`] lists them in
//! priority order: the first match wins.

use super::{AssetKind, SniffedAsset, create_sniffed, is_audio_container, is_string_list_data};
use crate::engine::assets::parse_typed_container;
use crate::engine::format::magic;
use serde::Deserialize;
use std::sync::LazyLock;

#[derive(Deserialize)]
struct ObjectKindEntry {
    #[serde(default, alias = "type_id", alias = "high_byte")]
    code: String,
    label: String,
    icon: String,
}

#[derive(Deserialize)]
struct ObjectKindData {
    exact: Vec<ObjectKindEntry>,
    prefixes: Vec<ObjectKindEntry>,
    default: ObjectKindEntry,
}

static OBJECT_KINDS: LazyLock<&'static ObjectKindData> = LazyLock::new(|| {
    let embedded = include_str!("../../../../assets/object_kinds.json");
    let text = treovl_base::data::load_data("object_kinds.json", embedded);
    let parsed = serde_json::from_str(&text).or_else(|_| serde_json::from_str(embedded));
    Box::leak(Box::new(
        parsed.expect("embedded object_kinds.json must be valid"),
    ))
});

fn object_label_icon(type_id: u32) -> (&'static str, &'static str) {
    let exact = OBJECT_KINDS
        .exact
        .iter()
        .find(|entry| u32::from_str_radix(&entry.code, 16) == Ok(type_id));
    if let Some(entry) = exact {
        return (entry.label.as_str(), entry.icon.as_str());
    }
    let high = type_id >> 8;
    if let Some(entry) = OBJECT_KINDS
        .prefixes
        .iter()
        .find(|entry| u32::from_str_radix(&entry.code, 16) == Ok(high))
    {
        return (entry.label.as_str(), entry.icon.as_str());
    }
    (
        OBJECT_KINDS.default.label.as_str(),
        OBJECT_KINDS.default.icon.as_str(),
    )
}

/// Recognises a chunk. `None` means "not my format".
pub(super) type Probe = fn(&[u8], &str) -> Option<SniffedAsset>;

// ---------------------------------------------------------------------------
// Exact header and container matches
// ---------------------------------------------------------------------------

/// Audio containers, either raw RIFF/WAV or wrapped in a Triumph container.
pub(super) fn probe_audio(data: &[u8], filename_hint: &str) -> Option<SniffedAsset> {
    if !is_audio_container(data) {
        return None;
    }
    let label = if data.starts_with(b"RIFF") {
        "Raw WAV Audio"
    } else {
        "Sound / Voice (WAV)"
    };
    Some(create_sniffed(
        AssetKind::Audio,
        label,
        "🎵",
        data,
        filename_hint,
    ))
}

/// The formats that are identified by their four magic bytes.
pub(super) fn probe_exact_headers(data: &[u8], filename_hint: &str) -> Option<SniffedAsset> {
    let magic_bytes = &data[0..4];

    if magic_bytes == magic::TEX_3D {
        return Some(create_sniffed(
            AssetKind::Texture,
            "Texture (3D/2D)",
            "🎨",
            data,
            filename_hint,
        ));
    }
    if magic_bytes == magic::TEX_CUBEMAP {
        return Some(create_sniffed(
            AssetKind::Texture,
            "CubeMap Texture",
            "🌐",
            data,
            filename_hint,
        ));
    }
    if magic_bytes == magic::TEX_INTERFACE {
        return Some(create_sniffed(
            AssetKind::Texture,
            "Interface Image (TGA)",
            "🖼️",
            data,
            filename_hint,
        ));
    }
    if magic_bytes == magic::MESH {
        return Some(create_sniffed(
            AssetKind::Mesh,
            "Mesh Resource",
            "🗿",
            data,
            filename_hint,
        ));
    }
    if magic_bytes == b"\x41\x00\x41\x00" {
        return Some(create_sniffed(
            AssetKind::Mesh,
            "Mesh Geometry",
            "📐",
            data,
            filename_hint,
        ));
    }
    if magic_bytes == magic::ANIM_CLIP {
        return Some(create_sniffed(
            AssetKind::Animation,
            "Skeletal Animation Clip",
            "🎬",
            data,
            filename_hint,
        ));
    }
    if magic_bytes == b"\x7E\x00\x00\x04" {
        return Some(create_sniffed(
            AssetKind::TerrainPalette,
            "Terrain Texture Palette",
            "🗺️",
            data,
            filename_hint,
        ));
    }
    if magic_bytes == b"\x72\x00\x41\x00" {
        return Some(create_sniffed(
            AssetKind::Font,
            "Font / Sprite Sheet",
            "🔤",
            data,
            filename_hint,
        ));
    }
    if magic_bytes == b"\x76\x00\x41\x00" {
        return Some(create_sniffed(
            AssetKind::UI,
            "UI Sprite Slice",
            "🖼️",
            data,
            filename_hint,
        ));
    }
    if magic_bytes == b"\x77\x00\x41\x00" {
        return Some(create_sniffed(
            AssetKind::UI,
            "UI Control State",
            "🔘",
            data,
            filename_hint,
        ));
    }
    if magic_bytes == b"\x71\x00\x41\x00" {
        return Some(create_sniffed(
            AssetKind::UI,
            "UI / Menu Layout",
            "🖥️",
            data,
            filename_hint,
        ));
    }
    if magic_bytes == magic::EVENT || magic_bytes == b"\x0B\x01\x41\x00" {
        return Some(create_sniffed(
            AssetKind::Event,
            "Animation Event Marker",
            "👣",
            data,
            filename_hint,
        ));
    }
    if magic_bytes == b"FACE" {
        return Some(create_sniffed(
            AssetKind::FaceFx,
            "FaceFX Facial Animation (.fxe)",
            "🗣️",
            data,
            filename_hint,
        ));
    }
    if magic_bytes == b"M8LD" {
        return Some(create_sniffed(
            AssetKind::M8ldMap,
            "Level Map Logic Layer (.8ld)",
            "🗺️",
            data,
            filename_hint,
        ));
    }
    if magic_bytes == b"CPTX" || magic_bytes == b"CRL\0" {
        let label = if magic_bytes == b"CPTX" {
            "UI Texture Atlas Map (CPTX)"
        } else {
            "UI Sprite Collection (CRL)"
        };
        return Some(create_sniffed(
            AssetKind::UiSprite,
            label,
            "🖼️",
            data,
            filename_hint,
        ));
    }
    if magic_bytes == b"DDS " {
        return Some(create_sniffed(
            AssetKind::Texture,
            "Raw DDS Texture",
            "🎨",
            data,
            filename_hint,
        ));
    }
    if magic_bytes == b"\x83\x00\x00\x04" {
        return Some(create_sniffed(
            AssetKind::Environment,
            "Environment / Light Profile",
            "🌌",
            data,
            filename_hint,
        ));
    }
    None
}

// ---------------------------------------------------------------------------
// Scene graph objects
// ---------------------------------------------------------------------------

pub(super) fn probe_object(data: &[u8], filename_hint: &str) -> Option<SniffedAsset> {
    let magic_bytes = &data[0..4];

    let is_object_family = if data.len() >= 4 {
        let t = u32::from_le_bytes(data[0..4].try_into().unwrap_or_default());
        let hi = t >> 8;
        hi == 0x004646 || hi == 0x004621 || hi == 0x004640 || hi == 0x004650 || t == 0x0041004B
    } else {
        false
    };

    let is_object_direct = magic_bytes == magic::OBJECT
        || magic_bytes == b"\x21\x46\x46\x00"
        || magic_bytes == b"\x67\x00\x41\x00"
        || magic_bytes == b"\x69\x46\x46\x00"
        || magic_bytes == b"\x81\x46\x46\x00"
        || magic_bytes == b"\x03\x21\x46\x00"
        || is_object_family;

    let is_object_wrapped = data[..data.len().min(512)].windows(4).any(|w| {
        w == b"\x4B\x00\x41\x00"
            || w == b"\x21\x46\x46\x00"
            || w == b"\x61\x46\x46\x00"
            || w == b"\x69\x46\x46\x00"
            || w == b"\x81\x46\x46\x00"
            || w == b"\x03\x21\x46\x00"
            || (w[3] == 0x00 && w[2] == 0x46 && (w[1] == 0x50 || w[1] == 0x46 || w[1] == 0x21))
    });

    // A byte pattern inside arbitrary data (names, floats) is not enough:
    // require a real Object typed container at a chunk boundary. OMP spawner
    // records embed object ids in their payload but are not Object assets.
    if !is_object_direct
        && !(is_object_wrapped
            && crate::engine::assets::object::export::find_object_payload(data).is_some())
    {
        return None;
    }

    let type_id = if is_object_direct {
        u32::from_le_bytes(magic_bytes.try_into().unwrap_or_default())
    } else {
        let pos = data[..data.len().min(512)]
            .windows(4)
            .position(|w| {
                w == b"\x4B\x00\x41\x00"
                    || w == b"\x21\x46\x46\x00"
                    || w == b"\x61\x46\x46\x00"
                    || w == b"\x69\x46\x46\x00"
                    || w == b"\x81\x46\x46\x00"
                    || w == b"\x03\x21\x46\x00"
                    || (w[3] == 0x00
                        && w[2] == 0x46
                        && (w[1] == 0x50 || w[1] == 0x46 || w[1] == 0x21))
            })
            .unwrap_or(0);
        u32::from_le_bytes(data[pos..pos + 4].try_into().unwrap_or_default())
    };

    let (label, icon) = object_label_icon(type_id);

    Some(create_sniffed(
        AssetKind::Object,
        label,
        icon,
        data,
        filename_hint,
    ))
}

/// Characters, actors, players, breakables and critters.
pub(super) fn probe_character(data: &[u8], filename_hint: &str) -> Option<SniffedAsset> {
    if data.len() < 4 {
        return None;
    }
    let t = u32::from_le_bytes(data[0..4].try_into().unwrap_or_default());
    if !((t >> 8) == 0x004640 || t == 0x00463018 || t == 0x0046305B || t == 0x0046300D) {
        return None;
    }

    let mut is_valid = false;
    if let Ok((_, elements)) = crate::engine::assets::parse_typed_container(data) {
        is_valid = elements.iter().any(|(id, _)| {
            *id == 115
                || *id == 112
                || *id == 50
                || *id == 37
                || *id == 31
                || *id == 33
                || *id == 29
                || *id == 86
                || *id == 21
                || *id == 25
                || *id == 63
                || *id == 67
                || *id == 70
        });
    }
    if !is_valid {
        // The container claims to be a character but does not carry any of the
        // expected chunks - treat it as an opaque container and stop probing.
        return Some(create_sniffed(
            AssetKind::Generic,
            "Triumph Binary Container",
            "📦",
            data,
            filename_hint,
        ));
    }

    let (label, icon) = match t {
        0x00463018 => ("Breakable Prop / Destructible Object", "💥"),
        0x0046305B => ("Interactive Prop / Tower Captive", "👸"),
        0x0046300D => ("Ambient Creature / Critter (TRECritter)", "🦇"),
        0x0046401C => ("Player Controller (TREPlayerActor)", "👑"),
        _ => ("Character / NPC Controller (TREActor)", "🧙‍♂️"),
    };

    Some(create_sniffed(
        AssetKind::Character,
        label,
        icon,
        data,
        filename_hint,
    ))
}

/// Weapons, items, attachments, armor and pickups.
pub(super) fn probe_attachment(data: &[u8], filename_hint: &str) -> Option<SniffedAsset> {
    let direct = data.len() >= 4 && data[2] == 0x46 && data[1] == 0x20;
    let wrapped = data[..data.len().min(512)].windows(4).any(|w| {
        w[3] == 0x00
            && w[2] == 0x46
            && w[1] == 0x20
            && matches!(w[0], 0x0B | 0x0D | 0x11 | 0x15 | 0x17 | 0x1B | 0x21 | 0x3F)
    });
    if !direct && !wrapped {
        return None;
    }

    let t_id = if direct {
        data[0]
    } else if let Some(pos) = data[..data.len().min(512)].windows(4).position(|w| {
        w[3] == 0x00
            && w[2] == 0x46
            && w[1] == 0x20
            && matches!(w[0], 0x0B | 0x0D | 0x11 | 0x15 | 0x17 | 0x1B | 0x21 | 0x3F)
    }) {
        data[pos]
    } else {
        0x0D
    };

    let (label, icon) = match t_id {
        0x11 | 0x15 | 0x17 | 0x21 => ("Weapon Resource (TREWeaponResource)", "🗡️"),
        0x0B => ("Armor / Equipment (TREEquipmentResource)", "🛡️"),
        0x1B => ("Consumable / Held Prop (TREConsumableResource)", "🍺"),
        0x3F => ("Breakable Pickup / Carryable Item (TREBreakableItem)", "🥚"),
        _ => ("Attached Item / Prop (TREItemResource)", "🍽️"),
    };

    Some(create_sniffed(
        AssetKind::Attachment,
        label,
        icon,
        data,
        filename_hint,
    ))
}

/// Combat projectiles, spells and hazards.
pub(super) fn probe_projectile(data: &[u8], filename_hint: &str) -> Option<SniffedAsset> {
    if data.len() < 4 {
        return None;
    }
    let type_id = u32::from_le_bytes(data[0..4].try_into().unwrap_or_default());
    let matches_type = matches!(type_id, 0x00463006 | 0x00463063 | 0x00463065 | 0x00463028)
        || ((type_id >> 8) == 0x004630
            && type_id != 0x00463018
            && type_id != 0x0046305B
            && type_id != 0x0046300D);
    if !matches_type {
        return None;
    }

    let (label, icon) = match type_id {
        0x00463063 => ("Spell Effect / Lure Trap (TRELure)", "✨"),
        0x00463065 => ("Area Buff / Corruption Spell (TRESpell)", "🔮"),
        0x00463028 => ("Hazard Zone / Damage Dealer (TREDamageDealer)", "🔥"),
        _ => ("Combat Projectile / Spell (TREProjectile)", "🏹"),
    };

    Some(create_sniffed(
        AssetKind::Projectile,
        label,
        icon,
        data,
        filename_hint,
    ))
}

// ---------------------------------------------------------------------------
// Everything that is recognised by content or by the file name
// ---------------------------------------------------------------------------

pub(super) fn probe_facefx(data: &[u8], filename_hint: &str) -> Option<SniffedAsset> {
    let found = data[..data.len().min(1024)]
        .windows(4)
        .any(|w| w == b"FACE")
        || (data.len() >= 4 && data[0] == 0x00 && data[1] == 0xBA && data[2] == 0x46);
    if !found {
        return None;
    }
    Some(create_sniffed(
        AssetKind::FaceFx,
        "FaceFX Facial Animation (.fxe)",
        "🗣️",
        data,
        filename_hint,
    ))
}

pub(super) fn probe_vfx(data: &[u8], filename_hint: &str) -> Option<SniffedAsset> {
    if !(data.len() >= 4 && data[2] == 0x73 && data[3] == 0x00) {
        return None;
    }
    Some(create_sniffed(
        AssetKind::Vfx,
        "Particle System / VFX",
        "🔥",
        data,
        filename_hint,
    ))
}

pub(super) fn probe_lua(data: &[u8], filename_hint: &str) -> Option<SniffedAsset> {
    if !data[..data.len().min(512)]
        .windows(4)
        .any(|w| w == magic::LUA)
    {
        return None;
    }
    Some(create_sniffed(
        AssetKind::Lua,
        "Scripted Logic Node",
        "📜",
        data,
        filename_hint,
    ))
}

pub(super) fn probe_material(data: &[u8], filename_hint: &str) -> Option<SniffedAsset> {
    let found = (data.len() >= 4 && data[2] == 0x41 && data[1] == 0x06)
        || (data.len() >= 4
            && data[2] == 0x46
            && (data[1] == 0x00
                || (data[1] == 0x46 && matches!(data[0], 0x08 | 0x14 | 0x20))
                || (data[1] == 0x06 && (data[0] == 0x24 || data[0] == 0x32))))
        || (data.len() >= 4 && data[2] == 0x40 && (data[1] == 0x00 || data[1] == 0x59));
    if !found {
        return None;
    }
    // A bare 4-byte float can have bytes 1..3 = 00 00 40 and used to be
    // misclassified as a material (the "Shader Material: export failed"
    // errors on System.psp). Real materials are typed containers with at
    // least one element.
    if data.len() < 16 {
        return None;
    }
    let Ok((_, elements)) = parse_typed_container(data) else {
        return None;
    };
    if elements.is_empty() {
        return None;
    }
    Some(create_sniffed(
        AssetKind::Material,
        "Shader Material",
        "🛠️",
        data,
        filename_hint,
    ))
}

pub(super) fn probe_collision(data: &[u8], filename_hint: &str) -> Option<SniffedAsset> {
    if !filename_hint.to_lowercase().ends_with(".clb")
        || data.starts_with(b"CRL\0")
        || data.windows(4).any(|w| w == b"\x60\x00\x41\x00")
    {
        return None;
    }
    Some(create_sniffed(
        AssetKind::Collision,
        "Collision Boundary (.clb)",
        "🧱",
        data,
        filename_hint,
    ))
}

pub(super) fn probe_environment(data: &[u8], filename_hint: &str) -> Option<SniffedAsset> {
    let found = filename_hint.to_lowercase().ends_with(".env")
        || (data.len() > 13 && data[0] == 0x80 && &data[5..9] == b"\xCC\x0B\x00\x00")
        || data[..data.len().min(1024)]
            .windows(4)
            .any(|w| w == b".env");
    if !found {
        return None;
    }
    Some(create_sniffed(
        AssetKind::Environment,
        "Environment / Sky Profile (.env)",
        "🌌",
        data,
        filename_hint,
    ))
}

pub(super) fn probe_dta(data: &[u8], filename_hint: &str) -> Option<SniffedAsset> {
    let found = filename_hint.to_lowercase().ends_with(".dta")
        || (data.len() > 64
            && crate::engine::container::footer::check_footer(data).is_some()
            && data.len() < 150_000
            && !data.starts_with(b"PRP")
            && !data.starts_with(b"OMP"));
    if !found {
        return None;
    }
    Some(create_sniffed(
        AssetKind::Dta,
        "Lighting Set / Binary Data (.dta)",
        "💡",
        data,
        filename_hint,
    ))
}

pub(super) fn probe_voice_package(data: &[u8], filename_hint: &str) -> Option<SniffedAsset> {
    let hint = filename_hint.to_lowercase();
    let found = hint.ends_with(".debug-vpk")
        || hint.ends_with(".vpk")
        || (data.starts_with(b"RPK\0")
            && data.len() < 50_000
            && data.windows(12).any(|w| w == b"Voice" || w == b"voice"));
    if !found {
        return None;
    }
    Some(create_sniffed(
        AssetKind::VoicePackage,
        "Voice Package Descriptor (.debug-vpk)",
        "🗣️",
        data,
        filename_hint,
    ))
}

pub(super) fn probe_level_map_logic(data: &[u8], filename_hint: &str) -> Option<SniffedAsset> {
    let found = filename_hint.to_lowercase().ends_with(".8ld")
        || (!data.is_empty()
            && (data[..data.len().min(256)]
                .windows(4)
                .any(|w| w == b"\xA7\xA8\x47\x18")
                || data[..data.len().min(256)]
                    .windows(4)
                    .any(|w| w == b"\x72\xCD\xDD\xC4")));
    if !found {
        return None;
    }
    Some(create_sniffed(
        AssetKind::M8ldMap,
        "Level Map Logic Layer (.8ld)",
        "🗺️",
        data,
        filename_hint,
    ))
}

pub(super) fn probe_ui_sprite_collection(data: &[u8], filename_hint: &str) -> Option<SniffedAsset> {
    if !data
        .windows(4)
        .any(|w| w == b"\x60\x00\x41\x00" || w == b"\x78\x00\x41\x00")
    {
        return None;
    }
    Some(create_sniffed(
        AssetKind::UiSprite,
        "UI Sprite Collection (CRL)",
        "🖼️",
        data,
        filename_hint,
    ))
}

pub(super) fn probe_scene_node(data: &[u8], filename_hint: &str) -> Option<SniffedAsset> {
    if &data[0..4] != b"\x4E\x00\x41\x00" {
        return None;
    }
    Some(create_sniffed(
        AssetKind::Generic,
        "Scene Node / Transform",
        "📍",
        data,
        filename_hint,
    ))
}

pub(super) fn probe_xml(data: &[u8], filename_hint: &str) -> Option<SniffedAsset> {
    if !data[..data.len().min(1024)]
        .windows(5)
        .any(|w| w == b"<?xml")
    {
        return None;
    }
    Some(create_sniffed(
        AssetKind::Xml,
        "XML Document",
        "📋",
        data,
        filename_hint,
    ))
}

pub(super) fn probe_parameter(data: &[u8], filename_hint: &str) -> Option<SniffedAsset> {
    if !is_string_list_data(data) && data.len() > 128 {
        return None;
    }
    Some(create_sniffed(
        AssetKind::Parameter,
        "Engine Parameter",
        "⚙️",
        data,
        filename_hint,
    ))
}

/// Catch-all for typed containers that have no dedicated processor yet.
pub(super) fn probe_typed_container(data: &[u8], filename_hint: &str) -> Option<SniffedAsset> {
    let (type_id, _) = parse_typed_container(data).ok()?;
    if type_id == 0 {
        return None;
    }
    Some(create_sniffed(
        AssetKind::TypedContainer,
        "Typed Container",
        "📦",
        data,
        filename_hint,
    ))
}
