//! Writer for the FaceFX `.fxe` (FACE archive) container, from scratch.
//!
//! Reverse-engineered from FaceFXDLL.dll: header `0x10007710`, class registry
//! `0x10008CF0`, hash `0x10008350`, name-table serializer `0x10015E30`.
//! The format is fully relative/tagged — no absolute offsets. The complete
//! file layout was validated by reconstructing `borius.fxe` byte-for-byte
//! (17,188 bytes) from a structured parse using the recipe below.
//!
//! ```text
//! "FACE" u32 version u32 endian=0
//! [u32 len][app+NUL] [u32 len][project+NUL]
//! u32 1000 u16 1 u32 classCount
//!   × [u32 hashBucket][u32 1][u32 nameLen][ASCII name][u16 classVersion]
//!     (records sorted by hashBucket ascending)
//! u32 nameCount × [u32 len][ASCII]   (no NUL / padding)
//! u64 0                               (8 trailing zeros)
//! FxAnimSet: u32 setIdx=1 u32 groupIdx=0 u32 animCount
//!   × FxAnim: u32 nameIdx u32 curveCount
//!       × [u32 curveNameIdx][u32 0]
//!       u32 keyCount × [f32 time][f32 value][f32 inTan][f32 outTan]
//!       u32 arrayLen(=curveCount) × u32 perCurveCount
//!       [f32 f1=0.16][f32 f2=0.22][u32 0][u32 0][u32 0][u32 FFFFFFFF]
//! ```

use crate::facefx_archive::FACE_FX_MAGIC;

/// Hash used for class-registry buckets: `h = 5381; h = 33*h + (i8)c`.
pub fn fx_hash(name: &str) -> u32 {
    let mut h = 0x1505u32;
    for &b in name.as_bytes() {
        let c = b as i8 as i32; // signed char
        h = h.wrapping_mul(0x21).wrapping_add(c as u32);
    }
    h
}

/// One class registry entry.
#[derive(Debug, Clone, PartialEq)]
pub struct FxClassEntry {
    pub name: String,
    pub version: u16,
}

/// The seven classes shipped in an animation-set FXE, sorted by
/// `fx_hash(name) & 0x7f` (ascending) as the writer emits them. `FxAnimGroup`
/// is included even though group data is optional, to match shipped files
/// byte-for-byte.
pub fn minimal_animation_classes() -> Vec<FxClassEntry> {
    let mut classes = vec![
        FxClassEntry {
            name: "FxObject".into(),
            version: 0,
        },
        FxClassEntry {
            name: "FxAnim".into(),
            version: 6,
        },
        FxClassEntry {
            name: "FxAnimSet".into(),
            version: 0,
        },
        FxClassEntry {
            name: "FxNamedObject".into(),
            version: 0,
        },
        FxClassEntry {
            name: "FxName".into(),
            version: 1,
        },
        FxClassEntry {
            name: "FxAnimCurve".into(),
            version: 1,
        },
        FxClassEntry {
            name: "FxAnimGroup".into(),
            version: 0,
        },
    ];
    classes.sort_by_key(|c| fx_hash(&c.name) & 0x7f);
    classes
}

