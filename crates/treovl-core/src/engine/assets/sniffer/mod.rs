use super::parse_typed_container;
use crate::engine::format::{magic, read_length_prefixed_string};
use serde::{Deserialize, Serialize};

/// Defines the asset kinds together with their stable numeric ids.
///
/// The id is what the UI uses to pick an inspector, so it has to stay stable and
/// unique. Listing the variants in one macro keeps the enum and both conversion
/// directions in sync - adding a kind is a single line, and the round trip is
/// covered by a test.
macro_rules! asset_kinds {
    ($( $variant:ident = $id:literal ),* $(,)?) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
        pub enum AssetKind {
            $( $variant = $id ),*
        }

        impl From<AssetKind> for i32 {
            fn from(kind: AssetKind) -> Self {
                kind as i32
            }
        }

        impl TryFrom<i32> for AssetKind {
            type Error = ();

            fn try_from(value: i32) -> Result<Self, Self::Error> {
                match value {
                    $( $id => Ok(AssetKind::$variant), )*
                    _ => Err(()),
                }
            }
        }

        /// Every asset kind, in id order.
        pub const ALL_ASSET_KINDS: &[AssetKind] = &[ $( AssetKind::$variant ),* ];
    };
}

asset_kinds! {
    Texture = 0,
    Audio = 1,
    Material = 2,
    Mesh = 3,
    Lua = 4,
    Generic = 5,
    UI = 6,
    Object = 7,
    Animation = 8,
    TerrainPalette = 9,
    Collision = 10,
    Environment = 11,
    M8ldMap = 12,
    UiSprite = 13,
    Dta = 14,
    VoicePackage = 15,
    Attachment = 16,
    FaceFx = 17,
    Character = 18,
    Event = 19,
    Xml = 20,
    Parameter = 21,
    Vfx = 22,
    Font = 23,
    Behavior = 24,
    Projectile = 25,
    TypedContainer = 26,
}

impl AssetKind {
    /// The numeric id the UI uses to pick an inspector for this kind.
    #[inline]
    pub fn to_ui_kind_id(&self) -> i32 {
        i32::from(*self)
    }
}

pub struct SniffedAsset {
    pub kind: AssetKind,
    pub kind_name: &'static str,
    pub icon: &'static str,
    pub display_name: String,
}

fn is_string_list_data(data: &[u8]) -> bool {
    if data.len() < 8 {
        return false;
    }
    let count = u32::from_le_bytes(data[0..4].try_into().unwrap_or_default()) as usize;
    if count == 0 || count > 100 {
        return false;
    }
    let mut pos = 4;
    for _ in 0..count {
        if pos + 4 > data.len() {
            return false;
        }
        let len = u32::from_le_bytes(data[pos..pos + 4].try_into().unwrap_or_default()) as usize;
        pos += 4;
        if len == 0 || pos + len > data.len() {
            return false;
        }
        let slice = &data[pos..pos + len];
        if !slice.iter().all(|&b| (0x20..=0x7E).contains(&b)) {
            return false;
        }
        pos += len;
    }
    pos == data.len()
}

fn is_audio_container(data: &[u8]) -> bool {
    if data.starts_with(magic::AUDIO_WAV) || data.starts_with(b"RIFF") {
        return true;
    }
    if let Ok((_, elements)) = parse_typed_container(data) {
        for (id, d) in elements {
            if (id == 22 || id == 30) && (d.starts_with(magic::AUDIO_WAV) || d.starts_with(b"RIFF"))
            {
                return true;
            }
        }
    }
    false
}

mod probes;

use probes::Probe;

/// The probes in priority order - the first one that recognises the chunk wins.
fn probes() -> &'static [Probe] {
    &[
        probes::probe_audio,
        probes::probe_exact_headers,
        probes::probe_object,
        probes::probe_character,
        probes::probe_attachment,
        probes::probe_projectile,
        probes::probe_facefx,
        probes::probe_vfx,
        probes::probe_lua,
        probes::probe_material,
        probes::probe_collision,
        probes::probe_environment,
        probes::probe_dta,
        probes::probe_voice_package,
        probes::probe_level_map_logic,
        probes::probe_ui_sprite_collection,
        probes::probe_scene_node,
        probes::probe_xml,
        probes::probe_parameter,
        probes::probe_typed_container,
    ]
}

