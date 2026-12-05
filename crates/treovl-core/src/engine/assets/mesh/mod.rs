pub mod fvf;
pub mod io_gltf;
pub mod io_obj;
pub mod packing;
pub mod palette;
pub mod tangents;

use anyhow::{Context, Result, bail};
use std::io::Cursor;

use super::animation::{ObjectBone, parse_object_bone_container};
use super::{parse_chunk_elements, parse_typed_container};
use crate::engine::format::{Endian, chunk_id, magic};
use crate::engine::math::{MAX_SKIN_BONES, Vector2, Vector3, Vector4};
use palette::{palette_to_bones, parse_palette};

pub use fvf::{VertexAttribute, VertexSemantic};
pub use io_gltf::{export_mesh_to_glb, import_glb_to_mesh};
pub use io_obj::{export_mesh_to_obj, import_obj_to_mesh};
pub use packing::{VertexStreams, pack_vertex_buffer_preserving_fvf, rebuild_mesh_container};

pub struct MeshStats {
    pub vertex_count: usize,
    pub triangle_count: usize,
    pub stride: usize,
    pub is_skinned: bool,
}

/// A mesh sub-element that is not part of positions/indices/vertex streams.
#[derive(Debug, Clone)]
pub struct MeshAuxBlock {
    pub id: u32,
    pub size: usize,
    /// First 32 bytes, enough to classify the block without storing megabytes.
    pub head: Vec<u8>,
}

pub struct ParsedMeshData {
    pub positions: Vec<Vector3>,
    pub normals: Vec<Vector3>,
    pub uvs: Vec<Vector2>,
    pub weights: Vec<Vector4>,
    pub joints: Vec<[u16; 4]>,
    /// Tangent-frame quaternion from the last 16 bytes of a 53/54-byte vertex.
    pub tangents: Vec<Vector4>,
    /// Packed vertex colours as stored (blue, green, red, alpha).
    pub colors: Vec<u32>,
    /// Sprite anchors (usage 13) on sprite-sheet declarations, empty otherwise.
    pub sprite_anchors: Vec<Vector3>,
    pub indices: Vec<u32>,
    pub bones: Vec<ObjectBone>,
    pub stride: usize,
    pub is_skinned: bool,
    pub attributes: Vec<VertexAttribute>,
    pub raw_descriptors: Vec<u32>,
    pub endian: Endian,
    pub trailing_bytes: Vec<u8>,
    /// Sub-elements 13..19 of the mesh container (bone palette, matrix block,
    /// flags) that the renderer does not use but are now at least parsed.
    pub aux_blocks: Vec<MeshAuxBlock>,
    /// Bone names from sub-element 13's nested name table, when present.
    pub palette_names: Vec<String>,
    /// 4x4 matrices from sub-element 15's nested matrix block (64 B each).
    pub auxiliary_matrices: Vec<[f32; 16]>,
}

/// Returns the skeleton a mesh was authored against.
///
/// A skinned mesh carries its own bone palette, and the joint indices in its vertex
/// buffer address that palette. The bones are returned in the order of their skin
/// index, so `bones[joint]` is the bone the joint refers to.
pub fn parse_mesh_bones(chunk_data: &[u8]) -> Vec<ObjectBone> {
    if let Some(palette) = parse_palette(chunk_data) {
        let bones = palette_to_bones(&palette);
        if !bones.is_empty() {
            return bones;
        }
    }
    // Fall back to the bone element of the container itself.
    parse_object_bone_container(chunk_data).unwrap_or_default()
}

pub fn extract_mesh_geometry(chunk_data: &[u8]) -> Result<ParsedMeshData> {
    extract_mesh_geometry_with_endian(chunk_data, Endian::Little)
}

