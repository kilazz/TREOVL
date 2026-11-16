//! The archive of FaceFX.
//!
//! A `.fxe` file is a tagged object graph. Every object starts with the length
//! prefixed name of its class, a flag word and the number of its properties; the
//! properties follow and may hold nested objects:
//!
//! ```text
//! object := [u32 name_len][name][u16 flags][u32 property_count][properties]
//! string := [u32 len][bytes]
//! ```
//!
//! The file starts with a header that holds the version, the name of the tool that
//! wrote the file and the name of the project:
//!
//! ```text
//! FACE | u32 version | string app | string project | u32 1000 | u16 1 | u32 records
//! ```
//!
//! The version 1700 (the files of Overlord) carries two names, the version 1720 (the
//! files of Overlord II) three of them, so the names are read as long as they look
//! like names.

use anyhow::{Context, Result, bail};

/// The magic every FaceFX file starts with.
pub const FACE_FX_MAGIC: &[u8; 4] = b"FACE";

/// The class of the object that holds the rig of a character.
pub const LINK_FN_PARAMETERS: &[u8] = b"FxLinkFnParameters";

/// The class of the object that holds the clips of an animation set.
pub const ANIM_GROUP: &[u8] = b"FxAnimGroup";

/// The header of a FaceFX archive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FaceFxHeader {
    /// The version of the format, `major * 1000 + minor * 100 + patch * 10 + build`.
    pub version: u32,
    /// The name of the tool that wrote the file.
    pub app: String,
    /// The name of the project the file belongs to.
    pub project: String,
}

/// Reads the header of a FaceFX archive.
pub fn parse_facefx_header(data: &[u8]) -> Result<FaceFxHeader> {
    if data.len() < 12 || &data[..4] != FACE_FX_MAGIC {
        bail!("Not a FaceFX archive");
    }

    let mut off = 4;
    let version = read_u32(data, &mut off);
    let names = read_names(data, &mut off, 3);

    let app = names.first().cloned().unwrap_or_default();
    let project = names.get(1).cloned().unwrap_or_default();

    Ok(FaceFxHeader {
        version,
        app,
        project,
    })
}

/// The names of an animation set.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FaceFxAnimationSet {
    /// The name of the group the clips belong to.
    pub group_name: String,
    /// The name of the actor the rig belongs to.
    pub actor_name: String,
    /// The names of the clips of the set.
    pub clip_names: Vec<String>,
    /// The names of the curves the clips drive.
    pub curve_names: Vec<String>,
}

/// Reads the names of an animation set.
///
/// The clips of a set live in an `FxAnimGroup` object. Its properties are the names of
/// the group, of the actor, of the first clip, of the curves and of the remaining
/// clips. Which of the names are clips and which are curves is not written down, so
/// the names are sorted out by the pattern of a clip name: the game names its lip
/// sync clips `<voice line>@<start>@<length>`.
pub fn parse_facefx_animation_set_names(data: &[u8]) -> Result<FaceFxAnimationSet> {
    let body =
        find_object_body(data, ANIM_GROUP).context("The file does not hold an animation set")?;

    let (names, _) = read_strings(data, body.0, body.1);
    if names.is_empty() {
        bail!("The animation set does not hold any name");
    }

    let group_name = names[0].clone();
    let actor_name = names.get(1).cloned().unwrap_or_default();

    // The properties of the group are the name of the group, the name of the actor,
    // the name of the first clip, the names of the curves and the names of the
    // remaining clips.
    let mut clip_names = Vec::new();
    let mut curve_names = Vec::new();
    let mut rest = names.iter().skip(2);

    if let Some(first_clip) = rest.next() {
        clip_names.push(first_clip.clone());
    }
    for name in rest.by_ref() {
        if is_clip_name(name) {
            clip_names.push(name.clone());
            break;
        }
        curve_names.push(name.clone());
    }
    for name in rest {
        clip_names.push(name.clone());
    }

    Ok(FaceFxAnimationSet {
        group_name,
        actor_name,
        clip_names,
        curve_names,
    })
}

