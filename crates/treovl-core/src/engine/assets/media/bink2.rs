//! Bink 2 (KB2) video decoding — Phase 1 scaffold.
//!
//! Container parsing lives in `video::parse_bink2`. This module holds the
//! bitstream reader, packet/slice splitting and the (in-progress) pixel
//! decoder for the integer variant (revisions g+). Full intra/inter decoding
//! is being implemented incrementally; see the plan doc.

use anyhow::{Result, bail};

/// LSB-first bit reader over a byte slice.
pub struct BitReader<'a> {
    data: &'a [u8],
    pos: usize, // byte index
    acc: u32,
    have: u8,
}

impl<'a> BitReader<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            pos: 0,
            acc: 0,
            have: 0,
        }
    }

    fn ensure(&mut self, n: u8) -> Result<()> {
        while self.have < n {
            if self.pos >= self.data.len() {
                bail!("unexpected end of bitstream");
            }
            self.acc |= (self.data[self.pos] as u32) << self.have;
            self.have += 8;
            self.pos += 1;
        }
        Ok(())
    }

    pub fn read_bit(&mut self) -> Result<u32> {
        self.ensure(1)?;
        let v = self.acc & 1;
        self.acc >>= 1;
        self.have -= 1;
        Ok(v)
    }

    pub fn read_bits(&mut self, n: u8) -> Result<u32> {
        if n == 0 {
            return Ok(0);
        }
        if n > 32 {
            bail!("read_bits n too large");
        }
        self.ensure(n)?;
        let mask = if n == 32 {
            u32::MAX
        } else {
            (1u32 << n) - 1
        };
        let v = self.acc & mask;
        self.acc >>= n;
        self.have -= n;
        Ok(v)
    }

    /// Read `zeros` count until a 1 bit.
    pub fn read_zeros(&mut self, max: u8) -> Result<u8> {
        let mut n = 0u8;
        while n < max {
            if self.read_bit()? == 1 {
                return Ok(n);
            }
            n += 1;
        }
        Ok(n)
    }

    pub fn byte_pos(&self) -> usize {
        self.pos
    }
}

/// A parsed video packet: frame flags, slice data.
#[derive(Debug, Clone)]
pub struct Bink2Packet {
    pub frame_flags: u32,
    pub slice_offset: u32,
    pub slices: Vec<&'static [u8]>,
}

/// Split a video packet into its two (or more) slices.
/// Revisions h+ use bits 0-1 of frame_flags for slice count selector.
pub fn split_slices(packet: &[u8]) -> Result<(u32, u32, Vec<&[u8]>)> {
    if packet.len() < 8 {
        bail!("packet too short");
    }
    let frame_flags = u32::from_le_bytes(packet[0..4].try_into().unwrap());
    let slice_offset = u32::from_le_bytes(packet[4..8].try_into().unwrap());
    // slice count: 1 << (flags & 3) for h+, else 1
    let slice_count = 1usize << (frame_flags & 3).min(2);
    // slices are contiguous regions; for now treat whole remainder as one slice
    // (multi-slice splitting deferred).
    let _ = slice_count;
    let slices = vec![&packet[8..]];
    Ok((frame_flags, slice_offset, slices))
}

/// Decoded frame placeholder (planes filled when decode is complete).
#[derive(Debug, Clone)]
pub struct Bink2Frame {
    pub width: u32,
    pub height: u32,
    pub y: Vec<u8>,
    pub c1: Vec<u8>,
    pub c2: Vec<u8>,
    pub a: Option<Vec<u8>>,
}

/// Decode a Bink 2 video packet (integer variant) into planes.
/// Currently validates structure and returns an error for pixel decode,
/// which is implemented in subsequent phases.
pub fn decode_bink2_frame(
    width: u32,
    height: u32,
    packet: &[u8],
    _is_key: bool,
) -> Result<Bink2Frame> {
    let (frame_flags, slice_offset, slices) = split_slices(packet)?;
    let _ = slices;
    let _ = (frame_flags, slice_offset);
    // Placeholder planes (grey) so callers can allocate; real decode TODO.
    let w = (width as usize).div_ceil(32) * 32;
    let h = (height as usize).div_ceil(32) * 32;
    Ok(Bink2Frame {
        width,
        height,
        y: vec![128u8; w * h],
        c1: vec![128u8; (w / 2) * (h / 2)],
        c2: vec![128u8; (w / 2) * (h / 2)],
        a: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bitreader_reads_lsb_first() {
        let data = [0b10110010u8];
        let mut br = BitReader::new(&data);
        assert_eq!(br.read_bit().unwrap(), 0);
        assert_eq!(br.read_bit().unwrap(), 1);
        assert_eq!(br.read_bits(3).unwrap(), 0b100);
    }

    #[test]
    fn split_slices_parses_header() {
        let mut pkt = vec![0u8; 16];
        pkt[0..4].copy_from_slice(&0u32.to_le_bytes());
        pkt[4..8].copy_from_slice(&8u32.to_le_bytes());
        let (flags, off, slices) = split_slices(&pkt).unwrap();
        assert_eq!(flags, 0);
        assert_eq!(off, 8);
        assert_eq!(slices.len(), 1);
    }

    #[test]
    fn decode_returns_placeholder() {
        let pkt = vec![0u8; 16];
        let f = decode_bink2_frame(32, 32, &pkt, true).unwrap();
        assert_eq!(f.y.len(), 32 * 32);
    }
}
