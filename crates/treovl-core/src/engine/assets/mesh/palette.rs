//! The bone palette that a skinned mesh carries.
//!
//! A mesh chunk does not only hold geometry: it also carries the skeleton the mesh was
//! authored against. The palette lives in element 13 of the mesh container, inside the
//! blob of element 22, and uses a 160 byte record per bone:
//!
//! ```text
//! offset  size  content
//!      0    32  name, NUL terminated
//!     32    64  local transform, 16 floats (column major)
//!     96    12  scale
//!    108    12  translation
//!    120    16  rotation quaternion (x, y, z, w)
//!    136     4  skin index: the index the vertex joints use, -1 when not skinned
//!    140     4  first child index
//!    144     4  parent index (into the palette)
//!    148     4  auxiliary flags
//!    152     4  bone id
//!    156     4  padding
//! ```
//!
//! The skin index is what matters for the skinning: the joint indices stored in the
//! vertex buffer address it, and they are **not** the order of the records. A palette
//! therefore holds more bones than the mesh actually uses - the remaining ones are
//! ancestors that are needed to rebuild the bind pose.

use super::super::animation::ObjectBone;
use crate::engine::assets::{parse_chunk_elements, parse_typed_container};
use crate::engine::format::chunk_id;
use crate::engine::math::{Vector3, Vector4};

/// Size of a single palette record in bytes.
pub const PALETTE_RECORD_SIZE: usize = 160;

/// One bone of a mesh palette.
#[derive(Debug, Clone)]
pub struct PaletteBone {
    /// The name of the bone; it matches the name the animation rig uses.
    pub name: String,
    /// The local transform of the bone.
    pub matrix: [f32; 16],
    /// The translation of the bone.
    pub translation: Vector3,
    /// The rotation of the bone.
    pub rotation: Vector4,
    /// Index of the parent inside the palette, `-1` for the root.
    pub parent_index: i32,
    /// The index the joint indices of the vertex buffer use, `-1` when the bone is
    /// not skinned.
    pub skin_index: i32,
}

/// Extracts the raw palette blob of a mesh chunk.
fn palette_blob(chunk_data: &[u8]) -> Option<Vec<u8>> {
    // The palette sits inside the mesh container (element 1) of a typed container.
    if let Ok((_, elements)) = parse_typed_container(chunk_data)
        && let Some((_, mesh_data)) = elements
            .iter()
            .find(|(id, _)| *id == chunk_id::SUB_CONTAINER)
        && let Ok((_, sub_elements)) = parse_chunk_elements(mesh_data)
        && let Some(blob) = find_palette_in(&sub_elements)
    {
        return Some(blob);
    }

    // Some assets store the mesh data without the container around it.
    if let Ok((_, elements)) = parse_chunk_elements(chunk_data)
        && let Some(blob) = find_palette_in(&elements)
    {
        return Some(blob);
    }

    None
}

/// Looks for the palette in a list of container elements.
fn find_palette_in(elements: &[(u32, Vec<u8>)]) -> Option<Vec<u8>> {
    for (id, data) in elements {
        if *id != 13 {
            continue;
        }
        // The bones live in a blob (element 22); some assets store them directly.
        if let Ok((_, inner)) = parse_chunk_elements(data)
            && let Some((_, blob)) = inner.iter().find(|(id, _)| *id == chunk_id::DATA_BLOB)
            && blob.len() >= PALETTE_RECORD_SIZE
        {
            return Some(blob.clone());
        }
        if data.len() >= PALETTE_RECORD_SIZE {
            return Some(data.clone());
        }
    }
    None
}

