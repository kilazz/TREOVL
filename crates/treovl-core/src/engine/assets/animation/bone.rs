use anyhow::Result;
use bytemuck::{Pod, Zeroable};

use crate::engine::assets::{parse_chunk_elements, parse_typed_container};
use crate::engine::math::{Vector3, Vector4};

/// Zero-copy C-representation for an Overlord bone (exactly 144 bytes).
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
#[repr(C)]
pub struct RawObjectBone {
    pub name: [u8; 32],
    pub matrix: [f32; 16],       // Local transform matrix
    pub rotation: [f32; 4],      // Local rotation quaternion (x, y, z, w)
    pub translation: [f32; 3],   // Local translation vector (x, y, z)
    pub bone_id: i32,            // Bone ID / skin index (offset 124)
    pub parent_index: i32,       // True parent index (-1 for Root) (offset 128)
    pub next_sibling_index: i32, // Pointer to next sibling (offset 132)
    pub first_child_index: i32,  // Pointer to first child (offset 136)
    pub aux_id: i32,             // Auxiliary flags (offset 140)
}

const _: () = assert!(std::mem::size_of::<RawObjectBone>() == 144);

#[derive(Debug, Clone)]
pub struct ObjectBone {
    pub name: String,
    pub matrix: [f32; 16],
    pub rotation: Vector4,
    pub translation: Vector3,
    pub bone_id: i32,
    pub parent_index: i32,
    pub next_sibling_index: i32,
    pub first_child_index: i32,
    pub aux_id: i32,
}

impl ObjectBone {
    pub fn to_raw_bytes(&self) -> [u8; 144] {
        let mut name_buf = [0u8; 32];
        let bytes = self.name.as_bytes();
        let copy_len = bytes.len().min(31);
        name_buf[..copy_len].copy_from_slice(&bytes[..copy_len]);

        let raw = RawObjectBone {
            name: name_buf,
            matrix: self.matrix,
            rotation: [
                self.rotation.x,
                self.rotation.y,
                self.rotation.z,
                self.rotation.w,
            ],
            translation: [self.translation.x, self.translation.y, self.translation.z],
            bone_id: self.bone_id,
            parent_index: self.parent_index,
            next_sibling_index: self.next_sibling_index,
            first_child_index: self.first_child_index,
            aux_id: self.aux_id,
        };
        bytemuck::cast::<RawObjectBone, [u8; 144]>(raw)
    }
}