/// Writes a FACE archive prefix: header + class registry + name table + the
/// 8 trailing zero bytes that precede object data.
pub fn write_facefx_container(
    version: u32,
    app: &str,
    project: &str,
    classes: &[FxClassEntry],
    names: &[String],
) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(FACE_FX_MAGIC);
    out.extend_from_slice(&version.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes()); // endian flag: 0 = little-endian

    // Strings: [u32 len = strlen+1][ASCII + NUL]
    for s in [app, project] {
        let bytes = s.as_bytes();
        out.extend_from_slice(&((bytes.len() + 1) as u32).to_le_bytes());
        out.extend_from_slice(bytes);
        out.push(0);
    }

    out.extend_from_slice(&1000u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // class-registry format flag

    // Class registry: entries grouped/sorted by hash bucket ascending.
    let mut sorted: Vec<&FxClassEntry> = classes.iter().collect();
    sorted.sort_by_key(|c| fx_hash(&c.name) & 0x7f);
    out.extend_from_slice(&(sorted.len() as u32).to_le_bytes());
    for c in sorted {
        let hb = fx_hash(&c.name) & 0x7f;
        out.extend_from_slice(&hb.to_le_bytes());
        out.extend_from_slice(&1u32.to_le_bytes()); // bucketCount
        let nb = c.name.as_bytes();
        out.extend_from_slice(&(nb.len() as u32).to_le_bytes());
        out.extend_from_slice(nb);
        out.extend_from_slice(&c.version.to_le_bytes());
    }

    // Name table: [u32 len][ASCII bytes] × count, NO NUL / padding.
    out.extend_from_slice(&(names.len() as u32).to_le_bytes());
    for n in names {
        let b = n.as_bytes();
        out.extend_from_slice(&(b.len() as u32).to_le_bytes());
        out.extend_from_slice(b);
    }

    // 8 trailing zeros before object data (verified on all shipped O2 FXE).
    out.extend_from_slice(&0u64.to_le_bytes());
    out
}

/// One 16-byte keyframe: `{time, value, in_tangent, out_tangent}`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FxKeyframe {
    pub time: f32,
    pub value: f32,
    pub in_tan: f32,
    pub out_tan: f32,
}

/// One animation/clip: a name index and its curves. Each curve carries a
/// name index and its keyframes; the writer flattens all keys in curve order
/// and emits the per-curve counts automatically.
#[derive(Debug, Clone, PartialEq)]
pub struct FxAnim {
    pub name_idx: u32,
    pub curves: Vec<(u32, Vec<FxKeyframe>)>,
}