/// Whether a name of an animation set belongs to a clip of the lip sync.
fn is_clip_name(name: &str) -> bool {
    // The game names its clips `<voice line>@<start>@<length>`, the curves are the
    // names of the properties of the face.
    name.matches('@').count() >= 2
}

/// Reads the names the rig of a character is built from.
///
/// The object `FxLinkFnParameters` carries the plain list of the rig: the actor name,
/// the bones of the face rig and the phonemes of the lip sync. The bones are the
/// entries that also appear in the bone palette of the mesh.
pub fn parse_facefx_rig_names(data: &[u8]) -> Vec<String> {
    let Some((body, count)) = find_object_body(data, LINK_FN_PARAMETERS) else {
        return Vec::new();
    };

    let (names, _) = read_strings(data, body, count);
    names
}

/// The body of an object: the offset it starts at and the number of its properties.
fn find_object_body(data: &[u8], class_name: &[u8]) -> Option<(usize, usize)> {
    let marker = find_subslice(data, class_name)?;
    // The name is stored with its length in front of it.
    if marker < 4 {
        return None;
    }
    let name_start = marker - 4;
    let name_len = u32::from_le_bytes(data[name_start..name_start + 4].try_into().ok()?) as usize;
    if name_len != class_name.len() {
        return None;
    }

    // The name is followed by the flag word and the number of properties.
    let mut off = marker + class_name.len();
    if off + 6 > data.len() {
        return None;
    }
    let property_count = u32::from_le_bytes(data[off + 2..off + 6].try_into().ok()?) as usize;
    off += 6;

    Some((off, property_count))
}

/// Reads up to `max` length prefixed strings, returns them and the bytes they use.
fn read_strings(data: &[u8], mut off: usize, max: usize) -> (Vec<String>, usize) {
    let start = off;
    let mut names = Vec::with_capacity(max.min(4096));
    for _ in 0..max {
        let Some(name) = read_string(data, &mut off) else {
            break;
        };
        names.push(name);
    }
    (names, off - start)
}

/// Reads a length prefixed string.
fn read_string(data: &[u8], off: &mut usize) -> Option<String> {
    if *off + 4 > data.len() {
        return None;
    }
    let len = u32::from_le_bytes(data[*off..*off + 4].try_into().ok()?) as usize;
    if len > 4096 || *off + 4 + len > data.len() {
        return None;
    }
    let bytes = &data[*off + 4..*off + 4 + len];
    *off += 4 + len;
    Some(String::from_utf8_lossy(bytes).into_owned())
}

/// Reads the names of the header, as long as they look like names.
fn read_names(data: &[u8], off: &mut usize, max: usize) -> Vec<String> {
    let mut names = Vec::new();
    for _ in 0..max {
        if *off + 4 > data.len() {
            break;
        }
        let len = u32::from_le_bytes(data[*off..*off + 4].try_into().unwrap()) as usize;
        if len > 4096 || *off + 4 + len > data.len() {
            break;
        }
        let bytes = &data[*off + 4..*off + 4 + len];
        let printable = bytes
            .iter()
            .all(|byte| *byte == 0 || byte.is_ascii_graphic() || *byte == b' ');
        if !printable {
            break;
        }
        *off += 4 + len;
        // The length of a name counts the terminator.
        let name = String::from_utf8_lossy(bytes);
        names.push(name.trim_end_matches('\0').to_string());
    }
    names
}

/// Reads a little endian `u32`.
fn read_u32(data: &[u8], off: &mut usize) -> u32 {
    let value = u32::from_le_bytes(data[*off..*off + 4].try_into().unwrap_or_default());
    *off += 4;
    value
}