pub(crate) fn try_parse_bones(slice: &[u8], min_count: usize) -> Option<Vec<ObjectBone>> {
    if slice.len() < 144 || !slice.len().is_multiple_of(144) {
        return None;
    }
    let count = slice.len() / 144;
    if count < min_count {
        return None;
    }
    // Cheap plausibility pre-check: arbitrary chunks whose length happens to be
    // a multiple of 144 used to reach the full validator and produce a wall of
    // "451/456 invalid bone records" warnings. A real skeleton starts with a
    // printable ASCII bone name and a finite unit quaternion.
    let first = &slice[..144];
    let name_hint = first[..16].iter().any(|b| b.is_ascii_alphabetic());
    let rot_w = f32::from_le_bytes(first[108..112].try_into().unwrap_or_default());
    if !name_hint || !rot_w.is_finite() || rot_w.abs() > 2.0 {
        return None;
    }

    // The first record of a real skeleton is its root bone and is valid. A
    // container whose first record already fails (animation data, FaceFX
    // lists, effect blobs that share the stride) is rejected silently.
    let valid_bone = |raw: &RawObjectBone, count: usize| -> Option<ObjectBone> {
        let clean_name = String::from_utf8_lossy(&raw.name)
            .chars()
            .filter(|c| c.is_ascii_graphic() || *c == ' ' || *c == '_')
            .collect::<String>();
        let is_valid_name = !clean_name.is_empty()
            && clean_name.len() >= 2
            && !clean_name.starts_with('[')
            && clean_name.is_ascii();
        let is_valid_transform = raw.translation[0].is_finite()
            && raw.translation[1].is_finite()
            && raw.translation[2].is_finite()
            && raw.translation[0].abs() < 50_000.0
            && raw.rotation[3].is_finite()
            && raw.rotation[3].abs() <= 2.0;
        let is_valid_hierarchy = raw.parent_index >= -1 && raw.parent_index < count as i32;
        (is_valid_name && is_valid_transform && is_valid_hierarchy).then(|| ObjectBone {
            name: clean_name,
            matrix: raw.matrix,
            rotation: Vector4 {
                x: raw.rotation[0],
                y: raw.rotation[1],
                z: raw.rotation[2],
                w: raw.rotation[3],
            },
            translation: Vector3 {
                x: raw.translation[0],
                y: raw.translation[1],
                z: raw.translation[2],
            },
            bone_id: raw.bone_id,
            parent_index: raw.parent_index,
            next_sibling_index: raw.next_sibling_index,
            first_child_index: raw.first_child_index,
            aux_id: raw.aux_id,
        })
    };
    // The leading records of a real skeleton are its root and closest
    // children, and they are valid. A container whose first record already
    // fails (animation data, FaceFX lists, effect blobs that share the stride)
    // is rejected silently instead of producing a wall of warnings.
    for chunk in slice.as_chunks::<144>().0.iter().take(3) {
        let raw: RawObjectBone = bytemuck::pod_read_unaligned(chunk);
        valid_bone(&raw, count)?;
    }

    let mut bones = Vec::with_capacity(count);
    let mut invalid_count = 0usize;
    let mut first_invalid_offset: Option<usize> = None;

    for (idx, chunk) in slice.as_chunks::<144>().0.iter().enumerate() {
        let raw: RawObjectBone = bytemuck::pod_read_unaligned(chunk);
        match valid_bone(&raw, count) {
            Some(bone) => bones.push(bone),
            None => {
                invalid_count += 1;
                if first_invalid_offset.is_none() {
                    first_invalid_offset = Some(idx * 144);
                }
            }
        }
    }

    let invalid_threshold = (count / 10).max(1);
    if invalid_count > invalid_threshold {
        // FaceFX master-bone blobs share the 144-byte stride but are not mesh
        // skeletons. Reject them silently; a real skeleton with face-like bone
        // names still reaches this branch only when most records are invalid.
        if !is_face_master_bone_blob(slice) {
            eprintln!(
                "[!] try_parse_bones: {}/{} invalid bone records (first at +0x{:X}); rejecting container",
                invalid_count,
                count,
                first_invalid_offset.unwrap_or(0)
            );
        }
        return None;
    }
    if invalid_count > 0 {
        eprintln!(
            "[!] try_parse_bones: {}/{} invalid bone records tolerated",
            invalid_count, count
        );
    }

    if bones.len() >= min_count {
        Some(bones)
    } else {
        None
    }
}
pub fn parse_object_bone_container(data: &[u8]) -> Result<Vec<ObjectBone>> {
    // Overlord 1 FaceFX master-bone lists share the 144-byte record size with
    // mesh skeletons but contain face-bone names in only some slots. Never feed
    // them to the strict mesh-bone validator (it rejects them loudly).
    if is_face_master_bone_blob(data) {
        return Ok(Vec::new());
    }
    if let Ok((_type_id, elements)) = parse_typed_container(data) {
        for (id, chunk) in &elements {
            if *id == 33 {
                if let Ok((_, sub_elems)) = parse_chunk_elements(chunk)
                    && let Some((_, blob)) = sub_elems.iter().find(|(sid, _)| *sid == 22)
                    && let Some(bones) = try_parse_bones(blob, 1)
                {
                    return Ok(bones);
                }
                if let Some(bones) = try_parse_bones(chunk, 1) {
                    return Ok(bones);
                }
            } else if *id == 1
                && let Ok((_, sub_elems)) = parse_chunk_elements(chunk)
            {
                for (sid, schunk) in &sub_elems {
                    if (*sid == 13 || *sid == 33) && schunk.len() >= 144 {
                        if let Ok((_, inner_elems)) = parse_chunk_elements(schunk)
                            && let Some((_, blob)) =
                                inner_elems.iter().find(|(isid, _)| *isid == 22)
                            && let Some(bones) = try_parse_bones(blob, 1)
                        {
                            return Ok(bones);
                        }
                        if let Some(bones) = try_parse_bones(schunk, 1) {
                            return Ok(bones);
                        }
                    }
                }
            }
        }
    } else if let Ok((_, elements)) = parse_chunk_elements(data) {
        for (id, chunk) in &elements {
            if *id == 22
                && let Some(bones) = try_parse_bones(chunk, 1)
            {
                return Ok(bones);
            }
        }
    }

    if let Some(bones) = try_parse_bones(data, 2) {
        return Ok(bones);
    }

    Ok(Vec::new())
}

