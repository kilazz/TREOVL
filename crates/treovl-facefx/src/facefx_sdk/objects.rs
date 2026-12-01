//! Generic tagged `FxObject` serialization.
//!
//! The FACE archive is a relative/tagged object graph: a header, a class
//! registry (7-bit hash buckets), a name table and byte-packed object frames.
//! This module exposes a generic [`FxObject`] model so any object with a known
//! property descriptor can be read and written. The descriptors for the
//! shipped animation-set classes are provided by [`known_classes`].
//!
//! Absolute offsets never appear in the format; class references are hash
//! buckets and name references are 0-based indices, so serialization is a
//! pure concatenation of tagged records.

use crate::facefx_container::{FxClassEntry, fx_hash, write_facefx_container};
use serde::{Deserialize, Serialize};

/// A generic property value in an FxObject frame.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum FxValue {
    U32(u32),
    I32(i32),
    F32(f32),
    /// A 0-based index into the FXE name table.
    Name(u32),
    /// A reference to another object (`0xFFFFFFFF` = null).
    ObjectRef(u32),
    Bytes(Vec<u8>),
    Array(Vec<FxValue>),
}

impl FxValue {
    pub fn to_le_bytes(&self, out: &mut Vec<u8>) {
        match self {
            Self::U32(v) => out.extend_from_slice(&v.to_le_bytes()),
            Self::I32(v) => out.extend_from_slice(&v.to_le_bytes()),
            Self::F32(v) => out.extend_from_slice(&v.to_le_bytes()),
            Self::Name(v) | Self::ObjectRef(v) => out.extend_from_slice(&v.to_le_bytes()),
            Self::Bytes(b) => out.extend_from_slice(b),
            Self::Array(items) => {
                out.extend_from_slice(&(items.len() as u32).to_le_bytes());
                for item in items {
                    item.to_le_bytes(out);
                }
            }
        }
    }
}

/// A generic FxObject: class name, version and an ordered property list.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FxObject {
    pub class: String,
    pub version: u16,
    pub properties: Vec<FxValue>,
}

/// The class descriptors shipped in O1/O2 animation-set FXE files.
pub fn known_classes() -> Vec<FxClassEntry> {
    crate::facefx_container::minimal_animation_classes()
}

/// Reads the class registry of an FXE: `(hashBucket, count, name, version)`.
pub fn read_class_registry(data: &[u8]) -> Vec<(u32, u32, String, u16)> {
    let mut out = Vec::new();
    if data.len() < 0x30 || &data[..4] != b"FACE" {
        return out;
    }
    // Header: magic(4) version(4) endian(4), then app/project strings.
    let mut o = 0x0Cusize;
    // Skip app + project strings (each [u32 len][bytes], NUL included).
    for _ in 0..2 {
        if o + 4 > data.len() {
            return out;
        }
        let len = u32::from_le_bytes([data[o], data[o + 1], data[o + 2], data[o + 3]]) as usize;
        o += 4 + len;
    }
    // u32 1000, u16 1, u32 classCount.
    if o + 10 > data.len() {
        return out;
    }
    o += 6;
    let count = u32::from_le_bytes([data[o], data[o + 1], data[o + 2], data[o + 3]]) as usize;
    o += 4;
    for _ in 0..count {
        if o + 12 > data.len() {
            break;
        }
        let bucket = u32::from_le_bytes([data[o], data[o + 1], data[o + 2], data[o + 3]]);
        let bucket_count =
            u32::from_le_bytes([data[o + 4], data[o + 5], data[o + 6], data[o + 7]]);
        let name_len = u32::from_le_bytes([
            data[o + 8],
            data[o + 9],
            data[o + 10],
            data[o + 11],
        ]) as usize;
        o += 12;
        if o + name_len + 2 > data.len() {
            break;
        }
        let name = String::from_utf8_lossy(&data[o..o + name_len]).into_owned();
        o += name_len;
        let version = u16::from_le_bytes([data[o], data[o + 1]]);
        o += 2;
        // Re-read and verify the hash bucket against our implementation.
        debug_assert_eq!(bucket, fx_hash(&name) & 0x7f);
        out.push((bucket, bucket_count, name, version));
    }
    out
}

/// Serializes a set of generic objects into a complete FACE archive.
pub fn write_objects(
    version: u32,
    app: &str,
    project: &str,
    names: &[String],
    objects: &[FxObject],
) -> Vec<u8> {
    let mut classes: Vec<FxClassEntry> = objects
        .iter()
        .map(|o| FxClassEntry {
            name: o.class.clone(),
            version: o.version,
        })
        .collect();
    // Deduplicate by name (names are unique in the registry).
    classes.sort_by(|a, b| a.name.cmp(&b.name));
    classes.dedup_by(|a, b| a.name == b.name);
    let mut out = write_facefx_container(version, app, project, &classes, names);
    for object in objects {
        for prop in &object.properties {
            prop.to_le_bytes(&mut out);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn class_registry_matches_shipped_file() {
        let path =
            r"E:\Games\SteamLibrary\steamapps\common\Overlord II\Resources\FaceFX\borius.fxe";
        let Ok(data) = std::fs::read(path) else {
            return;
        };
        let registry = read_class_registry(&data);
        assert_eq!(registry.len(), 7, "shipped animation-set FXE has 7 classes");
        assert!(registry.iter().any(|r| r.2 == "FxAnimSet" && r.3 == 0));
        assert!(registry.iter().any(|r| r.2 == "FxAnim" && r.3 == 6));
    }

    #[test]
    fn generic_object_write_roundtrip() {
        let names = vec!["actor".to_string(), "clip".to_string()];
        let objects = vec![FxObject {
            class: "FxAnimSet".into(),
            version: 0,
            properties: vec![
                FxValue::U32(1),
                FxValue::U32(0),
                FxValue::U32(1),
                FxValue::Name(1),
                FxValue::ObjectRef(0xFFFF_FFFF),
            ],
        }];
        let bytes = write_objects(1720, "app", "proj", &names, &objects);
        assert_eq!(&bytes[..4], b"FACE");
        let registry = read_class_registry(&bytes);
        assert_eq!(registry.len(), 1);
        assert_eq!(registry[0].2, "FxAnimSet");
    }
}