/// Parses the bone palette of a mesh chunk.
pub fn parse_palette(chunk_data: &[u8]) -> Option<Vec<PaletteBone>> {
    let blob = palette_blob(chunk_data)?;
    if blob.len() % PALETTE_RECORD_SIZE != 0 {
        return None;
    }
    let count = blob.len() / PALETTE_RECORD_SIZE;
    if count == 0 {
        return None;
    }

    let mut bones = Vec::with_capacity(count);
    for record in blob.as_chunks::<PALETTE_RECORD_SIZE>().0 {
        let name_end = record[0..32].iter().position(|&b| b == 0).unwrap_or(32);
        let name = String::from_utf8_lossy(&record[0..name_end]).to_string();
        if name.is_empty() || !name.is_ascii() {
            return None;
        }

        let mut matrix = [0.0f32; 16];
        for (i, value) in matrix.iter_mut().enumerate() {
            let base = 32 + i * 4;
            *value = f32::from_le_bytes([
                record[base],
                record[base + 1],
                record[base + 2],
                record[base + 3],
            ]);
        }
        if !matrix.iter().all(|v| v.is_finite()) {
            return None;
        }

        // Record size is fixed at 160 bytes; all offsets below are <= 148.
        let f = |offset: usize| {
            f32::from_le_bytes([
                record[offset],
                record[offset + 1],
                record[offset + 2],
                record[offset + 3],
            ])
        };
        let i = |offset: usize| {
            i32::from_le_bytes([
                record[offset],
                record[offset + 1],
                record[offset + 2],
                record[offset + 3],
            ])
        };

        let translation = Vector3 {
            x: f(108),
            y: f(112),
            z: f(116),
        };
        if !translation.x.is_finite() || !translation.y.is_finite() || !translation.z.is_finite() {
            return None;
        }

        let parent_index = i(144);
        if !(-1..count as i32).contains(&parent_index) {
            return None;
        }

        let skin_index = i(136);
        if skin_index < -1 {
            return None;
        }

        bones.push(PaletteBone {
            name,
            matrix,
            translation,
            rotation: Vector4 {
                x: f(120),
                y: f(124),
                z: f(128),
                w: f(132),
            },
            parent_index,
            skin_index,
        });
    }

    Some(bones)
}

/// Turns a palette into the bone list the skinning works with.
///
/// The skinned bones come first and in the order of their skin index, so that the
/// joint indices stored in the vertex buffer address the list directly. The bones that
/// are not skinned are appended: they are ancestors of the skinned ones and their
/// transforms are part of the bind pose.
pub fn palette_to_bones(palette: &[PaletteBone]) -> Vec<ObjectBone> {
    let max_skin = palette.iter().map(|b| b.skin_index).max().unwrap_or(-1);
    if max_skin < 0 {
        return Vec::new();
    }
    let skin_count = max_skin as usize + 1;

    // Slot -> palette record. The skin index decides the slot.
    let mut slots: Vec<Option<usize>> = vec![None; skin_count];
    for (index, bone) in palette.iter().enumerate() {
        if bone.skin_index >= 0 && (bone.skin_index as usize) < skin_count {
            slots[bone.skin_index as usize] = Some(index);
        }
    }

    let order: Vec<Option<usize>> = slots
        .into_iter()
        .chain(
            (0..palette.len())
                .filter(|&index| palette[index].skin_index < 0)
                .map(Some),
        )
        .collect();

    // Old record index -> position in the new list.
    let mut position = vec![usize::MAX; palette.len()];
    for (new_index, slot) in order.iter().enumerate() {
        if let Some(old_index) = slot {
            position[*old_index] = new_index;
        }
    }

    order
        .iter()
        .map(|slot| {
            let Some(old_index) = slot else {
                // A skin index without a bone: keep the slot so that the indices of the
                // other bones stay aligned.
                return ObjectBone {
                    name: String::new(),
                    matrix: identity_matrix(),
                    rotation: Vector4 {
                        x: 0.0,
                        y: 0.0,
                        z: 0.0,
                        w: 1.0,
                    },
                    translation: Vector3 {
                        x: 0.0,
                        y: 0.0,
                        z: 0.0,
                    },
                    bone_id: -1,
                    parent_index: -1,
                    next_sibling_index: -1,
                    first_child_index: -1,
                    aux_id: 0,
                };
            };

            let bone = &palette[*old_index];
            let parent_index = if bone.parent_index >= 0 {
                position[bone.parent_index as usize]
            } else {
                usize::MAX
            };
            ObjectBone {
                name: bone.name.clone(),
                matrix: bone.matrix,
                rotation: bone.rotation,
                translation: bone.translation,
                bone_id: bone.skin_index,
                parent_index: if parent_index == usize::MAX {
                    -1
                } else {
                    parent_index as i32
                },
                next_sibling_index: -1,
                first_child_index: -1,
                aux_id: 0,
            }
        })
        .collect()
}