/// Parses a FaceFX master-bone list: a run of 144-byte bone records carrying
/// face-bone names (e.g. `Back_High_Attach`, `Jaw`, `Wink_R`) rather than a
/// mesh skeleton. Such blobs appear in Overlord 1 character archives and are
/// misread as mesh bones by the strict mesh validator.
///
/// The run may start at an unaligned file offset, so candidate starts are
/// detected by a leading ASCII bone name. At least 8 consecutive records are
/// required; the longest run wins.
pub fn parse_facefx_master_bones(data: &[u8]) -> Option<Vec<ObjectBone>> {
    let mut best: Vec<ObjectBone> = Vec::new();
    let mut o = 0usize;
    while o + 144 * 8 <= data.len() {
        let first = &data[o..o + 32];
        let starts_like_name = first[0].is_ascii_alphabetic()
            && first.iter().all(|b| *b == 0 || (0x20..0x7f).contains(b));
        if !starts_like_name {
            o += 1;
            continue;
        }
        let mut run = Vec::new();
        let mut p = o;
        while p + 144 <= data.len() {
            let raw: RawObjectBone = bytemuck::pod_read_unaligned(&data[p..p + 144]);
            let name = String::from_utf8_lossy(&raw.name)
                .chars()
                .take_while(|c| *c != '\0')
                .collect::<String>();
            let valid_name = name.len() >= 2
                && name.is_ascii()
                && name
                    .chars()
                    .all(|c| c.is_ascii_graphic() || c == '_' || c == ' ');
            let valid_transform = raw
                .matrix
                .iter()
                .chain(raw.rotation.iter())
                .chain(raw.translation.iter())
                .all(|v| v.is_finite() && v.abs() < 1.0e6);
            if !valid_name || !valid_transform {
                break;
            }
            run.push(ObjectBone {
                name,
                matrix: raw.matrix,
                rotation: Vector4 {
                    x: raw.rotation[0],
                    y: raw.rotation[1],
                    z: raw.rotation[2],
                    w: raw.rotation[3],
                },
                translation: Vector3 {
                    x: raw.translation[0],
                    y: raw.translation[1],
                    z: raw.translation[2],
                },
                bone_id: raw.bone_id,
                parent_index: raw.parent_index,
                next_sibling_index: raw.next_sibling_index,
                first_child_index: raw.first_child_index,
                aux_id: raw.aux_id,
            });
            p += 144;
        }
        if run.len() > best.len() {
            best = run;
        }
        o += 144;
    }
    (!best.is_empty()).then_some(best)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_arbitrary_144_byte_multiple_data() {
        let data = vec![0x37u8; 144 * 456];
        assert!(try_parse_bones(&data, 2).is_none());
    }

    #[test]
    fn rejects_containers_whose_leading_records_are_not_bones() {
        let mut data = Vec::new();
        // One plausible bone record...
        let mut record = [0u8; 144];
        record[..4].copy_from_slice(b"Root");
        data.extend_from_slice(&record);
        // ...followed by junk at the same stride: not a skeleton, no warning.
        data.extend_from_slice(&[0xFFu8; 144]);
        data.extend_from_slice(&[0xFFu8; 144]);
        assert!(try_parse_bones(&data, 1).is_none());
    }

    #[test]
    fn parses_facefx_master_bones_at_unaligned_start() {
        let mut data = vec![0xFFu8; 4];
        for i in 0..12 {
            let mut rec = [0u8; 144];
            let name = format!("Face_{}", i);
            rec[..name.len()].copy_from_slice(name.as_bytes());
            data.extend_from_slice(&rec);
        }
        let bones = parse_facefx_master_bones(&data).expect("face bones");
        assert_eq!(bones.len(), 12);
        assert_eq!(bones[0].name, "Face_0");
        assert_eq!(bones[11].name, "Face_11");
    }

    #[test]
    fn rejects_short_face_bone_runs() {
        let mut data = vec![0u8; 144 * 3];
        for i in 0..3 {
            let name = format!("Face_{}", i);
            data[i * 144..i * 144 + name.len()].copy_from_slice(name.as_bytes());
        }
        assert!(parse_facefx_master_bones(&data).is_none());
    }
}

