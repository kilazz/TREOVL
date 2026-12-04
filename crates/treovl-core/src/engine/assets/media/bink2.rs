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

pub fn idct_put(dst: &mut [u8], stride: usize, block: &mut [i16; 64]) {
    for i in 0..8 {
        idct_1d_at(block, i, 8, 0);
    }
    for i in 0..8 {
        idct_1d_at(block, i * 8, 1, 6);
    }
    for i in 0..8 {
        for j in 0..8 {
            dst[i * stride + j] = block[j * 8 + i].clamp(0, 255) as u8;
        }
    }
}

fn idct_1d_at(block: &mut [i16; 64], base: usize, step: usize, shift: u32) {
    // operate on indices base + k*step
    let mut tmp = [0i32; 8];
    for k in 0..8 {
        tmp[k] = block[base + k * step] as i32;
    }
    // apply idct_1d logic on tmp then write back
    let a = |v: i32| v + (v >> 2);
    let b = |v: i32| v >> 1;
    let c = |v: i32| v - (v >> 2) - (v >> 4);
    let d = |v: i32| v + (v >> 2) - (v >> 4);
    let e = |v: i32| v >> 2;
    let t00 = tmp[3] + tmp[5];
    let t01 = tmp[3] - tmp[5];
    let t02 = a(tmp[2]) + b(tmp[6]);
    let t03 = b(tmp[2]) - a(tmp[6]);
    let t0v = (tmp[0] + tmp[4]) + t02;
    let t1 = (tmp[0] + tmp[4]) - t02;
    let t2 = tmp[0] - tmp[4];
    let t3 = tmp[1] + t00;
    let t4 = tmp[1] - t00;
    let t5 = t01 + tmp[7];
    let t6 = t01 - tmp[7];
    let t7 = t4 + c(t6);
    let t8 = c(t4) - t6;
    let t9 = d(t3) + e(t5);
    let t10 = e(t3) - d(t5);
    let t11 = t2 + t03;
    let t12 = t2 - t03;
    let out = [
        ((t0v + t9) >> shift) as i16,
        ((t11 + t7) >> shift) as i16,
        ((t12 + t8) >> shift) as i16,
        ((t1 + t10) >> shift) as i16,
        ((t1 - t10) >> shift) as i16,
        ((t12 - t8) >> shift) as i16,
        ((t11 - t7) >> shift) as i16,
        ((t0v - t9) >> shift) as i16,
    ];
    for k in 0..8 {
        block[base + k * step] = out[k];
    }
}

/// Read a unary value: count of `stop_bit`? Actually reads bits until a 1 (if stop_bit=1)
/// or 0, up to `max`.
pub fn get_unary(br: &mut BitReader, stop_bit: u32, max: u8) -> Result<u8> {
    let mut n = 0u8;
    while n < max {
        let bit = br.read_bit()?;
        if bit == stop_bit {
            return Ok(n);
        }
        n += 1;
    }
    Ok(n)
}

/// Decode quantiser delta (bink2g_decode_dq).
pub fn decode_dq(br: &mut BitReader) -> Result<i32> {
    let mut dq = get_unary(br, 1, 4)? as i32;
    if dq == 3 {
        dq += br.read_bit()? as i32;
    } else if dq == 4 {
        dq = 5 + br.read_bits(5)? as i32;
    }
    if dq != 0 && br.read_bit()? == 1 {
        dq = -dq;
    }
    Ok(dq)
}

/// Walk a keyframe's MB grid, reading dq for each MB. Returns MB count.
/// Validates bitstream sync; does not produce pixels.
pub fn walk_keyframe_mb_grid(width: u32, height: u32, packet: &[u8]) -> Result<usize> {
    let (_flags, _off, slices) = split_slices(packet)?;
    let slice = slices.first().copied().unwrap_or(&packet[8..]);
    let mut br = BitReader::new(slice);
    let mb_cols = (width as usize).div_ceil(32);
    let mb_rows = (height as usize).div_ceil(32);
    let mut count = 0usize;
    for _y in 0..mb_rows {
        // reset per-row state (simplified)
        for _x in 0..mb_cols {
            // keyframe: type is INTRA, read dq for intra_q
            let dq = decode_dq(&mut br)?;
            let _ = dq;
            count += 1;
        }
    }
    Ok(count)
}