/// A 4x4 identity matrix in the column major layout the assets use.
fn identity_matrix() -> [f32; 16] {
    [
        1.0, 0.0, 0.0, 0.0, //
        0.0, 1.0, 0.0, 0.0, //
        0.0, 0.0, 1.0, 0.0, //
        0.0, 0.0, 0.0, 1.0, //
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::assets::{build_chunk_from_elements, build_typed_container};

    fn record(name: &str, parent: i32, skin: i32) -> Vec<u8> {
        let mut record = vec![0u8; PALETTE_RECORD_SIZE];
        let bytes = name.as_bytes();
        record[..bytes.len()].copy_from_slice(bytes);
        for (i, value) in identity_matrix().iter().enumerate() {
            record[32 + i * 4..36 + i * 4].copy_from_slice(&value.to_le_bytes());
        }
        record[136..140].copy_from_slice(&skin.to_le_bytes());
        record[144..148].copy_from_slice(&parent.to_le_bytes());
        record
    }

    #[test]
    fn the_skin_index_decides_the_order() {
        let palette = vec![
            PaletteBone {
                name: "root".into(),
                matrix: identity_matrix(),
                translation: Vector3 {
                    x: 0.0,
                    y: 0.0,
                    z: 0.0,
                },
                rotation: Vector4 {
                    x: 0.0,
                    y: 0.0,
                    z: 0.0,
                    w: 1.0,
                },
                parent_index: -1,
                skin_index: 1,
            },
            PaletteBone {
                name: "head".into(),
                matrix: identity_matrix(),
                translation: Vector3 {
                    x: 0.0,
                    y: 0.0,
                    z: 0.0,
                },
                rotation: Vector4 {
                    x: 0.0,
                    y: 0.0,
                    z: 0.0,
                    w: 1.0,
                },
                parent_index: 0,
                skin_index: 0,
            },
        ];

        let bones = palette_to_bones(&palette);

        assert_eq!(bones.len(), 2);
        assert_eq!(bones[0].name, "head");
        assert_eq!(bones[1].name, "root");
        // The head keeps its parent, which moved to the second slot.
        assert_eq!(bones[0].parent_index, 1);
        assert_eq!(bones[1].parent_index, -1);
    }

    #[test]
    fn a_record_is_parsed_field_by_field() {
        let mut bytes = record("Head", -1, 7);
        bytes[108..112].copy_from_slice(&1.5f32.to_le_bytes());
        bytes[136..140].copy_from_slice(&7i32.to_le_bytes());
        bytes[144..148].copy_from_slice(&(-1i32).to_le_bytes());

        // A raw blob is not a container, so the palette is not found in it.
        assert!(parse_palette(&bytes).is_none());

        // The same record inside a mesh container is found.
        let inner = build_chunk_from_elements(
            false,
            &[
                (20, vec![0u8, 0, 0, 0]),
                (21, vec![0u8, 0, 0, 0]),
                (22, bytes.clone()),
            ],
        );
        let mesh_data = build_chunk_from_elements(false, &[(13, inner)]);
        let container = build_typed_container(0x0041_0035, &[(1, mesh_data)]);

        let palette = parse_palette(&container).expect("palette");
        assert_eq!(palette.len(), 1);
        assert_eq!(palette[0].name, "Head");
        assert_eq!(palette[0].skin_index, 7);
        assert_eq!(palette[0].parent_index, -1);
        assert_eq!(palette[0].translation.x, 1.5);
    }
}
