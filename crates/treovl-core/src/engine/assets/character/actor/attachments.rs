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