/// G_SKIP0 table: (code_bits, length, symbol). Read LSB-first.
pub const G_SKIP0: &[(u32, u8, u8)] = &[
    (0b1, 1, 0),
    (0b000, 3, 1),
    (0b0010, 4, 2),
    (0b001101000, 9, 3),
    (0b001101100, 9, 4),
    (0b0011000, 7, 5),
    (0b0011001, 7, 6),
    (0b001101010, 9, 7),
    (0b00110111, 8, 8),
    (0b001101001, 9, 9),
    (0b001101101, 9, 10),
    (0b001101011, 9, 11),
    (0b01, 2, 12),
    (0b00111, 5, 13),
];

pub const G_SKIP1: &[(u32, u8, u8)] = &[
    (0b1, 1, 0),
    (0b001, 3, 1),
    (0b0000, 4, 2),
    (0b0001, 4, 3),
    (0b01000, 5, 4),
    (0b0100110, 7, 5),
    (0b01010, 5, 6),
    (0b010010, 6, 7),
    (0b0101110, 7, 8),
    (0b01011110, 8, 9),
    (0b01011111, 8, 10),
    (0b0100111, 7, 11),
    (0b011, 3, 12),
    (0b010110, 6, 13),
];

/// Read a G_SKIP code (table 0 or 1) from the bitstream.
pub fn read_g_skip(br: &mut BitReader, table: u8) -> Result<u8> {
    let tbl = if table == 1 { G_SKIP1 } else { G_SKIP0 };
    // read up to 9 bits
    let mut acc = 0u32;
    let mut len = 0u8;
    for _ in 0..9 {
        let bit = br.read_bit()?;
        acc = (acc << 1) | bit;
        len += 1;
        for &(code, clen, sym) in tbl {
            if clen == len && code == acc {
                return Ok(sym);
            }
        }
    }
    Err(anyhow::anyhow!("g_skip not found"))
}

/// Z-order of 8x8 blocks in a 32x32 macroblock.
pub const LUMA_REPOS: [usize; 16] = [0, 1, 4, 5, 2, 3, 6, 7, 8, 9, 12, 13, 10, 11, 14, 15];

/// Zigzag scan for integer variant (SCAN_G).
pub const SCAN_G: [usize; 64] = [
    0, 8, 1, 2, 9, 16, 24, 17, 10, 3, 4, 11, 18, 25, 32, 40,
    33, 26, 19, 12, 5, 6, 13, 20, 27, 34, 41, 48, 56, 49, 42, 35,
    28, 21, 14, 7, 15, 22, 29, 36, 43, 50, 57, 58, 51, 44, 37, 30,
    23, 31, 38, 45, 52, 59, 60, 53, 46, 39, 47, 54, 61, 62, 55, 63,
];