/// Recognises the format of a chunk.
pub fn sniff_asset(data: &[u8], filename_hint: &str) -> SniffedAsset {
    if data.len() < 4 {
        return create_sniffed(
            AssetKind::Parameter,
            "Scalar Parameter",
            "??",
            data,
            filename_hint,
        );
    }

    for probe in probes() {
        if let Some(found) = probe(data, filename_hint) {
            return found;
        }
    }

    create_sniffed(
        AssetKind::Generic,
        "Triumph Binary Container",
        "??",
        data,
        filename_hint,
    )
}
fn create_sniffed(
    kind: AssetKind,
    kind_name: &'static str,
    icon: &'static str,
    data: &[u8],
    filename_hint: &str,
) -> SniffedAsset {
    let extracted_name = extract_internal_strings(data);
    let display_name = match extracted_name {
        Some(name) => {
            if kind == AssetKind::Xml && !name.to_lowercase().ends_with(".xml") {
                format!("{}.xml ({})", name, filename_hint)
            } else {
                format!("{} ({})", name, filename_hint)
            }
        }
        None => filename_hint.to_string(),
    };

    SniffedAsset {
        kind,
        kind_name,
        icon,
        display_name,
    }
}

fn extract_internal_strings(data: &[u8]) -> Option<String> {
    if let Ok((_, elements)) = parse_typed_container(data) {
        if let Some((_, chunk25)) = elements.iter().find(|(id, _)| *id == 25)
            && let Some(s) = read_length_prefixed_string(chunk25)
            && !s.is_empty()
            && !s.starts_with('[')
        {
            return Some(s);
        }
        if let Some((_, chunk21)) = elements.iter().find(|(id, _)| *id == 21)
            && let Some(s) = read_length_prefixed_string(chunk21)
            && !s.is_empty()
            && !s.starts_with('[')
            && s != "noname"
            && s != "Item"
        {
            return Some(s);
        }
    }

    let scan_limit = data.len().min(4096);
    let header_slice = &data[..scan_limit];

    let mut best_candidate = None;
    let mut i = 0;

    while i + 8 <= header_slice.len() {
        let len =
            u32::from_le_bytes(header_slice[i..i + 4].try_into().unwrap_or_default()) as usize;
        if (3..=120).contains(&len) && i + 4 + len <= header_slice.len() {
            let slice = &header_slice[i + 4..i + 4 + len];
            if slice.iter().all(|&b| (0x20..=0x7E).contains(&b)) {
                let clean = std::str::from_utf8(slice).unwrap_or_default().trim();
                if clean.ends_with(".dds")
                    || clean.ends_with(".wav")
                    || clean.ends_with(".tga")
                    || clean.ends_with(".xml")
                    || clean.ends_with(".clb")
                    || clean.ends_with(".env")
                    || clean.ends_with(".dta")
                    || clean.ends_with(".debug-vpk")
                    || clean.ends_with(".vpk")
                    || clean.ends_with(".8ld")
                    || clean.ends_with(".fxe")
                    || clean.ends_with(".fxa")
                    || clean.ends_with(".map")
                {
                    return Some(clean.to_string());
                }
                if (clean.starts_with('[') && clean.contains(']'))
                    || (best_candidate.is_none() && clean.len() >= 3 && clean != "17040")
                {
                    best_candidate = Some(clean.to_string());
                }
            }
        }
        i += 1;
    }

    best_candidate
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn bare_float_is_not_a_material() {
        // 0x40400000 = 3.0f. Bytes 1..3 are 00 00 40, which used to satisfy
        // probe_material's loose type-id check and produced "export failed".
        let data = 3.0f32.to_le_bytes();
        assert_ne!(
            sniff_asset(&data, "chunk_1618_id0x2D").kind,
            AssetKind::Material
        );
        assert_eq!(
            sniff_asset(&data, "chunk_1618_id0x2D").kind,
            AssetKind::Parameter
        );
    }

    #[test]
    fn every_kind_has_a_unique_id() {
        let mut seen = HashSet::new();
        for kind in ALL_ASSET_KINDS {
            let id = kind.to_ui_kind_id();
            assert!(seen.insert(id), "duplicate kind id {id}");
        }
    }

    #[test]
    fn kind_ids_round_trip() {
        for kind in ALL_ASSET_KINDS {
            let id = kind.to_ui_kind_id();
            let decoded = AssetKind::try_from(id)
                .unwrap_or_else(|_| panic!("{kind:?} (id {id}) cannot be decoded back"));
            assert_eq!(decoded, *kind, "kind id {id} decodes to the wrong kind");
        }
    }

    #[test]
    fn all_kinds_are_listed() {
        // The list is the single source of truth, so a new variant has to appear here.
        assert_eq!(ALL_ASSET_KINDS.len(), 27);
        assert_eq!(ALL_ASSET_KINDS[0], AssetKind::Texture);
        assert_eq!(
            ALL_ASSET_KINDS[ALL_ASSET_KINDS.len() - 1],
            AssetKind::TypedContainer
        );
    }

    #[test]
    fn unknown_ids_are_rejected() {
        assert!(AssetKind::try_from(-1).is_err());
        assert!(AssetKind::try_from(27).is_err());
        assert!(AssetKind::try_from(9999).is_err());
    }
}
