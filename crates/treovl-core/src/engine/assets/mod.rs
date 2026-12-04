// 1. Core / Foundation
pub mod animation;
pub mod attachment;
pub mod character;
pub mod collision;
pub mod field_schema;
pub mod geometry;
pub mod handle;
pub mod mesh;
pub mod object;
pub mod projectile;
pub mod raw_decode;
pub mod shader;
pub mod socket;

// 2. Logic & Scripting
pub mod logic;
pub mod save;

// 3. Media & Resources
pub mod media;

// 4. UI Layouts & Graphics
pub mod ui;

// 5. World & Environment
pub mod world;

// 6. System & Handlers
pub mod codec;
pub mod sniffer;
pub mod xml;

// Flat re-exports: every parser stays reachable as `assets::<name>` regardless of
// the group it lives in.
pub use geometry::*;
pub use handle::*;
pub use logic::{event, localization, lua, m8ld, parameter, spf, vfx};
pub use media::{
    audio, audio_decode, facefx, facefx_animation, facefx_archive, material, texture, video,
    video_decode, video_encode, vpk,
};
pub use socket::*;
pub use ui::{cptx, font, layout, ui_sprite};
pub use world::{dta, environment, map, terrain, terrain_palette};

// ---------------------------------------------------------------------------
// Adding a new asset format
// ---------------------------------------------------------------------------
//
// There is no plugin registry - the dispatch is explicit, which keeps the data flow
// visible and the compiler in charge of exhaustiveness. A new format touches these
// places:
//
// 1. `sniffer.rs`   - add the variant to `asset_kinds!` and a probe heuristic in
//                      `sniff_asset`.
// 2. `codec.rs`     - add the import arm to `reencode_asset_to_chunk`.
// 3. `service.rs`   - add the export/import wrappers used by the GUI.
// 4. `processors/`  - add the processor that writes the asset into `edit/`.
// 5. `gui/worker/inspectors.rs` - add the inspector that shows the edited JSON.
//
// The numeric kind id is what the Slint UI uses to pick an inspector, so it has to
// stay stable once shipped.

// Chunk/typed container helpers live in `treovl-base` so `treovl-facefx` can
// use them without depending on core. Re-exported to keep all existing paths.
pub use treovl_base::{
    ChunkElement, build_chunk_from_elements, build_chunk_from_elements_with_endian,
    build_typed_container, build_typed_container_with_endian, parse_chunk_elements,
    parse_typed_container,
};

/// The single name resolver for every leaf. Derived on demand from the binary
/// itself — nothing is stored, and no other module implements its own copy.
///
/// Tiers, in priority order:
/// 1. Top-level strings: path-like first, then tag 25 (engine display name),
///    then the longest plain string.
/// 2. Nested typed containers / chunk elements (the `[OBSOLETE]` FX leaves).
/// 3. A bare length-prefixed string as the whole leaf (locale/version values).
/// 4. Raw byte scan for known file extensions and bracketed addresses.
pub fn embedded_name_hint(data: &[u8]) -> Option<String> {
    let mut candidates: Vec<String> = Vec::new();
    let mut tag25: Option<String> = None;
    if let Ok((_, elements)) = parse_typed_container(data) {
        for (tag, payload) in &elements {
            if *tag == 25 {
                tag25 = name_from(payload, 3, false);
            }
            collect_name(payload, &mut candidates);
        }
    } else if let Ok((_, elements)) = parse_chunk_elements(data) {
        for (_, payload) in elements {
            collect_name(&payload, &mut candidates);
        }
    }
    if let Some(name) = pathlike(&candidates) {
        return Some(name);
    }
    if let Some(name) = tag25 {
        return Some(name);
    }
    if let Some(name) = longest(&candidates) {
        return Some(name);
    }

    let mut nested: Vec<String> = Vec::new();
    if let Ok((_, elements)) = parse_typed_container(data) {
        for (_, payload) in elements {
            collect_name_recursive(&payload, 0, &mut nested);
        }
    } else if let Ok((_, elements)) = parse_chunk_elements(data) {
        for (_, payload) in elements {
            collect_name_recursive(&payload, 0, &mut nested);
        }
    }
    if let Some(name) = prefer_name(&nested) {
        return Some(name);
    }

    collect_short_name(data, &mut candidates);
    if let Some(name) = prefer_name(&candidates) {
        return Some(name);
    }

    scan_raw_name(data)
}

fn pathlike(candidates: &[String]) -> Option<String> {
    candidates
        .iter()
        .find(|s| s.contains('\\') || s.contains('/') || s.contains('.'))
        .cloned()
}