/// Writes a complete animation-set FXE from scratch.
pub fn write_animation_fxe(
    version: u32,
    app: &str,
    project: &str,
    names: &[String],
    set_idx: u32,
    group_idx: u32,
    anims: &[FxAnim],
) -> Vec<u8> {
    let classes = minimal_animation_classes();
    let mut out = write_facefx_container(version, app, project, &classes, names);

    // FxAnimSet header.
    out.extend_from_slice(&set_idx.to_le_bytes());
    out.extend_from_slice(&group_idx.to_le_bytes());
    out.extend_from_slice(&(anims.len() as u32).to_le_bytes());

    for anim in anims {
        out.extend_from_slice(&anim.name_idx.to_le_bytes());
        out.extend_from_slice(&(anim.curves.len() as u32).to_le_bytes());
        // Curve name-index pairs: [curveNameIdx][0].
        for (name_idx, _) in &anim.curves {
            out.extend_from_slice(&name_idx.to_le_bytes());
            out.extend_from_slice(&0u32.to_le_bytes());
        }
        // Flattened keys in curve order.
        let key_count: usize = anim.curves.iter().map(|(_, k)| k.len()).sum();
        out.extend_from_slice(&(key_count as u32).to_le_bytes());
        for (_, keys) in &anim.curves {
            for k in keys {
                for v in [k.time, k.value, k.in_tan, k.out_tan] {
                    out.extend_from_slice(&v.to_le_bytes());
                }
            }
        }
        // arrayLen == curveCount, then per-curve key counts.
        out.extend_from_slice(&(anim.curves.len() as u32).to_le_bytes());
        for (_, keys) in &anim.curves {
            out.extend_from_slice(&(keys.len() as u32).to_le_bytes());
        }
        // 24-byte trailer: f1=0.16, f2=0.22, three zeros, FFFFFFFF.
        out.extend_from_slice(&0.16f32.to_le_bytes());
        out.extend_from_slice(&0.22f32.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&0xFFFF_FFFFu32.to_le_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_matches_shipped_class_buckets() {
        assert_eq!(fx_hash("FxObject") & 0x7f, 26);
        assert_eq!(fx_hash("FxAnim") & 0x7f, 72);
        assert_eq!(fx_hash("FxAnimSet") & 0x7f, 84);
        assert_eq!(fx_hash("FxNamedObject") & 0x7f, 95);
        assert_eq!(fx_hash("FxName") & 0x7f, 100);
        assert_eq!(fx_hash("FxAnimCurve") & 0x7f, 109);
        assert_eq!(fx_hash("FxAnimGroup") & 0x7f, 117);
    }

    #[test]
    fn container_header_matches_shipped_file() {
        let path =
            r"E:\Games\SteamLibrary\steamapps\common\Overlord II\Resources\FaceFX\borius.fxe";
        let Ok(d) = std::fs::read(path) else {
            return;
        };
        let classes = minimal_animation_classes();
        let (names, _) = crate::facefx_archive::parse_facefx_name_table(&d)
            .expect("name table");
        let built =
            write_facefx_container(1720, "Triumph Studios", "Overlord II", &classes, &names);
        let common = built
            .iter()
            .zip(d.iter())
            .take_while(|(a, b)| a == b)
            .count();
        assert_eq!(
            common,
            built.len(),
            "header/registry/name table must match shipped FXE"
        );
        assert!(
            common >= 0x330,
            "expected match through name table (0x330), got {common:#x}"
        );
    }

    /// Mass validation: every shipped O2 animation-set FXE must survive a full
    /// structured parse + from-scratch reserialize byte-for-byte.
    #[test]
    fn all_shipped_animation_sets_roundtrip_byte_exact() {
        let dir = r"E:\Games\SteamLibrary\steamapps\common\Overlord II\Resources\FaceFX";
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        let mut checked = 0usize;
        let mut failures = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if !name.ends_with(".fxe") || name.contains("_face") {
                continue;
            }
            let Ok(d) = std::fs::read(&path) else {
                continue;
            };
            if d.len() < 8 || &d[..4] != b"FACE" {
                continue;
            }
            let ver = u32::from_le_bytes(d[4..8].try_into().unwrap());
            if ver != 1720 && ver != 1700 {
                continue;
            }
            let Some((names, _)) =
                crate::facefx_archive::parse_facefx_name_table(&d)
            else {
                continue;
            };
            let clips =
                crate::facefx_archive::parse_clip_segments(&d, names.len());
            if clips.is_empty() {
                continue;
            }
            // Build FxAnim structures from the parsed clip segments.
            let u32at = |o: usize| u32::from_le_bytes(d[o..o + 4].try_into().unwrap());
            let mut anims = Vec::new();
            for c in &clips {
                let mut curves = Vec::new();
                for (ci, &name_idx) in c.curve_name_indices.iter().enumerate() {
                    let count = c.per_curve_counts[ci] as usize;
                    let base =
                        c.keys_off + c.per_curve_counts[..ci].iter().sum::<u32>() as usize * 16;
                    let keys = (0..count)
                        .map(|k| {
                            let o = base + k * 16;
                            FxKeyframe {
                                time: f32::from_le_bytes(d[o..o + 4].try_into().unwrap()),
                                value: f32::from_le_bytes(d[o + 4..o + 8].try_into().unwrap()),
                                in_tan: f32::from_le_bytes(d[o + 8..o + 12].try_into().unwrap()),
                                out_tan: f32::from_le_bytes(d[o + 12..o + 16].try_into().unwrap()),
                            }
                        })
                        .collect();
                    let _ = name_idx;
                    curves.push((c.curve_name_indices[ci], keys));
                }
                anims.push(FxAnim {
                    name_idx: c.name_idx,
                    curves,
                });
            }
            // Parse set/group indices from the object header.
            let prefix = write_facefx_container(
                ver,
                "Triumph Studios",
                "Overlord II",
                &minimal_animation_classes(),
                &names,
            );
            let set_idx = u32at(prefix.len());
            let group_idx = u32at(prefix.len() + 4);
            let rebuilt = write_animation_fxe(
                ver,
                "Triumph Studios",
                "Overlord II",
                &names,
                set_idx,
                group_idx,
                &anims,
            );
            if rebuilt.as_slice() != d.as_slice() {
                failures.push(format!("{name}: differs ({} clips)", clips.len()));
            }
            checked += 1;
        }
        assert!(
            checked >= 1,
            "expected >= 1 shipped animation set, checked {checked}"
        );
        assert!(failures.is_empty(), "roundtrip failures: {failures:?}");
        eprintln!("mass animation-set roundtrip OK: {checked} files byte-identical");
    }

    /// Reconstructs borius.fxe from a structured parse and asserts a byte-exact
    /// match — proving the from-scratch writer reproduces a real shipped file.
    #[test]
    fn full_animation_fxe_roundtrip_is_byte_exact() {
        let path =
            r"E:\Games\SteamLibrary\steamapps\common\Overlord II\Resources\FaceFX\borius.fxe";
        let Ok(d) = std::fs::read(path) else {
            return;
        };
        let u32at = |o: usize| u32::from_le_bytes(d[o..o + 4].try_into().unwrap());

        // Parse the name table.
        let (names, _) = crate::facefx_archive::parse_facefx_name_table(&d)
            .expect("name table");
        // Name table ends after the count + records; locate it by walking from
        // the known nameCount position (right after the class registry).
        // Simpler: reuse the writer's own container to find the offset.
        let built_prefix = write_facefx_container(
            1720,
            "Triumph Studios",
            "Overlord II",
            &minimal_animation_classes(),
            &names,
        );
        let mut o = built_prefix.len(); // 8-zero trailing consumed
        let set_idx = u32at(o);
        let group_idx = u32at(o + 4);
        let anim_count = u32at(o + 8);
        o += 12;

        let mut anims = Vec::new();
        for _ in 0..anim_count {
            let name_idx = u32at(o);
            let curve_count = u32at(o + 4) as usize;
            o += 8;
            let mut curves = Vec::new();
            for _ in 0..curve_count {
                curves.push((u32at(o), Vec::new()));
                o += 8; // [curveNameIdx][0]
            }
            let key_count = u32at(o) as usize;
            o += 4;
            let keys_start = o;
            let key_bytes = &d[keys_start..keys_start + key_count * 16];
            o += key_count * 16;
            let array_len = u32at(o) as usize;
            assert_eq!(array_len, curve_count);
            o += 4;
            let counts: Vec<usize> = (0..curve_count)
                .map(|i| u32at(o + i * 4) as usize)
                .collect();
            o += curve_count * 4;
            let mut ko = 0usize;
            for (ci, count) in counts.iter().enumerate() {
                let mut keys = Vec::new();
                for _ in 0..*count {
                    keys.push(FxKeyframe {
                        time: f32::from_le_bytes(key_bytes[ko..ko + 4].try_into().unwrap()),
                        value: f32::from_le_bytes(key_bytes[ko + 4..ko + 8].try_into().unwrap()),
                        in_tan: f32::from_le_bytes(key_bytes[ko + 8..ko + 12].try_into().unwrap()),
                        out_tan: f32::from_le_bytes(
                            key_bytes[ko + 12..ko + 16].try_into().unwrap(),
                        ),
                    });
                    ko += 16;
                }
                curves[ci].1 = keys;
            }
            o += 24; // trailer
            anims.push(FxAnim { name_idx, curves });
        }
        assert_eq!(o, d.len(), "parse must consume the whole file");

        let rebuilt = write_animation_fxe(
            1720,
            "Triumph Studios",
            "Overlord II",
            &names,
            set_idx,
            group_idx,
            &anims,
        );
        assert_eq!(
            rebuilt.as_slice(),
            d.as_slice(),
            "from-scratch writer must reproduce borius.fxe byte-for-byte"
        );
    }
}