pub fn extract_mesh_geometry_with_endian(
    chunk_data: &[u8],
    endian: Endian,
) -> Result<ParsedMeshData> {
    let bones = parse_mesh_bones(chunk_data);

    let mesh_data_bytes = if chunk_data.starts_with(magic::MESH) {
        let (_, elements) = parse_typed_container(chunk_data)?;
        elements
            .into_iter()
            .find(|(id, _)| *id == chunk_id::SUB_CONTAINER)
            .map(|(_, data)| data)
            .context("MeshAsset container is missing element ID 1 (MeshData)")?
    } else {
        chunk_data.to_vec()
    };

    let (_, sub_elements) = parse_chunk_elements(&mesh_data_bytes)?;

    let indice_chunk = sub_elements
        .iter()
        .find(|(id, _)| *id == chunk_id::INDEX_DATA)
        .map(|(_, data)| data)
        .context("Missing ID 10 (IndiceData)")?;

    let vertex_chunk = sub_elements
        .iter()
        .find(|(id, _)| *id == chunk_id::VERTEX_DATA)
        .map(|(_, data)| data)
        .context("Missing ID 11 (VertexBuffer)")?;

    let (_, indice_elements) = parse_chunk_elements(indice_chunk)?;
    // Overlord II stores the index buffer directly in a mesh-level sub-element
    // instead of wrapping it in the usual IndiceData/DATA_BLOB pair.
    let fallback_indices = if indice_chunk.len() <= 8 {
        sub_elements
            .iter()
            .find(|(id, _)| *id == 21)
            .and_then(|(_, data)| {
                let (_, nested) = parse_chunk_elements(data).ok()?;
                nested
                    .iter()
                    .find(|(id, _)| *id == chunk_id::DATA_BLOB)
                    .map(|(_, blob)| blob.clone())
                    .or_else(|| Some(data.clone()))
            })
    } else {
        None
    };
    let raw_indices = indice_elements
        .iter()
        .find(|(id, _)| *id == chunk_id::DATA_BLOB)
        .map(|(_, data)| data.clone())
        .or_else(|| fallback_indices.clone())
        .context("Missing index buffer blob ID 22")?;

    let flag_val = if fallback_indices.is_some() {
        0
    } else {
        indice_elements
            .iter()
            .find(|(id, _)| *id == chunk_id::TAG_STRING)
            .and_then(|(_, d)| d.first().copied())
            .unwrap_or(0)
    };

    let declared_count = indice_elements
        .iter()
        .find(|(id, _)| *id == chunk_id::NAME_STRING)
        .and_then(|(_, d)| endian.read_u32(&mut Cursor::new(d.as_slice())).ok())
        .unwrap_or(0) as usize;

    let is_32bit = if declared_count > 0 {
        raw_indices.len() == declared_count * 4
    } else {
        flag_val != 0 || (raw_indices.len().is_multiple_of(4) && raw_indices.len() > 131_072)
    };

    let indices: Vec<u32> = if is_32bit {
        let mut cur = Cursor::new(raw_indices.as_slice());
        let mut ind = Vec::with_capacity(raw_indices.len() / 4);
        while (cur.position() as usize) + 4 <= raw_indices.len() {
            if let Ok(val) = endian.read_u32(&mut cur) {
                ind.push(val);
            }
        }
        ind
    } else {
        let mut cur = Cursor::new(raw_indices.as_slice());
        let mut ind = Vec::with_capacity(raw_indices.len() / 2);
        while (cur.position() as usize) + 2 <= raw_indices.len() {
            if let Ok(val) = endian.read_u16(&mut cur) {
                ind.push(val as u32);
            }
        }
        ind
    };

    // Several Overlord II meshes store triangle strips rather than a triangle
    // list. A strip shows up as many degenerate triples under the naive
    // list interpretation; convert it with alternating winding in that case.
    let mut indices = indices;
    if indices.len() >= 6 {
        let mut degenerate = 0usize;
        let triples = indices.len() / 3;
        for t in 0..triples {
            let a = indices[t * 3];
            let b = indices[t * 3 + 1];
            let c = indices[t * 3 + 2];
            if a == b || b == c || a == c {
                degenerate += 1;
            }
        }
        if degenerate * 4 > triples {
            let strip = std::mem::take(&mut indices);
            let mut converted = Vec::with_capacity(strip.len().saturating_mul(3) / 2);
            for i in 0..strip.len().saturating_sub(2) {
                if strip[i] == strip[i + 1]
                    || strip[i + 1] == strip[i + 2]
                    || strip[i] == strip[i + 2]
                {
                    continue;
                }
                if i % 2 == 0 {
                    converted.push(strip[i]);
                    converted.push(strip[i + 1]);
                    converted.push(strip[i + 2]);
                } else {
                    converted.push(strip[i]);
                    converted.push(strip[i + 2]);
                    converted.push(strip[i + 1]);
                }
            }
            indices = converted;
        }
    }

    let (_, vbuf_elements) = parse_chunk_elements(vertex_chunk)?;
    let info_chunk = vbuf_elements
        .iter()
        .find(|(id, _)| *id == chunk_id::TAG_STRING)
        .map(|(_, data)| data)
        .context("Missing VertexBufferInfo ID 20")?;

    let raw_vertices = vbuf_elements
        .iter()
        .find(|(id, _)| *id == chunk_id::DATA_BLOB)
        .map(|(_, data)| data)
        .context("Missing vertex buffer blob ID 22")?;

    let (_, info_elements) = parse_chunk_elements(info_chunk)?;
    let stride_data = info_elements
        .iter()
        .find(|(id, _)| *id == chunk_id::NAME_STRING)
        .map(|(_, data)| data)
        .context("Missing Stride ID 21")?;
    let stride = endian.read_u32(&mut Cursor::new(stride_data.as_slice()))? as usize;

    if stride == 0 {
        bail!("Invalid vertex buffer stride: 0");
    }

    let decl_data = info_elements
        .iter()
        .find(|(id, _)| *id == chunk_id::FORMAT)
        .map(|(_, data)| data)
        .context("Missing Attribute Descriptor Table ID 23")?;

    let mut cur_decl = Cursor::new(decl_data.as_slice());
    let mut attributes = Vec::new();
    let mut raw_descriptors = Vec::new();
    while (cur_decl.position() as usize) + 4 <= decl_data.len() {
        let desc = endian.read_u32(&mut cur_decl)?;
        raw_descriptors.push(desc);
        attributes.push(VertexAttribute::from_descriptor(desc));
    }

    let has_weights = attributes
        .iter()
        .any(|a| a.semantic == VertexSemantic::BlendWeights);
    let has_indices = attributes
        .iter()
        .any(|a| a.semantic == VertexSemantic::BlendIndices);
    let is_skinned = (has_weights && has_indices) || stride == 53 || stride == 54;

    let vertex_count = raw_vertices.len() / stride;
    let remainder = raw_vertices.len() % stride;
    let trailing_bytes = if remainder != 0 {
        raw_vertices[vertex_count * stride..].to_vec()
    } else {
        Vec::new()
    };

    let mut positions = Vec::with_capacity(vertex_count);
    let mut normals = Vec::with_capacity(vertex_count);
    let mut uvs = Vec::with_capacity(vertex_count);
    let mut tangents = Vec::with_capacity(vertex_count);
    let mut colors = Vec::with_capacity(vertex_count);
    let mut sprite_anchors = Vec::new();
    let mut weights = Vec::with_capacity(vertex_count);
    let mut joints = Vec::with_capacity(vertex_count);

    for i in 0..vertex_count {
        let base = i * stride;
        if base + stride > raw_vertices.len() {
            break;
        }
        let vdata = &raw_vertices[base..base + stride];

        let mut pos = Vector3::default();
        let mut norm = Vector3::default();
        let mut uv = Vector2::default();
        let mut w_val = Vector4 {
            x: 1.0,
            y: 0.0,
            z: 0.0,
            w: 0.0,
        };
        let mut j_val = [0u16; 4];
        let mut t_val = Vector4 {
            x: 0.0,
            y: 0.0,
            z: 0.0,
            w: 1.0,
        };
        let mut color = 0xFFFF_FFFFu32;
        let mut anchor = None;

        // Direct Triumph 53/54-byte packed layout parser (Overlord 1 & 2 character/creature meshes)
        if stride == 53 || stride == 54 {
            let mut cur = Cursor::new(&vdata[0..12]);
            pos = Vector3 {
                x: endian.read_f32(&mut cur).unwrap_or(0.0),
                y: endian.read_f32(&mut cur).unwrap_or(0.0),
                z: endian.read_f32(&mut cur).unwrap_or(0.0),
            };

            let mut cur_n = Cursor::new(&vdata[12..24]);
            norm = Vector3 {
                x: endian.read_f32(&mut cur_n).unwrap_or(0.0),
                y: endian.read_f32(&mut cur_n).unwrap_or(1.0),
                z: endian.read_f32(&mut cur_n).unwrap_or(0.0),
            };

            let mut cur_uv = Cursor::new(&vdata[24..32]);
            uv = Vector2 {
                x: endian.read_f32(&mut cur_uv).unwrap_or(0.0),
                y: endian.read_f32(&mut cur_uv).unwrap_or(0.0),
            };

            j_val[0] = vdata[32] as u16;
            j_val[1] = vdata[33] as u16;
            j_val[2] = vdata[34] as u16;
            j_val[3] = 0;

            let w0 = vdata[35] as f32 / 255.0;
            let w1 = vdata[36] as f32 / 255.0;
            let w2 = (1.0 - (w0 + w1)).max(0.0);

            w_val = Vector4 {
                x: w0,
                y: w1,
                z: w2,
                w: 0.0,
            };
            // Last 16 bytes are a tangent-frame quaternion (x,y,z,w), with
            // w == +/-1.0 in all shipped files.
            if vdata.len() >= 53 {
                let mut cur_t = Cursor::new(&vdata[37..53]);
                t_val = Vector4 {
                    x: endian.read_f32(&mut cur_t).unwrap_or(0.0),
                    y: endian.read_f32(&mut cur_t).unwrap_or(0.0),
                    z: endian.read_f32(&mut cur_t).unwrap_or(0.0),
                    w: endian.read_f32(&mut cur_t).unwrap_or(1.0),
                };
            }
        } else {
            // Generic flexible FVF descriptor parser
            let mut weight_slot = 0;
            let mut joint_slot = 0;
            let mut offset = 0;

            for attr in &attributes {
                if offset + attr.byte_size > vdata.len() {
                    break;
                }
                match attr.semantic {
                    VertexSemantic::Position => {
                        let mut cur = Cursor::new(&vdata[offset..offset + 12]);
                        pos = Vector3 {
                            x: endian.read_f32(&mut cur).unwrap_or(0.0),
                            y: endian.read_f32(&mut cur).unwrap_or(0.0),
                            z: endian.read_f32(&mut cur).unwrap_or(0.0),
                        };
                    }
                    VertexSemantic::Normal => {
                        let mut cur = Cursor::new(&vdata[offset..offset + 12]);
                        norm = Vector3 {
                            x: endian.read_f32(&mut cur).unwrap_or(0.0),
                            y: endian.read_f32(&mut cur).unwrap_or(1.0),
                            z: endian.read_f32(&mut cur).unwrap_or(0.0),
                        };
                    }
                    VertexSemantic::TexCoord => {
                        let mut cur = Cursor::new(&vdata[offset..offset + 8]);
                        uv = Vector2 {
                            x: endian.read_f32(&mut cur).unwrap_or(0.0),
                            y: endian.read_f32(&mut cur).unwrap_or(0.0),
                        };
                    }
                    VertexSemantic::BlendWeights => {
                        if attr.byte_size == 16 {
                            let mut cur = Cursor::new(&vdata[offset..offset + 16]);
                            w_val = Vector4 {
                                x: endian.read_f32(&mut cur).unwrap_or(1.0),
                                y: endian.read_f32(&mut cur).unwrap_or(0.0),
                                z: endian.read_f32(&mut cur).unwrap_or(0.0),
                                w: endian.read_f32(&mut cur).unwrap_or(0.0),
                            };
                        } else if attr.byte_size == 12 {
                            let mut cur = Cursor::new(&vdata[offset..offset + 12]);
                            let x = endian.read_f32(&mut cur).unwrap_or(1.0);
                            let y = endian.read_f32(&mut cur).unwrap_or(0.0);
                            let z = endian.read_f32(&mut cur).unwrap_or(0.0);
                            w_val = Vector4 {
                                x,
                                y,
                                z,
                                w: (1.0 - (x + y + z)).max(0.0),
                            };
                        } else if attr.byte_size == 1 {
                            let w_norm = vdata[offset] as f32 / 255.0;
                            match weight_slot {
                                0 => w_val.x = w_norm,
                                1 => w_val.y = w_norm,
                                2 => w_val.z = w_norm,
                                3 => w_val.w = w_norm,
                                _ => {}
                            }
                            weight_slot += 1;
                        }
                    }
                    VertexSemantic::Color => {
                        if attr.byte_size == 4 {
                            color = u32::from_le_bytes(
                                vdata[offset..offset + 4].try_into().unwrap_or([0xFF; 4]),
                            );
                        }
                    }
                    VertexSemantic::SpriteAnchor => {
                        if attr.byte_size == 12 {
                            let mut cur = Cursor::new(&vdata[offset..offset + 12]);
                            anchor = Some(Vector3 {
                                x: endian.read_f32(&mut cur).unwrap_or(0.0),
                                y: endian.read_f32(&mut cur).unwrap_or(0.0),
                                z: endian.read_f32(&mut cur).unwrap_or(0.0),
                            });
                        }
                    }
                    VertexSemantic::BlendIndices => {
                        if attr.byte_size == 4 {
                            let val: [u8; 4] =
                                bytemuck::pod_read_unaligned(&vdata[offset..offset + 4]);
                            j_val = [val[0] as u16, val[1] as u16, val[2] as u16, val[3] as u16];
                        } else if attr.byte_size == 1 && joint_slot < 4 {
                            j_val[joint_slot] = vdata[offset] as u16;
                            joint_slot += 1;
                        }
                    }
                    _ => {}
                }
                offset += attr.byte_size;
            }
        }

        let weight_sum = w_val.x + w_val.y + w_val.z + w_val.w;
        if weight_sum > 0.001 {
            let inv = 1.0 / weight_sum;
            w_val.x *= inv;
            w_val.y *= inv;
            w_val.z *= inv;
            w_val.w *= inv;
        } else {
            w_val = Vector4 {
                x: 1.0,
                y: 0.0,
                z: 0.0,
                w: 0.0,
            };
        }

        // The vertex format stores joint indices as a single byte, so 255 is the hard
        // upper bound of the skinning palette.
        j_val[0] = j_val[0].min(MAX_SKIN_BONES as u16 - 1);
        j_val[1] = j_val[1].min(MAX_SKIN_BONES as u16 - 1);
        j_val[2] = j_val[2].min(MAX_SKIN_BONES as u16 - 1);
        j_val[3] = j_val[3].min(MAX_SKIN_BONES as u16 - 1);

        positions.push(pos);
        normals.push(norm);
        uvs.push(uv);
        colors.push(color);
        if let Some(anchor) = anchor {
            sprite_anchors.push(anchor);
        }
        if is_skinned {
            weights.push(w_val);
            joints.push(j_val);
        }
        tangents.push(t_val);
    }

    // Parse the auxiliary mesh sub-elements that the renderer does not use.
    let mut aux_blocks = Vec::new();
    let mut palette_names = Vec::new();
    let mut auxiliary_matrices = Vec::new();
    for (id, data) in &sub_elements {
        if (13..=19).contains(id) {
            aux_blocks.push(MeshAuxBlock {
                id: *id,
                size: data.len(),
                head: data.iter().take(32).copied().collect(),
            });
        }
        if *id == 13
            && let Ok((_, nested)) = parse_chunk_elements(data)
            && let Some((_, names_blob)) = nested.iter().find(|(nid, _)| *nid == 22)
        {
            for chunk in names_blob.chunks(160) {
                let name = String::from_utf8_lossy(&chunk[..chunk.len().min(32)])
                    .chars()
                    .take_while(|c| *c != '\0')
                    .collect::<String>();
                if !name.is_empty() {
                    palette_names.push(name);
                }
            }
        }
        if *id == 15
            && let Ok((_, nested)) = parse_chunk_elements(data)
            && let Some((_, mat_blob)) = nested.iter().find(|(nid, _)| *nid == 21)
        {
            for chunk in mat_blob.as_chunks::<64>().0 {
                let mut m = [0f32; 16];
                for (k, val) in m.iter_mut().enumerate() {
                    *val = endian
                        .read_f32(&mut Cursor::new(&chunk[k * 4..k * 4 + 4]))
                        .unwrap_or(0.0);
                }
                auxiliary_matrices.push(m);
            }
        }
    }

    Ok(ParsedMeshData {
        positions,
        normals,
        uvs,
        weights,
        joints,
        tangents,
        colors,
        sprite_anchors,
        indices,
        bones,
        stride,
        is_skinned,
        attributes,
        raw_descriptors,
        endian,
        trailing_bytes,
        aux_blocks,
        palette_names,
        auxiliary_matrices,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_aux_fields_of_shipped_character_mesh() {
        let path = r"E:\Games\SteamLibrary\steamapps\common\Overlord\Extract\Character Minion Master\data\0\26\9\chunk_0019_id0x9.bin";
        let Ok(data) = std::fs::read(path) else {
            return;
        };
        let mesh = extract_mesh_geometry(&data).expect("mesh");
        assert_eq!(mesh.tangents.len(), mesh.positions.len());
        assert_eq!(
            mesh.aux_blocks.iter().map(|b| b.id).collect::<Vec<_>>(),
            vec![13, 14, 15, 16, 17, 18, 19]
        );
        assert_eq!(mesh.palette_names.len(), 48);
        assert_eq!(mesh.palette_names[0], "Back_High");
        assert_eq!(mesh.auxiliary_matrices.len(), 421);
        // Tangent quaternion w is +/-1 in the shipped layout.
        assert!(mesh.tangents.iter().all(|t| t.w.abs() == 1.0));
    }
}