fn longest(candidates: &[String]) -> Option<String> {
    candidates.iter().max_by_key(|s| s.len()).cloned()
}

fn prefer_name(candidates: &[String]) -> Option<String> {
    pathlike(candidates).or_else(|| longest(candidates))
}

fn collect_name(payload: &[u8], out: &mut Vec<String>) {
    if let Some(name) = name_from(payload, 3, false) {
        out.push(name);
    }
}

fn collect_short_name(payload: &[u8], out: &mut Vec<String>) {
    if let Some(name) = name_from(payload, 2, false) {
        out.push(name);
    }
}

fn name_from(payload: &[u8], min_len: usize, bracket_display: bool) -> Option<String> {
    let s = crate::engine::format::read_length_prefixed_string(payload)?;
    // `[15]0\1` and `[None]` are addresses, not names. `[OBSOLETE] Shield`
    // is a real display name; allow it only in the nested-container tier.
    let bracket_ok = if bracket_display {
        !s.starts_with('[') || (s.contains(' ') && s.chars().any(|c| c.is_ascii_alphabetic()))
    } else {
        !s.starts_with('[')
    };
    let valid = s.len() >= min_len
        && s.len() <= 120
        && bracket_ok
        && s.chars().all(|c| c.is_ascii_graphic() || c == ' ');
    valid.then_some(s)
}

fn collect_name_recursive(payload: &[u8], depth: u8, out: &mut Vec<String>) {
    if let Some(name) = name_from(payload, 3, true) {
        out.push(name);
    }
    if depth >= 3 {
        return;
    }
    if let Ok((_, elements)) = parse_typed_container(payload) {
        for (_, child) in elements {
            collect_name_recursive(&child, depth + 1, out);
        }
    } else if let Ok((_, elements)) = parse_chunk_elements(payload) {
        for (_, child) in elements {
            collect_name_recursive(&child, depth + 1, out);
        }
    }
}

/// Last resort: strings embedded in raw byte runs, e.g. texture paths.
fn scan_raw_name(data: &[u8]) -> Option<String> {
    const EXTS: &[&str] = &[
        ".dds",
        ".wav",
        ".tga",
        ".xml",
        ".clb",
        ".env",
        ".dta",
        ".debug-vpk",
        ".vpk",
        ".8ld",
        ".fxe",
        ".fxa",
        ".map",
        ".fpa",
        ".fva",
    ];
    let slice = &data[..data.len().min(4096)];
    let mut best = None;
    let mut i = 0;
    while i + 8 <= slice.len() {
        let len = u32::from_le_bytes(slice[i..i + 4].try_into().unwrap_or_default()) as usize;
        if (3..=120).contains(&len) && i + 4 + len <= slice.len() {
            let text = &slice[i + 4..i + 4 + len];
            if text.iter().all(|&b| (0x20..=0x7E).contains(&b)) {
                let clean = std::str::from_utf8(text).unwrap_or_default().trim();
                let lower = clean.to_lowercase();
                if EXTS.iter().any(|ext| lower.ends_with(ext)) {
                    return Some(clean.to_string());
                }
                if (clean.starts_with('[') && clean.contains(']'))
                    || (best.is_none() && clean.len() >= 3 && clean != "17040")
                {
                    best = Some(clean.to_string());
                }
            }
        }
        i += 1;
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::format::write_length_prefixed_string;

    #[test]
    fn top_level_names_keep_priority() {
        let outer = build_typed_container(
            0x0046_0001,
            &[
                (21, write_length_prefixed_string("Burning_Head_Normal")),
                (62, write_length_prefixed_string("VS\\Shadow.fva")),
            ],
        );
        assert_eq!(
            embedded_name_hint(&outer).as_deref(),
            Some("VS\\Shadow.fva")
        );
    }

    #[test]
    fn nested_container_name_is_found() {
        let inner = build_typed_container(
            0x0073_0034,
            &[
                (20, write_length_prefixed_string("[15]5\\40")),
                (
                    21,
                    write_length_prefixed_string("[OBSOLETE] Shield (Shield)"),
                ),
            ],
        );
        let outer = build_typed_container(0x0073_0034, &[(1, inner)]);
        // The tier-2 name has to survive the `starts_with('[')` filter, so the
        // address is skipped and the display name wins.
        assert_eq!(
            embedded_name_hint(&outer).as_deref(),
            Some("[OBSOLETE] Shield (Shield)")
        );
    }

    #[test]
    fn bare_length_prefixed_string_is_found() {
        let leaf = write_length_prefixed_string("15");
        assert_eq!(embedded_name_hint(&leaf).as_deref(), Some("15"));
    }
}