/// Finds the first occurrence of `needle` in `haystack`.
fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Builds a minimal archive that holds a rig list.
    fn archive_with_rig(names: &[&str]) -> Vec<u8> {
        let mut data = Vec::new();
        data.extend_from_slice(FACE_FX_MAGIC);
        data.extend_from_slice(&1700u32.to_le_bytes());
        data.extend_from_slice(&(9u32).to_le_bytes());
        data.extend_from_slice(b"FaceFX\0\0\0\0");
        data.extend_from_slice(&1000u32.to_le_bytes());
        data.extend_from_slice(&1u16.to_le_bytes());
        data.extend_from_slice(&1u32.to_le_bytes());
        data.extend_from_slice(&26u32.to_le_bytes());
        data.extend_from_slice(&1u32.to_le_bytes());

        data.extend_from_slice(&(LINK_FN_PARAMETERS.len() as u32).to_le_bytes());
        data.extend_from_slice(LINK_FN_PARAMETERS);
        data.extend_from_slice(&0u16.to_le_bytes());
        data.extend_from_slice(&(names.len() as u32).to_le_bytes());
        for name in names {
            data.extend_from_slice(&(name.len() as u32).to_le_bytes());
            data.extend_from_slice(name.as_bytes());
        }
        data
    }

    #[test]
    fn the_header_is_read() {
        let data = archive_with_rig(&["NewActor", "Jaw"]);
        let header = parse_facefx_header(&data).expect("header");
        assert_eq!(header.version, 1700);
        assert_eq!(header.app, "FaceFX");
    }

    #[test]
    fn the_rig_is_read() {
        let data = archive_with_rig(&["NewActor", "Jaw", "Eye_L"]);
        assert_eq!(
            parse_facefx_rig_names(&data),
            vec![
                "NewActor".to_string(),
                "Jaw".to_string(),
                "Eye_L".to_string()
            ]
        );
    }

    #[test]
    fn a_file_without_a_rig_yields_nothing() {
        assert!(parse_facefx_rig_names(b"FACE not a rig").is_empty());
    }

    /// Builds an archive that holds an animation set.
    fn archive_with_set(names: &[&str]) -> Vec<u8> {
        let mut data = Vec::new();
        data.extend_from_slice(FACE_FX_MAGIC);
        data.extend_from_slice(&1720u32.to_le_bytes());
        data.extend_from_slice(&0u32.to_le_bytes());
        data.extend_from_slice(&(9u32).to_le_bytes());
        data.extend_from_slice(b"FaceFX\0\0\0\0");
        data.extend_from_slice(&1000u32.to_le_bytes());
        data.extend_from_slice(&1u16.to_le_bytes());
        data.extend_from_slice(&1u32.to_le_bytes());
        data.extend_from_slice(&26u32.to_le_bytes());
        data.extend_from_slice(&1u32.to_le_bytes());

        data.extend_from_slice(&(ANIM_GROUP.len() as u32).to_le_bytes());
        data.extend_from_slice(ANIM_GROUP);
        data.extend_from_slice(&0u16.to_le_bytes());
        data.extend_from_slice(&(names.len() as u32).to_le_bytes());
        for name in names {
            data.extend_from_slice(&(name.len() as u32).to_le_bytes());
            data.extend_from_slice(name.as_bytes());
        }
        data
    }

    #[test]
    fn the_clips_and_the_curves_are_sorted_out() {
        let data = archive_with_set(&[
            "minionmaster",
            "NewActor",
            "d1_main@100@10",
            "jaw_open",
            "Blink",
            "d1_main@100@20",
        ]);
        let set = parse_facefx_animation_set_names(&data).expect("set");
        assert_eq!(set.group_name, "minionmaster");
        assert_eq!(set.actor_name, "NewActor");
        assert_eq!(
            set.clip_names,
            vec!["d1_main@100@10".to_string(), "d1_main@100@20".to_string()]
        );
        assert_eq!(
            set.curve_names,
            vec!["jaw_open".to_string(), "Blink".to_string()]
        );
    }
}