/// True when a blob is an Overlord 1 FaceFX master-bone list rather than a
/// mesh skeleton. Such blobs are usually 7200 bytes (50×144) but only some of
/// their 144-byte slots carry recognisable face-bone names; the rest are other
/// data at that stride. A mesh skeleton never has this pattern.
pub(crate) fn is_face_master_bone_blob(data: &[u8]) -> bool {
    if data.len() < 144 * 10 || !data.len().is_multiple_of(144) {
        return false;
    }
    const MARKERS: &[&str] = &[
        "Back_High_Attach",
        "Lips",
        "Jaw",
        "Mouth",
        "Wink",
        "Squint",
        "Eyebrow",
        "Eye_",
        "Nostril",
        "SideBurn",
        "Sideburn",
        "Ear_",
        "shield_item",
        "Head",
    ];
    let mut face_like = 0usize;
    for chunk in data.as_chunks::<144>().0 {
        let name = String::from_utf8_lossy(&chunk[..32]);
        let name = name.split('\0').next().unwrap_or("");
        if name.len() >= 2 && MARKERS.iter().any(|m| name.starts_with(m)) {
            face_like += 1;
        }
    }
    face_like >= 5
}

#[cfg(test)]
mod face_blob_tests {
    use super::is_face_master_bone_blob;

    #[test]
    fn detects_face_master_blob() {
        let mut data = vec![0u8; 144 * 50];
        for (idx, name) in [
            "Back_High_Attach",
            "Lips_Lower_Inner_R",
            "Wink_R",
            "Squint_L",
            "Eye_R",
        ]
        .iter()
        .enumerate()
        {
            let o = idx * 1440; // sparse: every 10th slot
            data[o..o + name.len()].copy_from_slice(name.as_bytes());
        }
        assert!(is_face_master_bone_blob(&data));
    }

    #[test]
    fn ignores_regular_mesh_skeleton_data() {
        let data = vec![0u8; 144 * 50];
        assert!(!is_face_master_bone_blob(&data));
    }

    #[test]
    fn valid_skeleton_with_face_like_names_is_kept() {
        // A body skeleton may include face bones. The name-marker heuristic is
        // only a *warning silencer* for blobs whose records mostly fail
        // validation — it must never discard a valid skeleton.
        let names = [
            "Lips_Test",
            "Jaw",
            "Wink_R",
            "Squint_L",
            "Eye_R",
            "Bone5",
            "Bone6",
            "Bone7",
            "Bone8",
            "Bone9",
        ];
        let mut data = Vec::new();
        for name in names {
            let mut rec = [0u8; 144];
            rec[..name.len()].copy_from_slice(name.as_bytes());
            data.extend_from_slice(&rec);
        }
        assert!(is_face_master_bone_blob(&data));
        let bones = super::try_parse_bones(&data, 2).expect("valid skeleton");
        assert_eq!(bones.len(), names.len());
    }
}
