use byteorder::{LittleEndian, ReadBytesExt};

use std::io::Cursor;

use crate::engine::format::Endian;
pub fn parse_transform_offset(chunk: &[u8]) -> Option<[f32; 3]> {
    if chunk.len() >= 15 && chunk[0] == 1 && chunk[1] == 20 {
        let mut cur = Cursor::new(&chunk[3..15]);
        let x = cur.read_f32::<LittleEndian>().ok()?;
        let y = cur.read_f32::<LittleEndian>().ok()?;
        let z = cur.read_f32::<LittleEndian>().ok()?;
        if x.is_finite() && y.is_finite() && z.is_finite() {
            return Some([x, y, z]);
        }
    }
    None
}

pub fn build_transform_offset(offset: [f32; 3], endian: Endian) -> Vec<u8> {
    let mut out = Vec::with_capacity(15);
    out.push(1);
    out.push(20);
    out.push(0);
    let _ = endian.write_f32(&mut out, offset[0]);
    let _ = endian.write_f32(&mut out, offset[1]);
    let _ = endian.write_f32(&mut out, offset[2]);
    out
}
