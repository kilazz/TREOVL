use byteorder::{LittleEndian, ReadBytesExt};
use std::io::Cursor;

use super::types::*;
use crate::engine::assets::{
    build_chunk_from_elements_with_endian, build_typed_container_with_endian, parse_chunk_elements,
    parse_typed_container,
};
pub use crate::engine::format::parse_f32_safe;
use crate::engine::format::{Endian, read_length_prefixed_string};

pub fn parse_actor_attachments(data: &[u8]) -> Vec<ActorSocketOffsetJson> {
    let mut out = Vec::new();
    let mut socket_blobs = Vec::new();

    if let Ok((_, elements)) = parse_chunk_elements(data) {
        for (_, chunk) in elements {
            if let Ok((_, sub)) = parse_chunk_elements(&chunk) {
                for (_, s) in sub {
                    if s.starts_with(b"\x5A\x10\x46\x00") {
                        socket_blobs.push(s);
                    }
                }
            } else if chunk.starts_with(b"\x5A\x10\x46\x00") {
                socket_blobs.push(chunk);
            }
        }
    }

    if socket_blobs.is_empty() {
        let target = b"\x5A\x10\x46\x00";
        let mut pos = 0;
        while pos + 4 <= data.len() {
            if let Some(rel) = data[pos..].windows(4).position(|w| w == target) {
                let start = pos + rel;
                socket_blobs.push(data[start..].to_vec());
                pos = start + 4;
            } else {
                break;
            }
        }
    }

    for blob in socket_blobs {
        if let Ok((type_id, fields)) = parse_typed_container(&blob)
            && type_id == 0x0046105A
        {
            let mut name = String::new();
            let mut translation = [0.0f32; 3];
            let mut rotation_quat = [0.0f32; 4];

            for (fid, fdata) in fields {
                match fid {
                    30 if fdata.len() >= 12 => {
                        let mut cur = Cursor::new(&fdata);
                        let tx = cur.read_f32::<LittleEndian>().unwrap_or(0.0);
                        let ty = cur.read_f32::<LittleEndian>().unwrap_or(0.0);
                        let tz = cur.read_f32::<LittleEndian>().unwrap_or(0.0);
                        if tx.is_finite() && ty.is_finite() && tz.is_finite() {
                            translation = [tx, ty, tz];
                        }
                    }
                    34 if fdata.len() >= 16 => {
                        let mut cur = Cursor::new(&fdata);
                        let qx = cur.read_f32::<LittleEndian>().unwrap_or(0.0);
                        let qy = cur.read_f32::<LittleEndian>().unwrap_or(0.0);
                        let qz = cur.read_f32::<LittleEndian>().unwrap_or(0.0);
                        let qw = cur.read_f32::<LittleEndian>().unwrap_or(1.0);
                        if qx.is_finite() && qy.is_finite() && qz.is_finite() && qw.is_finite() {
                            rotation_quat = [qx, qy, qz, qw];
                        }
                    }
                    35 => {
                        if let Some(s) = read_length_prefixed_string(&fdata) {
                            name = s.trim().to_string();
                        }
                    }
                    _ => {}
                }
            }

            if !name.is_empty() {
                out.push(ActorSocketOffsetJson {
                    socket_name: name,
                    translation,
                    rotation_quat,
                });
            }
        }
    }

    out
}

pub fn build_actor_attachments(sockets: &[ActorSocketOffsetJson], endian: Endian) -> Vec<u8> {
    if sockets.is_empty() {
        return vec![1, 1, 0, 0];
    }

    let mut socket_chunks = Vec::new();
    for (i, s) in sockets.iter().enumerate() {
        let mut pos_bytes = Vec::with_capacity(12);
        let _ = endian.write_f32(&mut pos_bytes, s.translation[0]);
        let _ = endian.write_f32(&mut pos_bytes, s.translation[1]);
        let _ = endian.write_f32(&mut pos_bytes, s.translation[2]);

        let mut rot_bytes = Vec::with_capacity(16);
        let _ = endian.write_f32(&mut rot_bytes, s.rotation_quat[0]);
        let _ = endian.write_f32(&mut rot_bytes, s.rotation_quat[1]);
        let _ = endian.write_f32(&mut rot_bytes, s.rotation_quat[2]);
        let _ = endian.write_f32(&mut rot_bytes, s.rotation_quat[3]);

        let sub_fields = vec![
            (30, pos_bytes),
            (31, vec![0; 12]),
            (32, endian.u32_to_bytes(17 + i as u32).to_vec()),
            (34, rot_bytes),
            (35, endian.write_length_prefixed_string(&s.socket_name)),
        ];

        let blob = build_typed_container_with_endian(0x0046105A, &sub_fields, endian);
        socket_chunks.push((i as u32, blob));
    }

    let sub_container = build_chunk_from_elements_with_endian(true, &socket_chunks, endian);
    let top_layer = vec![(10, vec![1, 0, 0, 0]), (1, sub_container)];
    build_chunk_from_elements_with_endian(false, &top_layer, endian)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actor_attachments_roundtrip_uses_the_real_tattachpointlist_layout() {
        // Layout verified against `Character Beetle.prp` (2026-11-21): magic
        // 0x0046105A, TOC tags 30=translation (3 f32), 31=euler (3 f32),
        // 32=scalar index, 34=quaternion (4 f32), 35=length-prefixed name.
        let sockets = vec![ActorSocketOffsetJson {
            socket_name: "Hookup00_01".into(),
            translation: [0.0526, 0.9906, -0.2275],
            rotation_quat: [-0.1021, -0.0420, 0.0304, 0.9934],
        }];
        let blob = build_actor_attachments(&sockets, Endian::Little);
        assert!(blob.windows(4).any(|w| w == [0x5A, 0x10, 0x46, 0x00]));

        let parsed = parse_actor_attachments(&blob);
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].socket_name, "Hookup00_01");
        for (got, want) in parsed[0]
            .translation
            .iter()
            .zip(sockets[0].translation.iter())
        {
            assert!((got - want).abs() < 1.0e-5);
        }
        for (got, want) in parsed[0]
            .rotation_quat
            .iter()
            .zip(sockets[0].rotation_quat.iter())
        {
            assert!((got - want).abs() < 1.0e-5);
        }
    }
}
