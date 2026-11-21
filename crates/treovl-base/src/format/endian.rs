//! Byte order handling for the little endian (PC) and big endian (Xbox 360) variants.

use byteorder::{BigEndian, LittleEndian, ReadBytesExt};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Endian {
    #[default]
    Little, // PC (Intel/AMD)
    Big, // Xbox 360 (PowerPC) / PlayStation 3 (Cell)
}

impl Endian {
    pub fn read_i16<R: std::io::Read>(self, reader: &mut R) -> Result<i16, std::io::Error> {
        match self {
            Endian::Little => reader.read_i16::<LittleEndian>(),
            Endian::Big => reader.read_i16::<BigEndian>(),
        }
    }

    pub fn read_u16<R: std::io::Read>(self, reader: &mut R) -> Result<u16, std::io::Error> {
        match self {
            Endian::Little => reader.read_u16::<LittleEndian>(),
            Endian::Big => reader.read_u16::<BigEndian>(),
        }
    }

    pub fn read_i32<R: std::io::Read>(self, reader: &mut R) -> Result<i32, std::io::Error> {
        match self {
            Endian::Little => reader.read_i32::<LittleEndian>(),
            Endian::Big => reader.read_i32::<BigEndian>(),
        }
    }

    pub fn read_u32<R: std::io::Read>(self, reader: &mut R) -> Result<u32, std::io::Error> {
        match self {
            Endian::Little => reader.read_u32::<LittleEndian>(),
            Endian::Big => reader.read_u32::<BigEndian>(),
        }
    }

    pub fn read_f32<R: std::io::Read>(self, reader: &mut R) -> Result<f32, std::io::Error> {
        match self {
            Endian::Little => reader.read_f32::<LittleEndian>(),
            Endian::Big => reader.read_f32::<BigEndian>(),
        }
    }

    pub fn f32_from_bytes(self, b: [u8; 4]) -> f32 {
        match self {
            Endian::Little => f32::from_le_bytes(b),
            Endian::Big => f32::from_be_bytes(b),
        }
    }

    pub fn u32_from_bytes(self, b: [u8; 4]) -> u32 {
        match self {
            Endian::Little => u32::from_le_bytes(b),
            Endian::Big => u32::from_be_bytes(b),
        }
    }

    pub fn i32_from_bytes(self, b: [u8; 4]) -> i32 {
        match self {
            Endian::Little => i32::from_le_bytes(b),
            Endian::Big => i32::from_be_bytes(b),
        }
    }

    pub fn u16_from_bytes(self, b: [u8; 2]) -> u16 {
        match self {
            Endian::Little => u16::from_le_bytes(b),
            Endian::Big => u16::from_be_bytes(b),
        }
    }

    pub fn i16_from_bytes(self, b: [u8; 2]) -> i16 {
        match self {
            Endian::Little => i16::from_le_bytes(b),
            Endian::Big => i16::from_be_bytes(b),
        }
    }

    pub fn write_u16(self, cur: &mut impl std::io::Write, val: u16) -> Result<(), std::io::Error> {
        match self {
            Endian::Little => byteorder::WriteBytesExt::write_u16::<LittleEndian>(cur, val),
            Endian::Big => byteorder::WriteBytesExt::write_u16::<BigEndian>(cur, val),
        }
    }

    pub fn write_u32(self, cur: &mut impl std::io::Write, val: u32) -> Result<(), std::io::Error> {
        match self {
            Endian::Little => byteorder::WriteBytesExt::write_u32::<LittleEndian>(cur, val),
            Endian::Big => byteorder::WriteBytesExt::write_u32::<BigEndian>(cur, val),
        }
    }

    pub fn write_f32(self, cur: &mut impl std::io::Write, val: f32) -> Result<(), std::io::Error> {
        match self {
            Endian::Little => byteorder::WriteBytesExt::write_f32::<LittleEndian>(cur, val),
            Endian::Big => byteorder::WriteBytesExt::write_f32::<BigEndian>(cur, val),
        }
    }

    pub fn u32_to_bytes(self, val: u32) -> [u8; 4] {
        match self {
            Endian::Little => val.to_le_bytes(),
            Endian::Big => val.to_be_bytes(),
        }
    }

    pub fn i32_to_bytes(self, val: i32) -> [u8; 4] {
        match self {
            Endian::Little => val.to_le_bytes(),
            Endian::Big => val.to_be_bytes(),
        }
    }

    pub fn f32_to_bytes(self, val: f32) -> [u8; 4] {
        match self {
            Endian::Little => val.to_le_bytes(),
            Endian::Big => val.to_be_bytes(),
        }
    }

    pub fn u16_to_bytes(self, val: u16) -> [u8; 2] {
        match self {
            Endian::Little => val.to_le_bytes(),
            Endian::Big => val.to_be_bytes(),
        }
    }

    pub fn i16_to_bytes(self, val: i16) -> [u8; 2] {
        match self {
            Endian::Little => val.to_le_bytes(),
            Endian::Big => val.to_be_bytes(),
        }
    }

    pub fn write_length_prefixed_string(self, s: &str) -> Vec<u8> {
        let bytes = s.as_bytes();
        let mut out = Vec::with_capacity(4 + bytes.len());
        let _ = self.write_u32(&mut out, bytes.len() as u32);
        out.extend_from_slice(bytes);
        out
    }
}

pub fn detect_endianness(header_bytes: &[u8]) -> Endian {
    if header_bytes.len() < 16 {
        return Endian::Little;
    }

    let size_le = u32::from_le_bytes(header_bytes[12..16].try_into().unwrap_or_default());
    if size_le > 0x7FFF_FFFF {
        Endian::Big
    } else {
        Endian::Little
    }
}

#[inline]
pub fn parse_f32_safe(chunk: &[u8]) -> Option<f32> {
    if chunk.len() >= 4 {
        let val = f32::from_le_bytes(chunk[0..4].try_into().unwrap_or_default());
        if val.is_finite() && !val.is_subnormal() && (1e-4..=500_000.0).contains(&val.abs()) {
            return Some(val);
        }
    }
    None
}
