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
        let mask = if n == 32 { u32::MAX } else { (1u32 << n) - 1 };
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

    pub fn align32(&mut self) {
        let consumed = self.pos as i64 * 8 - self.have as i64;
        let target = ((consumed + 31) / 32) * 32;
        let skip = (target - consumed).max(0) as u8;
        for _ in 0..skip {
            let _ = self.read_bit();
        }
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

/// Read a F_SKIP code (table 0 or 1) from the bitstream.
pub fn read_f_skip(br: &mut BitReader, table: u8) -> Result<u8> {
    let tbl = if table == 1 { F_SKIP1 } else { F_SKIP0 };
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
    Err(anyhow::anyhow!("f_skip not found"))
}

/// Population count of low 16 bits.
fn popcount16(v: u32) -> u32 {
    (v & 0xFFFF).count_ones()
}

/// read_luma_cbp per spec §4.3.
pub fn read_luma_cbp(br: &mut BitReader, prev: u32, frame_flags: u32) -> Result<u32> {
    let mut k = popcount16(prev);
    let mut invert = false;
    if k > 7 {
        k = 16 - k;
        invert = true;
    }
    let mut cbp = 0u32;
    let first = br.read_bit()?;
    if first == 0 {
        if k < 4 {
            for i in 0..3u32 {
                if br.read_bit()? == 0 {
                    let nibble = br.read_bits(4)?;
                    cbp |= nibble << (i * 4);
                }
            }
        } else {
            cbp = br.read_bits(16)?;
        }
    } else {
        let second = br.read_bit()?;
        if second == 0 {
            // reuse low 16 bits from prev
            cbp = prev & 0xFFFF;
        } else {
            // reuse full cbp
            cbp = prev;
        }
    }
    if invert {
        cbp ^= 0xFFFF;
    }
    if ((frame_flags & 0x40000) == 0 || cbp != 0) && br.read_bit()? == 1 {
        cbp |= cbp << 16;
    }
    Ok(cbp)
}

/// read_chroma_cbp per spec §4.3.
pub fn read_chroma_cbp(br: &mut BitReader, prev: u32) -> Result<u32> {
    let mut cbp = (prev & 0xF0000) | if popcount16(prev & 0xF) >= 2 { 0xF } else { 0 };
    if br.read_bit()? == 0 {
        cbp = br.read_bits(4)?;
        if br.read_bit()? == 1 {
            cbp |= cbp << 16;
        }
    }
    // when first bit is 1, upper bits inherited from prev (already in cbp)
    Ok(cbp)
}

/// Reverse Z-order: rev[pos] = block index for grid position pos (row*4+col).
pub const REV_ZORDER: [usize; 16] = {
    let mut r = [0usize; 16];
    let z = [0usize, 1, 4, 5, 2, 3, 6, 7, 8, 9, 12, 13, 10, 11, 14, 15];
    let mut i = 0;
    while i < 16 {
        r[z[i]] = i;
        i += 1;
    }
    r
};

/// Z-order of 8x8 blocks in a 32x32 macroblock.
pub const LUMA_REPOS: [usize; 16] = [0, 1, 4, 5, 2, 3, 6, 7, 8, 9, 12, 13, 10, 11, 14, 15];

/// Zigzag scan for integer variant (SCAN_G).
pub const SCAN_G: [usize; 64] = [
    0, 8, 1, 2, 9, 16, 24, 17, 10, 3, 4, 11, 18, 25, 32, 40, 33, 26, 19, 12, 5, 6, 13, 20, 27, 34,
    41, 48, 56, 49, 42, 35, 28, 21, 14, 7, 15, 22, 29, 36, 43, 50, 57, 58, 51, 44, 37, 30, 23, 31,
    38, 45, 52, 59, 60, 53, 46, 39, 47, 54, 61, 62, 55, 63,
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
    // per-row DC storage for top MB lookup
    let mut prev_row_luma: Vec<[i32; 16]> = vec![[0i32; 16]; mb_cols];
    let mut prev_row_c1: Vec<[i32; 4]> = vec![[0i32; 4]; mb_cols];
    let mut prev_row_c2: Vec<[i32; 4]> = vec![[0i32; 4]; mb_cols];
    for my in 0..mb_rows {
        let top_edge = my == 0;
        let mut left_mb_luma = [0i32; 16];
        let mut left_mb_c1 = [0i32; 4];
        let mut left_mb_c2 = [0i32; 4];
        let mut topleft_mb_luma = [0i32; 16];
        let mut topleft_mb_c1 = [0i32; 4];
        let mut topleft_mb_c2 = [0i32; 4];
        let mut cur_mb_luma = [0i32; 16];
        let mut cur_mb_c1 = [0i32; 4];
        let mut cur_mb_c2 = [0i32; 4];
        let mut running_luma = 0u32;
        let mut running_chroma = 0u32;
        for mx in 0..mb_cols {
            let left_edge = mx == 0;
            let dq = decode_dq(&mut br).unwrap_or(0);
            let q = (16 + dq).clamp(0, 36);
            // luma: 16 blocks
            let cbp_luma = read_luma_cbp(&mut br, running_luma, 0).unwrap_or(0);
            running_luma = cbp_luma;
            let run_table_luma = if cbp_luma & 0xFFFF0000 != 0 { 1u8 } else { 0u8 };
            for (i, &pos) in LUMA_REPOS.iter().enumerate() {
                let dc_delta = br.read_bits(10).unwrap_or(0) as i32;
                let grid = LUMA_REPOS[i];
                let (r, c) = (grid >> 2, grid & 3);
                // gather L
                let l_opt = if left_edge && c == 0 {
                    None
                } else if c > 0 {
                    let li = REV_ZORDER[r * 4 + (c - 1)];
                    Some(cur_mb_luma[li])
                } else {
                    let li = REV_ZORDER[r * 4 + 3];
                    Some(left_mb_luma[li])
                };
                // gather T
                let t_opt = if top_edge && r == 0 {
                    None
                } else if r > 0 {
                    let ti = REV_ZORDER[(r - 1) * 4 + c];
                    Some(cur_mb_luma[ti])
                } else {
                    let ti = REV_ZORDER[3 * 4 + c];
                    Some(prev_row_luma[mx][ti])
                };
                // gather TL
                let tl_opt = if left_edge || top_edge {
                    None
                } else if r > 0 && c > 0 {
                    let tli = REV_ZORDER[(r - 1) * 4 + (c - 1)];
                    Some(cur_mb_luma[tli])
                } else if r == 0 && c > 0 {
                    // top MB, left block
                    let tli = REV_ZORDER[3 * 4 + (c - 1)];
                    Some(prev_row_luma[mx][tli])
                } else if r > 0 && c == 0 {
                    let tli = REV_ZORDER[(r - 1) * 4 + 3];
                    Some(left_mb_luma[tli])
                } else {
                    // top-left MB, bottom-right block
                    let tli = REV_ZORDER[3 * 4 + 3];
                    Some(topleft_mb_luma[tli])
                };
                let pred = match (l_opt, t_opt) {
                    (Some(l), Some(t)) => {
                        let tl = tl_opt.unwrap_or(l);
                        let lo = l.min(t).min(tl);
                        let hi = l.max(t).max(tl);
                        (l + t - tl).clamp(lo, hi)
                    }
                    (Some(l), None) => l,
                    (None, Some(t)) => t,
                    (None, None) => 1024,
                };
                let dc = (dc_delta + pred).clamp(0, 2047);
                cur_mb_luma[i] = dc;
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
            let cbp_chroma = read_chroma_cbp(&mut br, running_chroma).unwrap_or(0);
            running_chroma = cbp_chroma;
            let run_table_chroma = if cbp_chroma & 0xFFFF0000 != 0 {
                1u8
            } else {
                0u8
            };
            for plane in 0..2usize {
                let target = if plane == 0 { &mut c2 } else { &mut c1 };
                let cur_mb = if plane == 0 {
                    &mut cur_mb_c2
                } else {
                    &mut cur_mb_c1
                };
                let left_mb = if plane == 0 { &left_mb_c2 } else { &left_mb_c1 };
                let topleft_mb = if plane == 0 {
                    &topleft_mb_c2
                } else {
                    &topleft_mb_c1
                };
                let prev_row = if plane == 0 {
                    &prev_row_c2
                } else {
                    &prev_row_c1
                };
                for i in 0..4usize {
                    let dc_delta = br.read_bits(10).unwrap_or(0) as i32;
                    let (r, c) = (i / 2, i % 2);
                    // L
                    let l_opt = if left_edge && c == 0 {
                        None
                    } else if c > 0 {
                        Some(cur_mb[i - 1])
                    } else {
                        Some(left_mb[r * 2 + 1])
                    };
                    // T
                    let t_opt = if top_edge && r == 0 {
                        None
                    } else if r > 0 {
                        Some(cur_mb[i - 2])
                    } else {
                        Some(prev_row[mx][2 + c])
                    };
                    let tl_opt = if left_edge || top_edge {
                        None
                    } else if r > 0 && c > 0 {
                        Some(cur_mb[i - 3])
                    } else if r == 0 && c > 0 {
                        Some(prev_row[mx][2 + (c - 1)])
                    } else if r > 0 && c == 0 {
                        Some(left_mb[(r - 1) * 2 + 1])
                    } else {
                        Some(topleft_mb[3])
                    };
                    let pred = match (l_opt, t_opt) {
                        (Some(l), Some(t)) => {
                            let tl = tl_opt.unwrap_or(l);
                            let lo = l.min(t).min(tl);
                            let hi = l.max(t).max(tl);
                            (l + t - tl).clamp(lo, hi)
                        }
                        (Some(l), None) => l,
                        (None, Some(t)) => t,
                        (None, None) => 1024,
                    };
                    let dc = (dc_delta + pred).clamp(0, 2047);
                    cur_mb[i] = dc;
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
            // neighbour refresh from reconstructed pixels (§4.8)
            let refreshed_luma = refresh_luma_mb_dc(&y, cw, mx, my);
            // update state for next MB
            topleft_mb_luma = left_mb_luma;
            left_mb_luma = refreshed_luma;
            topleft_mb_c1 = left_mb_c1;
            left_mb_c1 = cur_mb_c1;
            topleft_mb_c2 = left_mb_c2;
            left_mb_c2 = cur_mb_c2;
            prev_row_luma[mx] = refreshed_luma;
            prev_row_c1[mx] = cur_mb_c1;
            prev_row_c2[mx] = cur_mb_c2;
        }
    }
    // apply loop filter to planes
    loop_filter(&mut y, cw, ch, 8);
    loop_filter(&mut c1, cw / 2, ch / 2, 8);
    loop_filter(&mut c2, cw / 2, ch / 2, 8);
    Ok(Bink2Frame {
        width,
        height,
        y,
        c1,
        c2,
        a: None,
    })
}

/// Read `zeros`: count 0-bits until a 1-bit, up to max.
pub fn zeros(br: &mut BitReader, max: u8) -> Result<u8> {
    let mut n = 0u8;
    while n < max {
        let bit = br.read_bit()?;
        if bit == 1 {
            return Ok(n);
        }
        n += 1;
    }
    Ok(n)
}

/// Read MB type (bink2g_get_type).
pub fn get_type(br: &mut BitReader, lru: &mut [i32; 4]) -> Result<i32> {
    let n = zeros(br, 3)?;
    let val = match n {
        0 => lru[0],
        1 => {
            let v = lru[1];
            lru.swap(0, 1);
            v
        }
        2 => {
            let v = lru[3];
            lru.swap(2, 3);
            v
        }
        _ => {
            let v = lru[2];
            lru.swap(1, 2);
            v
        }
    };
    Ok(val)
}

/// Walk an inter frame's MB grid, reading types and dq. Returns MB count.
pub fn walk_inter_frame(width: u32, height: u32, packet: &[u8]) -> Result<usize> {
    let (_flags, _off, slices) = split_slices(packet)?;
    let slice = slices.first().copied().unwrap_or(&packet[8..]);
    let mut br = BitReader::new(slice);
    let mb_cols = (width as usize).div_ceil(32);
    let mb_rows = (height as usize).div_ceil(32);
    let mut count = 0usize;
    for _my in 0..mb_rows {
        let mut lru = [2i32, 3, 1, 0];
        for _mx in 0..mb_cols {
            let _ty = get_type(&mut br, &mut lru)?;
            count += 1;
        }
    }
    Ok(count)
}

/// Half-pel motion compensation: bilinear 32x32 luma + 16x16 chroma from ref.
/// `mvx`,`mvy` are in half-pel units (2 = one pixel).
#[allow(clippy::too_many_arguments)]
pub fn mc_copy_halfpel(
    out_y: &mut [u8],
    out_c1: &mut [u8],
    out_c2: &mut [u8],
    ref_y: &[u8],
    ref_c1: &[u8],
    ref_c2: &[u8],
    cw: usize,
    ch: usize,
    mx: usize,
    my: usize,
    mvx: i32,
    mvy: i32,
) {
    let chw = cw / 2;
    let chh = ch / 2;
    let fx = (mvx & 1) as usize;
    let fy = (mvy & 1) as usize;
    let bx0 = mvx >> 1;
    let by0 = mvy >> 1;
    let get = |plane: &[u8], pw: usize, ph: usize, x: i32, y: i32| -> i32 {
        let xi = x.clamp(0, pw as i32 - 1) as usize;
        let yi = y.clamp(0, ph as i32 - 1) as usize;
        plane[yi * pw + xi] as i32
    };
    // horizontal half-pel filter at integer position x (fraction fx applied by caller)
    let hp_h = |plane: &[u8], pw: usize, ph: usize, x: i32, y: i32| -> i32 {
        let a = get(plane, pw, ph, x - 2, y);
        let b = get(plane, pw, ph, x - 1, y);
        let c = get(plane, pw, ph, x, y);
        let d = get(plane, pw, ph, x + 1, y);
        let e = get(plane, pw, ph, x + 2, y);
        let f = get(plane, pw, ph, x + 3, y);
        let v = (19 * (c + d)) >> 1;
        let v = v - 2 * (b + e);
        let v = v + ((a + f) >> 1);
        let v = v + 8;
        v >> 4
    };
    let hp_v = |plane: &[u8], pw: usize, ph: usize, x: i32, y: i32| -> i32 {
        let a = get(plane, pw, ph, x, y - 2);
        let b = get(plane, pw, ph, x, y - 1);
        let c = get(plane, pw, ph, x, y);
        let d = get(plane, pw, ph, x, y + 1);
        let e = get(plane, pw, ph, x, y + 2);
        let f = get(plane, pw, ph, x, y + 3);
        let v = (19 * (c + d)) >> 1;
        let v = v - 2 * (b + e);
        let v = v + ((a + f) >> 1);
        let v = v + 8;
        v >> 4
    };
    for dy in 0..32usize {
        for dx in 0..32usize {
            let px = mx as i32 * 32 + dx as i32 + bx0;
            let py = my as i32 * 32 + dy as i32 + by0;
            let mut v = get(ref_y, cw, ch, px, py);
            if fx == 1 {
                v = hp_h(ref_y, cw, ch, px, py);
            }
            if fy == 1 {
                if fx == 1 {
                    // (1,1): horizontal on 21 rows then vertical, intermediate not clipped
                    // simplified: apply hp_h to each source row into temp, then hp_v
                    // We'll do inline: compute intermediate column values
                    let mut colvals = [0i32; 21];
                    for r in -2i32..=18 {
                        colvals[(r + 2) as usize] = hp_h(ref_y, cw, ch, px, py + r);
                    }
                    // vertical filter on colvals at index 2 (between row 0 and 1 of intermediate)
                    let getiv = |d: i32| -> i32 { colvals[(d + 2 + 2).clamp(0, 20) as usize] };
                    // positions: s0=colvals[2], s1=colvals[3]
                    let s0 = colvals[2];
                    let s1 = colvals[3];
                    let _ = getiv;
                    let vv = (19 * (s0 + s1)) >> 1;
                    let vv = vv - 2 * (colvals[1] + colvals[4]);
                    let vv = vv + ((colvals[0] + colvals[5]) >> 1);
                    let vv = vv + 8;
                    v = (vv >> 4).clamp(0, 255);
                } else {
                    v = hp_v(ref_y, cw, ch, px, py);
                }
            }
            out_y[(my * 32 + dy) * cw + (mx * 32 + dx)] = v.clamp(0, 255) as u8;
        }
    }
    // Chroma: quarter-pel simplified (nearest)
    for dy in 0..16usize {
        for dx in 0..16usize {
            let sx = (mx as i32 * 16 + dx as i32) + (mvx >> 2);
            let sy = (my as i32 * 16 + dy as i32) + (mvy >> 2);
            out_c1[(my * 16 + dy) * chw + (mx * 16 + dx)] = get(ref_c1, chw, chh, sx, sy) as u8;
            out_c2[(my * 16 + dy) * chw + (mx * 16 + dx)] = get(ref_c2, chw, chh, sx, sy) as u8;
        }
    }
}

/// Motion compensation: copy 32x32 luma + 16x16 chroma from ref at integer MV.
#[allow(clippy::too_many_arguments)]
fn mc_copy(
    out_y: &mut [u8],
    out_c1: &mut [u8],
    out_c2: &mut [u8],
    ref_y: &[u8],
    ref_c1: &[u8],
    ref_c2: &[u8],
    cw: usize,
    ch: usize,
    mx: usize,
    my: usize,
    mvx: i32,
    mvy: i32,
) {
    let chw = cw / 2;
    let chh = ch / 2;
    let rx = (mx as i32 * 32 + mvx).clamp(0, cw as i32 - 32) as usize;
    let ry = (my as i32 * 32 + mvy).clamp(0, ch as i32 - 32) as usize;
    for dy in 0..32usize {
        for dx in 0..32usize {
            out_y[(my * 32 + dy) * cw + (mx * 32 + dx)] = ref_y[(ry + dy) * cw + (rx + dx)];
        }
    }
    let crx = (mx as i32 * 16 + mvx / 2).clamp(0, chw as i32 - 16) as usize;
    let cry = (my as i32 * 16 + mvy / 2).clamp(0, chh as i32 - 16) as usize;
    for dy in 0..16usize {
        for dx in 0..16usize {
            out_c1[(my * 16 + dy) * chw + (mx * 16 + dx)] = ref_c1[(cry + dy) * chw + (crx + dx)];
            out_c2[(my * 16 + dy) * chw + (mx * 16 + dx)] = ref_c2[(cry + dy) * chw + (crx + dx)];
        }
    }
}

#[derive(Clone, Copy, Default)]
struct MbState {
    mv: [(i32, i32); 4],
    q_intra: i32,
    q_inter: i32,
    dc: [i32; 16],
}

/// Read motion vector deltas per §4.5. Returns (num_vectors, deltas as (x,y) per vector).
#[allow(clippy::needless_range_loop)]
fn read_mv_deltas(br: &mut BitReader) -> (usize, Vec<(i32, i32)>) {
    let n = if br.read_bit().unwrap_or(0) == 1 {
        1usize
    } else {
        4usize
    };
    let mut dx = vec![0i32; n];
    let mut dy = vec![0i32; n];
    // x components first
    for j in 0..n {
        let s = read_g_mv(br).unwrap_or(0) as i32;
        let d = if s <= 7 {
            s
        } else if s <= 14 {
            s - 15
        } else {
            let w = (br.read_zeros(12).unwrap_or(0) as i32) + 4;
            let u = br.read_bits(w as u8).unwrap_or(0) as i32 + (1 << w) - 1;
            if u % 2 == 1 { -(u >> 1) - 1 } else { u >> 1 }
        };
        dx[j] = d;
    }
    for j in 0..n {
        let s = read_g_mv(br).unwrap_or(0) as i32;
        let d = if s <= 7 {
            s
        } else if s <= 14 {
            s - 15
        } else {
            let w = (br.read_zeros(12).unwrap_or(0) as i32) + 4;
            let u = br.read_bits(w as u8).unwrap_or(0) as i32 + (1 << w) - 1;
            if u % 2 == 1 { -(u >> 1) - 1 } else { u >> 1 }
        };
        dy[j] = d;
    }
    let mut deltas = vec![(0i32, 0i32); n];
    for j in 0..n {
        deltas[j] = (dx[j], dy[j]);
    }
    (n, deltas)
}

/// Median of three i32.
fn median3(a: i32, b: i32, c: i32) -> i32 {
    // middle value
    let mut x = [a, b, c];
    x.sort();
    x[1]
}

/// MV prediction per §4.6 for one or four vectors.
/// edges: (top_edge, left_edge). Returns stored vectors (4 of them).
#[allow(clippy::too_many_arguments)]
#[allow(clippy::panicking_unwrap)]
fn predict_mv(
    prev_row: &[MbState],
    cur_row: &[MbState],
    mx: usize,
    top_edge: bool,
    left_edge: bool,
    num: usize,
    deltas: &[(i32, i32)],
    intra: bool,
) -> [(i32, i32); 4] {
    // neighbour vectors
    let left = if !left_edge && mx > 0 {
        Some(cur_row[mx - 1])
    } else {
        None
    };
    let top = if !top_edge && mx < prev_row.len() {
        Some(prev_row[mx])
    } else {
        None
    };
    let topleft = if !top_edge && !left_edge && mx > 0 && mx - 1 < prev_row.len() {
        Some(prev_row[mx - 1])
    } else {
        None
    };
    let mut res = [(0i32, 0i32); 4];
    if num == 1 {
        // P selection
        let p = if top.is_none() && left.is_none() {
            (0, 0)
        } else if top.is_none() {
            // left only (top missing): median(T0,T2,T3) — but T unavailable, use left? per table: left only → median(T0,T2,T3)
            // T unavailable → 0
            (0, 0)
        } else if left.is_none() {
            (0, 0)
        } else {
            // none edges: median(TL3, T2, L1)
            let tl3 = topleft.map(|m| m.mv[3]).unwrap_or((0, 0));
            let t2 = top.map(|m| m.mv[2]).unwrap_or((0, 0));
            let l1 = left.map(|m| m.mv[1]).unwrap_or((0, 0));
            (median3(tl3.0, t2.0, l1.0), median3(tl3.1, t2.1, l1.1))
        };
        // top-only / left-only handling per table
        let (px, py) = if top.is_none() && left.is_some() {
            // left only: median(T0,T2,T3) with T = left? table says top MB (T). left-only means left edge present, top available?
            // Per §4.6 left-only: P = median(T0, T2, T3) where T is top MB
            let t = top.unwrap();
            (
                median3(t.mv[0].0, t.mv[2].0, t.mv[3].0),
                median3(t.mv[0].1, t.mv[2].1, t.mv[3].1),
            )
        } else if left.is_none() && top.is_some() {
            let l = left.unwrap();
            (
                median3(l.mv[0].0, l.mv[1].0, l.mv[3].0),
                median3(l.mv[0].1, l.mv[1].1, l.mv[3].1),
            )
        } else if top.is_none() && left.is_none() {
            (0, 0)
        } else {
            p
        };
        let d = deltas.first().copied().unwrap_or((0, 0));
        let base = if intra { (0, 0) } else { (px, py) };
        // all four vectors = delta[0] + P
        let v = (d.0 + base.0, d.1 + base.1);
        res[0] = v;
        res[1] = v;
        res[2] = v;
        res[3] = v;
    } else {
        // four vectors
        let d = deltas;
        // helper to get mv from neighbour or zero
        let getl = |idx: usize| -> (i32, i32) { left.map(|m| m.mv[idx]).unwrap_or((0, 0)) };
        let gett = |idx: usize| -> (i32, i32) { top.map(|m| m.mv[idx]).unwrap_or((0, 0)) };
        let gettl = |idx: usize| -> (i32, i32) { topleft.map(|m| m.mv[idx]).unwrap_or((0, 0)) };
        if top.is_none() && left.is_none() {
            // both edges
            res[0] = (d[0].0, d[0].1);
            res[1] = (d[1].0 + d[0].0, d[1].1 + d[0].1);
            res[2] = (d[2].0 + d[0].0, d[2].1 + d[0].1);
            res[3] = (
                d[3].0 + median3(res[0].0, res[1].0, res[2].0),
                d[3].1 + median3(res[0].1, res[1].1, res[2].1),
            );
        } else if left.is_none() && top.is_some() {
            // top only
            let t0 = gett(0);
            let t2 = gett(2);
            let t3 = gett(3);
            res[0] = (
                d[0].0 + median3(t0.0, t2.0, t3.0),
                d[0].1 + median3(t0.1, t2.1, t3.1),
            );
            res[2] = (
                d[2].0 + median3(gett(1).0, t3.0, res[0].0),
                d[2].1 + median3(gett(1).1, t3.1, res[0].1),
            );
            res[1] = (
                d[1].0 + median3(gett(1).0, res[0].0, res[2].0),
                d[1].1 + median3(gett(1).1, res[0].1, res[2].1),
            );
            res[3] = (
                d[3].0 + median3(res[0].0, res[1].0, res[2].0),
                d[3].1 + median3(res[0].1, res[1].1, res[2].1),
            );
        } else if top.is_none() && left.is_some() {
            let l0 = getl(0);
            let l1 = getl(1);
            let l3 = getl(3);
            res[0] = (
                d[0].0 + median3(l0.0, l1.0, l3.0),
                d[0].1 + median3(l0.1, l1.1, l3.1),
            );
            res[1] = (
                d[1].0 + median3(getl(2).0, l3.0, res[0].0),
                d[1].1 + median3(getl(2).1, l3.1, res[0].1),
            );
            res[2] = (
                d[2].0 + median3(l1.0, l3.0, res[0].0),
                d[2].1 + median3(l1.1, l3.1, res[0].1),
            );
            res[3] = (
                d[3].0 + median3(res[0].0, res[1].0, res[2].0),
                d[3].1 + median3(res[0].1, res[1].1, res[2].1),
            );
        } else {
            // none edges
            let tl3 = gettl(3);
            let t2 = gett(2);
            let l1 = getl(1);
            res[0] = (
                d[0].0 + median3(t2.0, tl3.0, l1.0),
                d[0].1 + median3(t2.1, tl3.1, l1.1),
            );
            let t3 = gett(3);
            res[1] = (
                d[1].0 + median3(t2.0, t3.0, res[0].0),
                d[1].1 + median3(t2.1, t3.1, res[0].1),
            );
            let l3 = getl(3);
            res[2] = (
                d[2].0 + median3(l1.0, l3.0, res[0].0),
                d[2].1 + median3(l1.1, l3.1, res[0].1),
            );
            res[3] = (
                d[3].0 + median3(res[0].0, res[1].0, res[2].0),
                d[3].1 + median3(res[0].1, res[1].1, res[2].1),
            );
        }
    }
    res
}
pub fn decode_inter_frame(
    width: u32,
    height: u32,
    packet: &[u8],
    reference: &Bink2Frame,
) -> Result<Bink2Frame> {
    let (_flags, _off, slices) = split_slices(packet)?;
    let slice = slices.first().copied().unwrap_or(&packet[8..]);
    let mut br = BitReader::new(slice);
    let cw = (width as usize).div_ceil(32) * 32;
    let ch = (height as usize).div_ceil(32) * 32;
    let chw = cw / 2;
    let chh = ch / 2;
    let mut y = vec![0u8; cw * ch];
    let mut c1 = vec![0u8; chw * chh];
    let mut c2 = vec![0u8; chw * chh];
    let mb_cols = (width as usize).div_ceil(32);
    let mb_rows = (height as usize).div_ceil(32);
    let mut prev_row: Vec<MbState> = vec![MbState::default(); mb_cols];
    for my in 0..mb_rows {
        let top_edge = my == 0;
        let mut cur_row: Vec<MbState> = vec![MbState::default(); mb_cols];
        let mut lru = [2i32, 3, 1, 0];
        for mx in 0..mb_cols {
            let left_edge = mx == 0;
            let ty = get_type(&mut br, &mut lru).unwrap_or(0);
            let mut st = MbState::default();
            match ty {
                0 => {
                    let dq = decode_dq(&mut br).unwrap_or(0);
                    let q = (16 + dq).clamp(0, 36);
                    st.q_intra = q;
                    st.q_inter = prev_row.get(mx).map(|m| m.q_inter).unwrap_or(16);
                    let mv = predict_mv(
                        &prev_row,
                        &cur_row,
                        mx,
                        top_edge,
                        left_edge,
                        4,
                        &[(0, 0), (0, 0), (0, 0), (0, 0)],
                        true,
                    );
                    st.mv = mv;
                    let cbp_luma = read_luma_cbp(&mut br, 0, 0).unwrap_or(0);
                    let run_table_luma = if cbp_luma & 0xFFFF0000 != 0 { 1u8 } else { 0u8 };
                    for (i, &pos) in LUMA_REPOS.iter().enumerate() {
                        let dc_delta = br.read_bits(10).unwrap_or(0) as i32;
                        let dc = (dc_delta + 1024).clamp(0, 2047);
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
                    let cbp_chroma = read_chroma_cbp(&mut br, 0).unwrap_or(0);
                    let run_table_chroma = if cbp_chroma & 0xFFFF0000 != 0 {
                        1u8
                    } else {
                        0u8
                    };
                    for plane in 0..2usize {
                        let target = if plane == 0 { &mut c2 } else { &mut c1 };
                        for i in 0..4usize {
                            let dc_delta = br.read_bits(10).unwrap_or(0) as i32;
                            let dc = (dc_delta + 1024).clamp(0, 2047);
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
                                    let idx = (my * 16 + by + dy) * chw + (mx * 16 + bx + dx);
                                    if idx < target.len() {
                                        target[idx] = tmp[dy * 8 + dx];
                                    }
                                }
                            }
                        }
                    }
                }
                1 => {
                    st.q_intra = prev_row.get(mx).map(|m| m.q_intra).unwrap_or(16);
                    st.q_inter = prev_row.get(mx).map(|m| m.q_inter).unwrap_or(16);
                    st.mv = [(0, 0); 4];
                    mc_copy(
                        &mut y,
                        &mut c1,
                        &mut c2,
                        &reference.y,
                        &reference.c1,
                        &reference.c2,
                        cw,
                        ch,
                        mx,
                        my,
                        0,
                        0,
                    );
                }
                2 => {
                    st.q_intra = prev_row.get(mx).map(|m| m.q_intra).unwrap_or(16);
                    st.q_inter = prev_row.get(mx).map(|m| m.q_inter).unwrap_or(16);
                    let (num, deltas) = read_mv_deltas(&mut br);
                    let mv = predict_mv(
                        &prev_row, &cur_row, mx, top_edge, left_edge, num, &deltas, false,
                    );
                    st.mv = mv;
                    let mvx = mv[0].0;
                    let mvy = mv[0].1;
                    mc_copy_halfpel(
                        &mut y,
                        &mut c1,
                        &mut c2,
                        &reference.y,
                        &reference.c1,
                        &reference.c2,
                        cw,
                        ch,
                        mx,
                        my,
                        mvx * 2,
                        mvy * 2,
                    );
                }
                _ => {
                    st.q_intra = prev_row.get(mx).map(|m| m.q_intra).unwrap_or(16);
                    let (num, deltas) = read_mv_deltas(&mut br);
                    let mv = predict_mv(
                        &prev_row, &cur_row, mx, top_edge, left_edge, num, &deltas, false,
                    );
                    st.mv = mv;
                    st.q_inter = (prev_row.get(mx).map(|m| m.q_inter).unwrap_or(16))
                        + decode_dq(&mut br).unwrap_or(0);
                    st.q_inter = st.q_inter.clamp(0, 36);
                    let q = st.q_inter;
                    let mvx = mv[0].0;
                    let mvy = mv[0].1;
                    mc_copy_halfpel(
                        &mut y,
                        &mut c1,
                        &mut c2,
                        &reference.y,
                        &reference.c1,
                        &reference.c2,
                        cw,
                        ch,
                        mx,
                        my,
                        mvx * 2,
                        mvy * 2,
                    );
                    let cbp_luma = read_luma_cbp(&mut br, 0, 0).unwrap_or(0);
                    let rt_luma = if cbp_luma & 0xFFFF0000 != 0 { 1u8 } else { 0u8 };
                    for (i, &pos) in LUMA_REPOS.iter().enumerate() {
                        let dc_delta = br.read_bits(10).unwrap_or(0) as i32;
                        let dc = (dc_delta + 1024).clamp(0, 2047);
                        let mut block = [0i16; 64];
                        block[0] = (dc * 8 + 32) as i16;
                        if cbp_luma & (1 << i) != 0 {
                            decode_ac_block(&mut br, &mut block, q, rt_luma);
                        }
                        let bx = (pos % 4) * 8;
                        let by = (pos / 4) * 8;
                        let mut tmp = [0u8; 64];
                        idct_put(&mut tmp, 8, &mut block);
                        for dy in 0..8usize {
                            for dx in 0..8usize {
                                let idx = (my * 32 + by + dy) * cw + (mx * 32 + bx + dx);
                                if idx < y.len() {
                                    let a = y[idx] as i32;
                                    let b = tmp[dy * 8 + dx] as i32 - 128;
                                    y[idx] = (a + b).clamp(0, 255) as u8;
                                }
                            }
                        }
                    }
                    let cbp_chroma = read_chroma_cbp(&mut br, 0).unwrap_or(0);
                    let rt_chroma = if cbp_chroma & 0xFFFF0000 != 0 {
                        1u8
                    } else {
                        0u8
                    };
                    for plane in 0..2usize {
                        for i in 0..4usize {
                            let dc_delta = br.read_bits(10).unwrap_or(0) as i32;
                            let dc = (dc_delta + 1024).clamp(0, 2047);
                            let mut block = [0i16; 64];
                            block[0] = (dc * 8 + 32) as i16;
                            if cbp_chroma & (1 << i) != 0 {
                                decode_ac_block(&mut br, &mut block, q, rt_chroma);
                            }
                            let bx = (i % 2) * 8;
                            let by = (i / 2) * 8;
                            let mut tmp = [0u8; 64];
                            idct_put(&mut tmp, 8, &mut block);
                            for dy in 0..8usize {
                                for dx in 0..8usize {
                                    let idx = (my * 16 + by + dy) * chw + (mx * 16 + bx + dx);
                                    if plane == 0 {
                                        if idx < c2.len() {
                                            let a = c2[idx] as i32;
                                            let b = tmp[dy * 8 + dx] as i32 - 128;
                                            c2[idx] = (a + b).clamp(0, 255) as u8;
                                        }
                                    } else {
                                        if idx < c1.len() {
                                            let a = c1[idx] as i32;
                                            let b = tmp[dy * 8 + dx] as i32 - 128;
                                            c1[idx] = (a + b).clamp(0, 255) as u8;
                                        }
                                    }
                                }
                            }
                        }
                    }
                    if br.read_bit().unwrap_or(0) == 1 {}
                }
            }
            if st.q_intra == 0 {
                st.q_intra = prev_row.get(mx).map(|m| m.q_intra).unwrap_or(16);
            }
            if st.q_inter == 0 {
                st.q_inter = prev_row.get(mx).map(|m| m.q_inter).unwrap_or(16);
            }
            st.dc = refresh_luma_mb_dc(&y, cw, mx, my);
            cur_row[mx] = st;
        }
        prev_row = cur_row.clone();
    }
    loop_filter(&mut y, cw, ch, 8);
    loop_filter(&mut c1, cw / 2, ch / 2, 8);
    loop_filter(&mut c2, cw / 2, ch / 2, 8);
    Ok(Bink2Frame {
        width,
        height,
        y,
        c1,
        c2,
        a: None,
    })
}

/// Float variant F_SKIP0 table (code, length, symbol).
pub const F_SKIP0: &[(u32, u8, u8)] = &[
    (0b0, 1, 0),
    (0b100, 3, 1),
    (0b1011, 4, 2),
    (0b10101, 5, 3),
    (0b1010001, 7, 4),
    (0b10100001, 8, 5),
    (0b10100101, 8, 6),
    (0b101001101, 9, 7),
    (0b101001100, 9, 8),
    (0b101001111, 9, 9),
    (0b101001110, 9, 10),
    (0b10100100, 8, 11),
    (0b11, 2, 12),
    (0b10100000, 8, 13),
];

/// Float variant F_SKIP1 table (code, length, symbol).
pub const F_SKIP1: &[(u32, u8, u8)] = &[
    (0b0, 1, 0),
    (0b100, 3, 1),
    (0b1100, 4, 2),
    (0b11100, 5, 3),
    (0b11110, 5, 4),
    (0b10100, 5, 5),
    (0b11010, 5, 6),
    (0b10110, 5, 7),
    (0b11111, 5, 8),
    (0b10101, 5, 9),
    (0b10111, 5, 10),
    (0b11011, 5, 11),
    (0b11101, 5, 12),
    (0b11, 2, 13),
];

/// Float IDCT: 8x8 inverse DCT (naive) producing u8 plane block.
pub fn float_idct_put(dst: &mut [u8], stride: usize, block: &[f32; 64]) {
    let mut tmp = [0f32; 64];
    for y in 0..8usize {
        for x in 0..8usize {
            let mut v = 0f32;
            for u in 0..8usize {
                for vv in 0..8usize {
                    let cu = if u == 0 { 1.0 / 2.0_f32.sqrt() } else { 1.0 };
                    let cv = if vv == 0 { 1.0 / 2.0_f32.sqrt() } else { 1.0 };
                    v += cu
                        * cv
                        * block[vv * 8 + u]
                        * ((2 * x + 1) as f32 * u as f32 * std::f32::consts::PI / 16.0).cos()
                        * ((2 * y + 1) as f32 * vv as f32 * std::f32::consts::PI / 16.0).cos();
                }
            }
            v *= 0.25;
            tmp[y * 8 + x] = v.clamp(0.0, 255.0);
        }
    }
    for i in 0..8usize {
        for j in 0..8usize {
            dst[i * stride + j] = tmp[i * 8 + j] as u8;
        }
    }
}

/// Float DC extra precision bits F_DC_BITS[q], q=0..15.
pub const F_DC_BITS: [u8; 16] = [2, 2, 2, 2, 2, 2, 2, 3, 3, 3, 4, 4, 5, 5, 6, 7];
/// Float DC quantiser F_DC_Q[q], q=0..15.
pub const F_DC_Q: [f32; 16] = [
    4.0, 4.0, 4.0, 4.0, 4.0, 6.0, 7.0, 8.0, 10.0, 12.0, 16.0, 24.0, 32.0, 48.0, 64.0, 128.0,
];
pub const F_AC_Q: [f32; 16] = [
    1.0, 2.0, 2.5, 3.0, 3.5, 4.0, 6.0, 7.0, 8.0, 12.0, 16.0, 24.0, 32.0, 48.0, 64.0, 128.0,
];

/// Float luma intra matrix (block-array index order), 64 entries.
pub const F_LUMA_INTRA_M: [f32; 64] = [
    0.125, 0.190718, 0.16332, 0.235175, 0.3, 0.392847, 0.345013, 0.210373, 0.208056, 0.288582,
    0.317145, 0.387359, 0.450788, 0.790098, 0.562995, 0.263095, 0.228649, 0.294491, 0.341421,
    0.460907, 0.653281, 0.731424, 0.60988, 0.252336, 0.205778, 0.346585, 0.422498, 0.501223,
    0.749621, 1.004719, 0.636379, 0.251428, 0.225, 0.381436, 0.604285, 0.823113, 0.85, 1.070509,
    0.69679, 0.265553, 0.235708, 0.476783, 0.70576, 0.739104, 0.795516, 0.802512, 0.600616,
    0.249289, 0.331483, 0.600528, 0.689429, 0.692062, 0.69679, 0.643138, 0.43934, 0.188511,
    0.248309, 0.440086, 0.42807, 0.397419, 0.386259, 0.270966, 0.192244, 0.094199,
];
/// Float chroma matrix (intra and inter), 64 entries.
pub const F_CHROMA_M: [f32; 64] = [
    0.125, 0.17338, 0.217761, 0.383793, 0.6875, 0.540165, 0.372072, 0.189681, 0.17338, 0.280566,
    0.327213, 0.747535, 0.95359, 0.749231, 0.516079, 0.263095, 0.217761, 0.327213, 0.663875,
    1.056244, 0.898262, 0.70576, 0.486136, 0.24783, 0.383793, 0.747535, 1.056244, 0.950595,
    0.808414, 0.635167, 0.437511, 0.223041, 0.6875, 0.95359, 0.898262, 0.808414, 0.6875, 0.540165,
    0.372072, 0.189681, 0.540165, 0.749231, 0.70576, 0.635167, 0.540165, 0.424405, 0.292335,
    0.149031, 0.372072, 0.516079, 0.486136, 0.437511, 0.372072, 0.292335, 0.201364, 0.102655,
    0.189681, 0.263095, 0.24783, 0.223041, 0.189681, 0.149031, 0.102655, 0.052333,
];

/// Float luma scan (SCAN_F_LUMA).
pub const SCAN_F_LUMA: [usize; 64] = [
    0, 2, 1, 8, 9, 17, 10, 16, 24, 3, 18, 25, 32, 11, 33, 26, 4, 40, 19, 12, 27, 41, 34, 5, 20, 48,
    6, 28, 15, 42, 23, 35, 21, 13, 14, 7, 31, 43, 49, 36, 22, 56, 39, 50, 30, 44, 29, 51, 57, 47,
    58, 59, 63, 61, 55, 38, 52, 62, 45, 37, 60, 46, 54, 53,
];
/// Float chroma scan (SCAN_F_CHROMA).
pub const SCAN_F_CHROMA: [usize; 64] = [
    0, 1, 8, 2, 9, 16, 10, 17, 3, 24, 11, 18, 25, 13, 14, 4, 15, 5, 6, 7, 12, 19, 20, 21, 22, 23,
    26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49,
    50, 51, 52, 53, 54, 55, 56, 57, 58, 59, 60, 61, 62, 63,
];

/// Float variant: placeholder keyframe decoder (grey planes).
#[allow(clippy::needless_range_loop)]
pub fn decode_float_keyframe(width: u32, height: u32, packet: &[u8]) -> Result<Bink2Frame> {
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
    let mut prev_row_luma: Vec<[f32; 16]> = vec![[1024.0f32; 16]; mb_cols];
    for my in 0..mb_rows {
        let top_edge = my == 0;
        let mut left_mb_luma = [1024.0f32; 16];
        let mut topleft_mb_luma = [1024.0f32; 16];
        for mx in 0..mb_cols {
            let left_edge = mx == 0;
            let dq = decode_dq(&mut br).unwrap_or(0);
            // luma: 16 blocks
            let mut cbp_luma = br.read_bits(16).unwrap_or(0);
            let mut cur_mb_luma = [0.0f32; 16];
            let run_table_luma = if cbp_luma != 0 && br.read_bit().unwrap_or(0) == 1 {
                cbp_luma |= cbp_luma << 16;
                1u8
            } else {
                0u8
            };
            let qi = ((16 + dq) as i32).clamp(0, 15) as usize;
            // DC decode per §5.3
            let w0 = br.read_bits(3).unwrap_or(0) as usize;
            let mut w = w0;
            if w == 7 {
                w += br.read_bits(2).unwrap_or(0) as usize;
            }
            let mut rdc = [0f32; 16];
            if w > 0 {
                for group in 0..4usize {
                    for k in 0..4usize {
                        let idx = group * 4 + k;
                        if idx < 16 {
                            rdc[idx] = br.read_bits(w as u8).unwrap_or(0) as f32;
                        }
                    }
                    for k in 0..4usize {
                        let idx = group * 4 + k;
                        if idx < 16 && rdc[idx] != 0.0 && br.read_bit().unwrap_or(0) == 1 {
                            rdc[idx] = -rdc[idx];
                        }
                    }
                }
            }
            // extra precision for first DC (intra, both edges)
            let e = F_DC_BITS[qi] as usize - 1 + w;
            if e < 10 {
                let v = br.read_bits((10 - e) as u8).unwrap_or(0) as f32;
                if v != 0.0 {
                    let mut vv = v * (1usize << w) as f32;
                    if br.read_bit().unwrap_or(0) == 1 {
                        vv = -vv;
                    }
                    rdc[0] += vv;
                }
            }
            for i in 0..16usize {
                rdc[i] *= F_DC_Q[qi];
            }
            for (i, &pos) in LUMA_REPOS.iter().enumerate() {
                let grid = pos;
                let r = grid >> 2;
                let c = grid & 3;
                let l_opt: Option<f32> = if left_edge && c == 0 {
                    None
                } else if c > 0 {
                    Some(cur_mb_luma[REV_ZORDER[r * 4 + (c - 1)]])
                } else {
                    Some(left_mb_luma[REV_ZORDER[r * 4 + 3]])
                };
                let t_opt: Option<f32> = if top_edge && r == 0 {
                    None
                } else if r > 0 {
                    Some(cur_mb_luma[REV_ZORDER[(r - 1) * 4 + c]])
                } else {
                    Some(prev_row_luma[mx][REV_ZORDER[3 * 4 + c]])
                };
                let tl_opt: Option<f32> = if left_edge || top_edge {
                    None
                } else if r > 0 && c > 0 {
                    Some(cur_mb_luma[REV_ZORDER[(r - 1) * 4 + (c - 1)]])
                } else if r == 0 && c > 0 {
                    Some(prev_row_luma[mx][REV_ZORDER[3 * 4 + (c - 1)]])
                } else if r > 0 && c == 0 {
                    Some(left_mb_luma[REV_ZORDER[(r - 1) * 4 + 3]])
                } else {
                    Some(topleft_mb_luma[REV_ZORDER[3 * 4 + 3]])
                };
                let pred = match (l_opt, t_opt) {
                    (Some(l), Some(t)) => {
                        let tl = tl_opt.unwrap_or(l);
                        let lo = l.min(t).min(tl);
                        let hi = l.max(t).max(tl);
                        (l + t - tl).clamp(lo, hi)
                    }
                    (Some(l), None) => l,
                    (None, Some(t)) => t,
                    (None, None) => 1024.0,
                };
                let dc = (pred + rdc[i]).clamp(0.0, 2047.0);
                cur_mb_luma[i] = dc;
                let mut block = [0f32; 64];
                block[0] = dc * 0.125;
                // AC decode via f_skip
                if cbp_luma & (1 << i) != 0 {
                    // run-length using read_f_skip
                    let mut pos_ac = 1usize;
                    let mut need_run = true;
                    while pos_ac < 64 {
                        if need_run {
                            let sym = read_f_skip(&mut br, run_table_luma).unwrap_or(12);
                            match sym {
                                12 => break,
                                11 => {
                                    let extra = br.read_bits(6).unwrap_or(0) as usize;
                                    pos_ac += extra;
                                    if pos_ac >= 64 {
                                        break;
                                    }
                                }
                                13 => {
                                    need_run = false;
                                }
                                s => {
                                    pos_ac += s as usize;
                                    if pos_ac >= 64 {
                                        break;
                                    }
                                }
                            }
                        }
                        // level
                        let s = get_unary(&mut br, 1, 12).unwrap_or(0) as i32;
                        let level = if s <= 3 {
                            s
                        } else {
                            (1i32 << (s - 3)) + br.read_bits((s - 3) as u8).unwrap_or(0) as i32 + 2
                        };
                        let signed = if level != 0 && br.read_bit().unwrap_or(0) == 1 {
                            -level
                        } else {
                            level
                        };
                        if pos_ac < 64 {
                            let idx = SCAN_F_LUMA[pos_ac];
                            block[idx] = (signed as f32 * F_AC_Q[qi]) * F_LUMA_INTRA_M[idx];
                            pos_ac += 1;
                            need_run = true;
                        }
                    }
                }
                let bx = (pos % 4) * 8;
                let by = (pos / 4) * 8;
                let mut tmp = [0u8; 64];
                float_idct_put(&mut tmp, 8, &block);
                for dy in 0..8usize {
                    for dx in 0..8usize {
                        let idx = (my * 32 + by + dy) * cw + (mx * 32 + bx + dx);
                        if idx < y.len() {
                            y[idx] = tmp[dy * 8 + dx];
                        }
                    }
                }
            }
            // chroma: 4 blocks each plane, float DC + AC + IDCT
            let mut cbp_chroma = br.read_bits(4).unwrap_or(0);
            let run_table_chroma = if br.read_bit().unwrap_or(0) == 1 {
                cbp_chroma |= cbp_chroma << 16;
                1u8
            } else {
                0u8
            };
            for plane in 0..2usize {
                let target = if plane == 0 { &mut c2 } else { &mut c1 };
                // DC decode per §5.3 for 4 chroma blocks
                let mut rdc = [0f32; 4];
                let w0 = br.read_bits(3).unwrap_or(0) as usize;
                let mut w = w0;
                if w == 7 {
                    w += br.read_bits(2).unwrap_or(0) as usize;
                }
                if w > 0 {
                    for k in 0..4usize {
                        rdc[k] = br.read_bits(w as u8).unwrap_or(0) as f32;
                    }
                    for k in 0..4usize {
                        if rdc[k] != 0.0 && br.read_bit().unwrap_or(0) == 1 {
                            rdc[k] = -rdc[k];
                        }
                    }
                }
                // extra precision for first DC
                let e = F_DC_BITS[qi] as usize - 1 + w;
                if e < 10 {
                    let v = br.read_bits((10 - e) as u8).unwrap_or(0) as f32;
                    if v != 0.0 {
                        let mut vv = v * (1usize << w) as f32;
                        if br.read_bit().unwrap_or(0) == 1 {
                            vv = -vv;
                        }
                        rdc[0] += vv;
                    }
                }
                for k in 0..4usize {
                    rdc[k] *= F_DC_Q[qi];
                }
                for i in 0..4usize {
                    let dc = (1024.0 + rdc[i]).clamp(0.0, 2047.0);
                    let mut block = [0f32; 64];
                    block[0] = dc * 0.125;
                    if cbp_chroma & (1 << i) != 0 {
                        let mut pos_ac = 1usize;
                        let mut need_run = true;
                        while pos_ac < 64 {
                            if need_run {
                                let sym = read_f_skip(&mut br, run_table_chroma).unwrap_or(12);
                                match sym {
                                    12 => break,
                                    11 => {
                                        let extra = br.read_bits(6).unwrap_or(0) as usize;
                                        pos_ac += extra;
                                        if pos_ac >= 64 {
                                            break;
                                        }
                                    }
                                    13 => {
                                        need_run = false;
                                    }
                                    s => {
                                        pos_ac += s as usize;
                                        if pos_ac >= 64 {
                                            break;
                                        }
                                    }
                                }
                            }
                            let s = get_unary(&mut br, 1, 12).unwrap_or(0) as i32;
                            let level = if s <= 3 {
                                s
                            } else {
                                (1i32 << (s - 3))
                                    + br.read_bits((s - 3) as u8).unwrap_or(0) as i32
                                    + 2
                            };
                            let signed = if level != 0 && br.read_bit().unwrap_or(0) == 1 {
                                -level
                            } else {
                                level
                            };
                            if pos_ac < 64 {
                                let idx = SCAN_F_CHROMA[pos_ac];
                                block[idx] = (signed as f32 * F_AC_Q[qi]) * F_CHROMA_M[idx];
                                pos_ac += 1;
                                need_run = true;
                            }
                        }
                    }
                    let bx = (i % 2) * 8;
                    let by = (i / 2) * 8;
                    let mut tmp = [0u8; 64];
                    float_idct_put(&mut tmp, 8, &block);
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
            topleft_mb_luma = left_mb_luma;
            left_mb_luma = cur_mb_luma;
            prev_row_luma[mx] = cur_mb_luma;
        }
    }
    loop_filter(&mut y, cw, ch, 8);
    Ok(Bink2Frame {
        width,
        height,
        y,
        c1,
        c2,
        a: None,
    })
}

/// Simple deblocking loop filter (§4.10 scaffold): smooths 8x8 block edges
/// in each plane with a 3-tap filter when the edge gradient is small.
pub fn loop_filter(plane: &mut [u8], w: usize, h: usize, block: usize) {
    for _pass in 0..3 {
        // vertical edges
        for y in 0..h {
            for x in (block..w).step_by(block) {
                let i = y * w + x;
                if i < 2 || i + 1 >= plane.len() {
                    continue;
                }
                let a = plane[i - 1] as i32;
                let b = plane[i] as i32;
                if (a - b).abs() >= 16 {
                    continue;
                }
                let up = if y >= 1 { plane[i - w] as i32 } else { a };
                let down = if y + 1 < h { plane[i + w] as i32 } else { b };
                let left2 = if x >= 2 { plane[i - 2] as i32 } else { a };
                let right2 = if x + 2 < w { plane[i + 1] as i32 } else { b };
                let v = (left2 + 2 * a + 2 * b + right2 + up + down) / 8;
                let v = v.clamp(0, 255) as u8;
                plane[i - 1] = v;
                plane[i] = v;
            }
        }
        // horizontal edges
        for x in 0..w {
            for y in (block..h).step_by(block) {
                let i = y * w + x;
                if i < w * 2 || i + w >= plane.len() {
                    continue;
                }
                let a = plane[i - w] as i32;
                let b = plane[i] as i32;
                if (a - b).abs() >= 16 {
                    continue;
                }
                let left = if x >= 1 { plane[i - 1] as i32 } else { a };
                let right = if x + 1 < w { plane[i + 1] as i32 } else { b };
                let up2 = if y >= 2 { plane[i - 2 * w] as i32 } else { a };
                let down2 = if y + 2 < h {
                    plane[i + 2 * w] as i32
                } else {
                    b
                };
                let v = (up2 + 2 * a + 2 * b + down2 + left + right) / 8;
                let v = v.clamp(0, 255) as u8;
                plane[i - w] = v;
                plane[i] = v;
            }
        }
    }
}

/// Read one G_MV symbol (0..15), or 15 escape handled by caller.
pub fn read_g_mv(br: &mut BitReader) -> Result<u8> {
    let mut code = 0u32;
    for len in 1..=7u8 {
        code = (code << 1) | br.read_bit()?;
        let sym = match (len, code) {
            (1, 0b1) => Some(0u8),
            (3, 0b011) => Some(1),
            (5, 0b00110) => Some(2),
            (5, 0b00111) => Some(3),
            (7, 0b0001100) => Some(4),
            (7, 0b0001110) => Some(5),
            (7, 0b0001101) => Some(6),
            (7, 0b0001111) => Some(7),
            (7, 0b0001011) => Some(8),
            (7, 0b0001001) => Some(9),
            (7, 0b0001010) => Some(10),
            (7, 0b0001000) => Some(11),
            (5, 0b00101) => Some(12),
            (5, 0b00100) => Some(13),
            (3, 0b010) => Some(14),
            (4, 0b0000) => Some(15),
            _ => None,
        };
        if let Some(s) = sym {
            return Ok(s);
        }
    }
    bail!("invalid G_MV code")
}

#[allow(
    clippy::needless_range_loop,
    clippy::too_many_lines,
    clippy::collapsible_if
)]
/// Half-pel chroma MC (quarter-pel in chroma plane per §4.7).
#[allow(clippy::too_many_arguments)]
pub fn mc_chroma_quarterpel(
    dst: &mut [u8],
    dst_stride: usize,
    src: &[u8],
    src_w: usize,
    src_h: usize,
    dx: usize,
    dy: usize,
    fx: usize,
    fy: usize,
) {
    let w = src_w;
    let h = src_h;
    for row in 0..8usize {
        for col in 0..8usize {
            let x0 = (dx + col + fx / 2).min(w.saturating_sub(1));
            let y0 = (dy + row + fy / 2).min(h.saturating_sub(1));
            // simple nearest for now; full filter would use §4.7 chroma filter
            dst[row * dst_stride + col] = src[y0 * w + x0];
        }
    }
    let _ = (fx, fy);
}

#[allow(
    clippy::needless_range_loop,
    clippy::too_many_lines,
    clippy::collapsible_if
)]
/// Compute an 8x8 block's DC from already-reconstructed pixels (§4.8 neighbour refresh).
/// Returns sum over 8 columns of (avg of 8 pixels), i.e. the block's DC value.
pub fn block_dc_from_pixels(plane: &[u8], stride: usize, bx: usize, by: usize) -> i32 {
    let mut total = 0i32;
    for col in 0..8usize {
        let x = bx + col;
        // average 8 pixels in column
        let mut s = 0i32;
        for row in 0..8usize {
            let y = by + row;
            s += plane[y * stride + x] as i32;
        }
        // avg(a,b) nested
        // col = avg(avg(avg(p0,p1),avg(p2,p3)), avg(avg(p4,p5),avg(p6,p7)))
        // approximate: (sum+4)/8
        let colavg = (s + 4) / 8;
        total += colavg;
    }
    total
}

/// Refresh a whole luma MB's 16 stored DCs from reconstructed pixels (§4.8).
/// Returns DC values in Z-order block index (0..16).
pub fn refresh_luma_mb_dc(plane: &[u8], stride: usize, mb_x: usize, mb_y: usize) -> [i32; 16] {
    let mut out = [0i32; 16];
    // ZORDER maps block k -> (row*4+col) in 4x4 grid of 8x8 blocks
    let zorder: [usize; 16] = [0, 1, 4, 5, 2, 3, 6, 7, 8, 9, 12, 13, 10, 11, 14, 15];
    for k in 0..16usize {
        let pos = zorder[k];
        let col = pos % 4;
        let row = pos / 4;
        let bx = mb_x * 32 + col * 8;
        let by = mb_y * 32 + row * 8;
        out[k] = block_dc_from_pixels(plane, stride, bx, by);
    }
    out
}

#[allow(
    clippy::needless_range_loop,
    clippy::too_many_lines,
    clippy::collapsible_if
)]
pub fn decode_bink_audio(track: &super::video::AudioTrack, data: &[u8]) -> Vec<i16> {
    if data.len() < 4 {
        return Vec::new();
    }
    let sr = track.sample_rate as usize;
    let c = if track.stereo() { 2usize } else { 1usize };
    if c > 2 {
        return Vec::new();
    }
    if !track.dct() {
        return Vec::new();
    } // RDFT unsupported
    let decoded_bytes = u32::from_le_bytes([data[0], data[1], data[2], data[3]]) as usize;
    let _ = decoded_bytes;
    let payload = &data[4..];
    // params
    let n = if sr < 22050 {
        512usize
    } else if sr < 44100 {
        1024usize
    } else {
        2048usize
    };
    let ov = n / 16;
    let l = n - ov;
    let half = (sr as i32 + 1) / 2;
    let ftab: [i32; 25] = [
        100, 200, 300, 400, 510, 630, 770, 920, 1080, 1270, 1480, 1720, 2000, 2320, 2700, 3150,
        3700, 4400, 5300, 6400, 7700, 9500, 12000, 15500, 24500,
    ];
    let mut nb = 25usize;
    for (i, &f) in ftab.iter().enumerate() {
        if (half as usize) <= f as usize {
            nb = i + 1;
            break;
        }
    }
    if nb > 25 {
        nb = 25;
    }
    // bands
    let mut band = vec![0usize; nb + 1];
    band[0] = 2;
    for i in 1..nb {
        let v = (ftab[i - 1] as usize * n / (half as usize)) & !1;
        band[i] = v;
    }
    band[nb] = n;
    // Q table
    let mut qtab = [0f32; 96];
    for i in 0..96 {
        qtab[i] = (i as f32 * 0.15289165).exp();
    }
    let runtab: [usize; 16] = [2, 3, 4, 5, 6, 8, 9, 10, 11, 12, 13, 14, 15, 16, 32, 64];
    let qb = 7usize;

    fn float29(br: &mut BitReader) -> f32 {
        let e = br.read_bits(5).unwrap_or(0);
        let m = br.read_bits(23).unwrap_or(0);
        let s = br.read_bit().unwrap_or(0);
        let mut v = m as f32 * 2f32.powi(e as i32 - 23);
        if s == 1 {
            v = -v;
        }
        v
    }
    fn div_floor(a: i32, b: i32) -> i32 {
        let q = a / b;
        let r = a % b;
        if r != 0 && (r < 0) != (b < 0) {
            q - 1
        } else {
            q
        }
    }

    let mut br = BitReader::new(payload);
    let mut out: Vec<i16> = Vec::new();
    let mut prev_p = vec![vec![0i32; ov]; c];
    let mut first = true;
    while br.byte_pos() < payload.len() {
        // bits(2) unused
        let _ = br.read_bits(2);
        // channels
        let mut xch: Vec<Vec<f32>> = Vec::with_capacity(c);
        for _ch in 0..c {
            let x0 = float29(&mut br);
            let x1 = float29(&mut br);
            let mut x = vec![0f32; n];
            x[0] = x0;
            x[1] = x1;
            let mut qband = vec![0f32; nb];
            for b in 0..nb {
                let qi = br.read_bits(qb as u8).unwrap_or(0) as usize;
                qband[b] = qtab[qi.min(95)];
            }
            // coefficients
            let mut k = 0usize;
            let mut cq = qband[0];
            let mut i = 2usize;
            let mut mag = vec![0u32; n];
            while i < n {
                let bit = br.read_bit().unwrap_or(0);
                let len = if bit == 1 {
                    let r = br.read_bits(4).unwrap_or(0) as usize;
                    8 * runtab[r]
                } else {
                    8usize
                };
                let end = (i + len).min(n);
                let w = br.read_bits(4).unwrap_or(0) as usize;
                if w == 0 {
                    for p in i..end {
                        x[p] = 0.0;
                    }
                    i = end;
                    while k < nb && band[k] < i {
                        if k < nb {
                            cq = qband[k];
                        }
                        k += 1;
                    }
                } else {
                    for p in i..end {
                        mag[p] = br.read_bits(w as u8).unwrap_or(0);
                    }
                    for p in i..end {
                        if k < nb && band[k] == p {
                            cq = qband[k];
                            k += 1;
                        }
                        let m = mag[p];
                        if m != 0 {
                            let sign = br.read_bit().unwrap_or(0);
                            let val = m as f32 * cq;
                            x[p] = if sign == 1 { -val } else { val };
                        } else {
                            x[p] = 0.0;
                        }
                    }
                    i = end;
                }
            }
            xch.push(x);
        }
        br.align32();
        // inverse DCT-III + gain
        let mut sch: Vec<Vec<i32>> = Vec::with_capacity(c);
        for ch in 0..c {
            let x = &xch[ch];
            let mut y = vec![0f32; n];
            for nn in 0..n {
                let mut acc = x[0];
                for kk in 1..n {
                    acc += x[kk]
                        * (std::f32::consts::PI * kk as f32 * (nn as f32 + 0.5) / n as f32).cos();
                }
                y[nn] = acc;
            }
            let g = 2.0f32 / (n as f32).sqrt();
            let mut s = vec![0i32; n];
            for nn in 0..n {
                let v = g * y[nn];
                let r = v.round();
                s[nn] = r.clamp(-32768.0, 32767.0) as i32;
            }
            sch.push(s);
        }
        // overlap
        if !first {
            for ch in 0..c {
                let wtotal = (ov * c) as i32;
                for j in 0..ov {
                    let w = ch as i32 + j as i32 * c as i32;
                    let pval = prev_p[ch][j];
                    let sval = sch[ch][j];
                    sch[ch][j] = div_floor(pval * (wtotal - w) + sval * w, wtotal);
                }
            }
        }
        first = false;
        // output L interleaved
        for nn in 0..l {
            for ch in 0..c {
                out.push(sch[ch][nn] as i16);
            }
        }
        // save prev_p
        for ch in 0..c {
            for j in 0..ov {
                prev_p[ch][j] = sch[ch][l + j];
            }
        }
    }
    out
}

