use super::parse_typed_container;
use crate::engine::format::magic;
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

/// Identity information from `named_map.json` (tag20/tag21), used when the
/// binary layout alone is ambiguous — e.g. collision boundaries and font
/// archives both start with `CRL\0`, but their identity kind differs.
#[derive(Debug, Clone, Default)]
pub struct IdentityHint {
    pub category: String,
    pub key: String,
    pub kind: String,
}

/// Sniff with an optional identity hint. Identity wins for collision/proxy;
/// everything else keeps the existing binary heuristics.
pub fn sniff_asset_with_identity(
    data: &[u8],
    filename_hint: &str,
    identity: Option<&IdentityHint>,
) -> SniffedAsset {
    if let Some(hint) = identity {
        let haystack = format!("{} {} {}", hint.category, hint.key, hint.kind).to_lowercase();
        if haystack.contains("collision") || haystack.contains("proxy") {
            return create_sniffed(
                AssetKind::Collision,
                "Collision Boundary (.clb)",
                "🧱",
                data,
                filename_hint,
            );
        }
    }
    sniff_asset(data, filename_hint)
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
    // The embedded tag20/tag21 name is the developer-facing identity. Showing
    // the storage chunk id beside it made the workspace look like raw chunks.
    let display_name = match extracted_name {
        Some(name) => {
            if kind == AssetKind::Xml && !name.to_lowercase().ends_with(".xml") {
                format!("{name}.xml")
            } else {
                name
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

/// Thin adapter: every embedded-name heuristic lives in `embedded_name_hint`.
/// Only the two placeholder values are rejected here.
fn extract_internal_strings(data: &[u8]) -> Option<String> {
    crate::engine::assets::embedded_name_hint(data).filter(|s| s != "noname" && s != "Item")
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
    fn nested_embedded_name_is_used_as_display_name() {
        let inner = crate::engine::assets::build_typed_container(
            0x0073_0034,
            &[(
                21,
                crate::engine::format::write_length_prefixed_string("[OBSOLETE] Shield (Shield)"),
            )],
        );
        let leaf = crate::engine::assets::build_typed_container(0x0073_0034, &[(1, inner)]);
        let sniffed = sniff_asset(&leaf, "chunk_0178_id0xAE");
        assert!(
            sniffed.display_name.contains("OBSOLETE"),
            "unexpected display name: {}",
            sniffed.display_name
        );
    }

    #[test]
    fn identity_hint_wins_for_collision() {
        let data = [0u8; 128];
        let hint = IdentityHint {
            category: "[COLLISION]".into(),
            key: "[COLLISION]0\\0".into(),
            kind: "Collision Boundary (.clb)".into(),
        };
        assert_eq!(
            sniff_asset_with_identity(&data, "chunk_0123_id0x0.bin", Some(&hint)).kind,
            AssetKind::Collision
        );
        // Without identity the same bytes stay generic.
        assert_ne!(
            sniff_asset(&data, "chunk_0123_id0x0.bin").kind,
            AssetKind::Collision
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