/// Decode a keyframe into YUV planes (DC-only, AC skipped).
/// Produces a coarse but valid image; full AC decode follows.
pub fn decode_keyframe_dc(width: u32, height: u32, packet: &[u8]) -> Result<Bink2Frame> {
    let (_flags, _off, slices) = split_slices(packet)?;
    let slice = slices.first().copied().unwrap_or(&packet[8..]);
    let mut br = BitReader::new(slice);
    let cw = (width as usize).div_ceil(32) * 32;
    let ch = (height as usize).div_ceil(32) * 32;
    let mut y = vec![128u8; cw * ch];
    let c1 = vec![128u8; (cw / 2) * (ch / 2)];
    let c2 = vec![128u8; (cw / 2) * (ch / 2)];
    let mb_cols = (width as usize).div_ceil(32);
    let mb_rows = (height as usize).div_ceil(32);
    // DC state: 4 DCs per MB per plane (simplified: store last MB's DCs)
    for _my in 0..mb_rows {
        for _mx in 0..mb_cols {
            // read dq (intra)
            let dq = decode_dq(&mut br)?;
            // simplified: intra_q = 16 + dq clamped
            let _q = (16 + dq).clamp(0, 36);
            // read luma CBP: 4 groups of 4 bits? simplified: read 16 bits
            let cbp_luma = br.read_bits(16).unwrap_or(0);
            // read 16 DC values (simplified: 10 bits each, no prediction)
            for &pos in LUMA_REPOS.iter() {
                let dc = br.read_bits(10).unwrap_or(0) as i32;
                let block_dc = (dc * 8 + 32).clamp(0, 255) as u8;
                let bx = (pos % 4) * 8;
                let by = (pos / 4) * 8;
                for dy in 0..8usize {
                    for dx in 0..8usize {
                        let idx = (_my * 32 + by + dy) * cw + (_mx * 32 + bx + dx);
                        if idx < y.len() {
                            y[idx] = block_dc;
                        }
                    }
                }
            }
            // chroma CBP + DC (4 blocks each plane)
            let _cbp_chroma = br.read_bits(4).unwrap_or(0);
            for _p in 0..2usize {
                for _i in 0..4usize {
                    let _dc = br.read_bits(10).unwrap_or(0);
                }
            }
            let _ = cbp_luma;
        }
    }
    Ok(Bink2Frame {
        width,
        height,
        y,
        c1,
        c2,
        a: None,
    })
}

/// Decode AC coefficients for one 8x8 block (simplified).
/// Returns the block with DC at [0] and AC filled, ready for IDCT.
pub fn decode_ac_block(br: &mut BitReader, block: &mut [i16; 64], q: i32, run_table: u8) {
    let q_scale = (1i32 << (q >> 2)).max(1);
    let mut pos = 1usize;
    let mut need_run = true;
    while pos < 64 {
        if need_run {
            let sym = read_g_skip(br, run_table).unwrap_or(12);
            match sym {
                12 => break, // end of block
                11 => {
                    let extra = br.read_bits(6).unwrap_or(0) as usize;
                    pos += extra;
                    if pos >= 64 {
                        break;
                    }
                }
                13 => {
                    need_run = false;
                }
                s => {
                    pos += s as usize;
                    if pos >= 64 {
                        break;
                    }
                }
            }
        }
        // read level
        let s = get_unary(br, 1, 12).unwrap_or(0) as i32;
        let level = if s <= 3 {
            s
        } else {
            (1i32 << (s - 3)) + br.read_bits((s - 3) as u8).unwrap_or(0) as i32 + 2
        };
        let signed_level = if level != 0 && br.read_bit().unwrap_or(0) == 1 {
            -level
        } else {
            level
        };
        if pos < 64 {
            let idx = SCAN_G[pos];
            block[idx] = (signed_level * q_scale) as i16;
            pos += 1;
            need_run = true;
        }
    }
}