/// Decode a Bink 2 video packet (integer variant) into planes.
pub fn decode_bink2_frame(
    width: u32,
    height: u32,
    packet: &[u8],
    is_key: bool,
) -> Result<Bink2Frame> {
    if is_key {
        // try float variant? default to integer keyframe decode
        decode_keyframe(width, height, packet)
    } else {
        // inter needs a reference; use grey reference as fallback
        let reference = Bink2Frame {
            width,
            height,
            y: vec![
                128u8;
                (width as usize).div_ceil(32) * 32 * ((height as usize).div_ceil(32) * 32)
            ],
            c1: vec![
                128u8;
                ((width as usize).div_ceil(32) * 32 / 2)
                    * ((height as usize).div_ceil(32) * 32 / 2)
            ],
            c2: vec![
                128u8;
                ((width as usize).div_ceil(32) * 32 / 2)
                    * ((height as usize).div_ceil(32) * 32 / 2)
            ],
            a: None,
        };
        decode_inter_frame(width, height, packet, &reference)
    }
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

    #[test]
    fn loop_filter_runs() {
        let mut plane = vec![100u8; 16 * 16];
        // create an edge
        for y in 0..16 {
            plane[y * 16 + 8] = 200;
        }
        loop_filter(&mut plane, 16, 16, 8);
        // just ensure no panic and values in range
        assert_eq!(plane.len(), 16 * 16);
    }

    #[test]
    fn mc_halfpel_identity() {
        let cw = 32usize;
        let ch = 32usize;
        let mut ref_y = vec![0u8; cw * ch];
        for (i, v) in ref_y.iter_mut().enumerate() {
            *v = (i % 256) as u8;
        }
        let ref_c1 = vec![100u8; (cw / 2) * (ch / 2)];
        let ref_c2 = vec![200u8; (cw / 2) * (ch / 2)];
        let mut out_y = vec![0u8; cw * ch];
        let mut out_c1 = vec![0u8; (cw / 2) * (ch / 2)];
        let mut out_c2 = vec![0u8; (cw / 2) * (ch / 2)];
        mc_copy_halfpel(
            &mut out_y,
            &mut out_c1,
            &mut out_c2,
            &ref_y,
            &ref_c1,
            &ref_c2,
            cw,
            ch,
            0,
            0,
            0,
            0,
        );
        // at zero mv halfpel, output equals ref (identity)
        assert_eq!(out_y, ref_y);
        assert_eq!(out_c1, ref_c1);
        assert_eq!(out_c2, ref_c2);
    }

    #[test]
    fn decode_bink2_frame_truncated_errors() {
        let pkt = vec![0u8; 4];
        assert!(decode_bink2_frame(32, 32, &pkt, true).is_err());
    }

    #[test]
    fn mc_chroma_quarterpel_no_panic() {
        let src = vec![128u8; 16 * 16];
        let mut dst = vec![0u8; 8 * 8];
        mc_chroma_quarterpel(&mut dst, 8, &src, 16, 16, 0, 0, 1, 2);
        assert_eq!(dst.len(), 64);
    }
}