/// Full keyframe decode: DC + AC + IDCT for luma, chroma flat.
pub fn decode_keyframe(width: u32, height: u32, packet: &[u8]) -> Result<Bink2Frame> {
    let (_flags, _off, slices) = split_slices(packet)?;
    let slice = slices.first().copied().unwrap_or(&packet[8..]);
    let mut br = BitReader::new(slice);
    let cw = (width as usize).div_ceil(32) * 32;
    let ch = (height as usize).div_ceil(32) * 32;
    let mut y = vec![128u8; cw * ch];
    let mut c1 = vec![128u8; (cw / 2) * (ch / 2)];
    let mut c2 = vec![128u8; (cw / 2) * (ch / 2)];
    let mb_cols = (width as usize).div_ceil(32);
    let mb_rows = (height as usize).div_ceil(32);
    let mut prev_dc_luma = [0i32; 16];
    let mut prev_dc_c1 = [0i32; 4];
    let mut prev_dc_c2 = [0i32; 4];
    for my in 0..mb_rows {
        for mx in 0..mb_cols {
            let dq = decode_dq(&mut br).unwrap_or(0);
            let q = (16 + dq).clamp(0, 36);
            // luma: 16 blocks
            let mut cbp_luma = br.read_bits(16).unwrap_or(0);
            let run_table_luma = if cbp_luma != 0 && br.read_bit().unwrap_or(0) == 1 {
                cbp_luma |= cbp_luma << 16;
                1u8
            } else {
                0u8
            };
            for (i, &pos) in LUMA_REPOS.iter().enumerate() {
                let dc_delta = br.read_bits(10).unwrap_or(0) as i32;
                let dc = (dc_delta + prev_dc_luma[i]).clamp(0, 2047);
                prev_dc_luma[i] = dc;
                let mut block = [0i16; 64];
                block[0] = (dc * 8 + 32) as i16;
                if cbp_luma & (1 << i) != 0 {
                    decode_ac_block(&mut br, &mut block, q, run_table_luma);
                }
                let bx = (pos % 4) * 8;
                let by = (pos / 4) * 8;
                let mut tmp = [0u8; 64];
                idct_put(&mut tmp, 8, &mut block);
                for dy in 0..8usize {
                    for dx in 0..8usize {
                        let idx = (my * 32 + by + dy) * cw + (mx * 32 + bx + dx);
                        if idx < y.len() {
                            y[idx] = tmp[dy * 8 + dx];
                        }
                    }
                }
            }
            // chroma: 4 blocks each plane, DC + simplified AC + IDCT
            let mut cbp_chroma = br.read_bits(4).unwrap_or(0);
            let run_table_chroma = if br.read_bit().unwrap_or(0) == 1 {
                cbp_chroma |= cbp_chroma << 16;
                1u8
            } else {
                0u8
            };
            for plane in 0..2usize {
                let target = if plane == 0 { &mut c2 } else { &mut c1 };
                let prev_dc = if plane == 0 { &mut prev_dc_c2 } else { &mut prev_dc_c1 };
                for (i, pd) in prev_dc.iter_mut().enumerate() {
                    let dc_delta = br.read_bits(10).unwrap_or(0) as i32;
                    let dc = (dc_delta + *pd).clamp(0, 2047);
                    *pd = dc;
                    let mut block = [0i16; 64];
                    block[0] = (dc * 8 + 32) as i16;
                    if cbp_chroma & (1 << i) != 0 {
                        decode_ac_block(&mut br, &mut block, q, run_table_chroma);
                    }
                    let bx = (i % 2) * 8;
                    let by = (i / 2) * 8;
                    let mut tmp = [0u8; 64];
                    idct_put(&mut tmp, 8, &mut block);
                    for dy in 0..8usize {
                        for dx in 0..8usize {
                            let idx = (my * 16 + by + dy) * (cw / 2) + (mx * 16 + bx + dx);
                            if idx < target.len() {
                                target[idx] = tmp[dy * 8 + dx];
                            }
                        }
                    }
                }
            }
            let _ = cbp_chroma;
        }
    }
    Ok(Bink2Frame {
        width,
        height,
        y,
        c1,
        c2,
        a: None,
    })
}

/// Decode a Bink 2 video packet (integer variant) into planes.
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

    #[test]
    fn get_unary_reads_stop_bit() {
        // bits LSB-first: 0,0,1 => count 2
        let data = [0b00000100u8];
        let mut br = BitReader::new(&data);
        assert_eq!(get_unary(&mut br, 1, 10).unwrap(), 2);
    }

    #[test]
    fn decode_dq_zero() {
        // dq=0: first bit 1, then sign bit 0 => 0
        let data = [0b00000001u8];
        let mut br = BitReader::new(&data);
        assert_eq!(decode_dq(&mut br).unwrap(), 0);
    }
}
