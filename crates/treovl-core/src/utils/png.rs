use anyhow::{Context, Result};
use crc32fast::Hasher;
use flate2::Compression;
use flate2::write::ZlibEncoder;
use std::io::Write;

fn write_png_chunk(out: &mut Vec<u8>, tag: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(tag);
    out.extend_from_slice(data);

    let mut hasher = Hasher::new();
    hasher.update(tag);
    hasher.update(data);
    let crc = hasher.finalize();
    out.extend_from_slice(&crc.to_be_bytes());
}

/// Encodes an RGBA8 pixel buffer into a standard, compliant PNG byte stream.
pub fn encode_rgba_to_png(width: u32, height: u32, rgba_pixels: &[u8]) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    // Standard PNG header signature
    out.extend_from_slice(&[137, 80, 78, 71, 13, 10, 26, 10]);

    // 1. IHDR Chunk (13 bytes)
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.push(8); // 8 bits per channel
    ihdr.push(6); // Color type 6: RGBA with Alpha
    ihdr.push(0); // Compression: Deflate
    ihdr.push(0); // Filter method: Standard
    ihdr.push(0); // Interlace: None
    write_png_chunk(&mut out, b"IHDR", &ihdr);

    // 2. IDAT Chunk (Scanlines filtered with filter-type 0 = None)
    let row_len = (width * 4) as usize;
    let mut raw_filtered = Vec::with_capacity((row_len + 1) * height as usize);
    for y in 0..height as usize {
        raw_filtered.push(0); // Filter byte: 0 (None)
        let start = y * row_len;
        let end = (start + row_len).min(rgba_pixels.len());
        if start < rgba_pixels.len() {
            raw_filtered.extend_from_slice(&rgba_pixels[start..end]);
        }
    }

    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::fast());
    encoder
        .write_all(&raw_filtered)
        .context("Failed to compress PNG image scanlines")?;
    let compressed_idat = encoder
        .finish()
        .context("Failed to finalize PNG Zlib compression")?;
    write_png_chunk(&mut out, b"IDAT", &compressed_idat);

    // 3. IEND Chunk
    write_png_chunk(&mut out, b"IEND", &[]);

    Ok(out)
}

fn paeth(a: i32, b: i32, c: i32) -> i32 {
    let p = a + b - c;
    let pa = (p - a).abs();
    let pb = (p - b).abs();
    let pc = (p - c).abs();
    if pa <= pb && pa <= pc { a } else if pb <= pc { b } else { c }
}

/// Decode a non-interlaced 8-bit PNG to `(width, height, RGBA8)`.
/// Supports color types 0 (gray), 2 (RGB), 3 (palette+tRNS, bit_depth 8),
/// 4 (gray+alpha), 6 (RGBA), 8/16-bit, and filters 0-4.
/// **Not** a full PNG implementation (no 16-bit, palette/tRNS, interlace,
/// low bit-depths, or gAMA/color management). Honest partial.
pub fn decode_png_rgba8(data: &[u8]) -> Result<(u32, u32, Vec<u8>)> {
    use flate2::read::ZlibDecoder;
    use std::io::Read;

    const SIG: &[u8; 8] = &[137, 80, 78, 71, 13, 10, 26, 10];
    if data.len() < 8 || &data[..8] != SIG {
        anyhow::bail!("not a PNG");
    }
    let mut pos = 8usize;
    let (mut w, mut h, mut color_type) = (0u32, 0u32, 0u8);
    let mut bit_depth = 8u8;
    let mut idat: Vec<u8> = Vec::new();
    let mut plte: Vec<u8> = Vec::new();
    let mut trns: Vec<u8> = Vec::new();
    while pos + 12 <= data.len() {
        let len = u32::from_be_bytes([data[pos], data[pos + 1], data[pos + 2], data[pos + 3]]) as usize;
        let tag = &data[pos + 4..pos + 8];
        let chunk = &data[pos + 8..(pos + 8 + len).min(data.len())];
        match tag {
            b"IHDR" => {
                w = u32::from_be_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
                h = u32::from_be_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]);
                bit_depth = chunk[8];
                color_type = chunk[9];
                let interlace = chunk[12];
                if !matches!(bit_depth, 1 | 2 | 4 | 8 | 16) {
                    anyhow::bail!("unsupported PNG bit depth {bit_depth}");
                }
                if bit_depth < 8 && color_type != 0 && color_type != 3 {
                    anyhow::bail!("low bit depth requires gray or palette");
                }
                if interlace != 0 { anyhow::bail!("interlaced PNG unsupported"); }
            }
            b"IDAT" => idat.extend_from_slice(chunk),
            b"PLTE" => plte = chunk.to_vec(),
            b"tRNS" => trns = chunk.to_vec(),
            b"IEND" => break,
            _ => {}
        }
        pos += 12 + len;
    }
    let channels = match color_type {
        0 => 1usize,
        2 => 3,
        3 => 1, // indexed; bit_depth 8 subset only
        4 => 2, // grayscale + alpha
        6 => 4,
        other => anyhow::bail!("unsupported PNG color type {other}"),
    };
    if color_type == 3 && plte.is_empty() {
        anyhow::bail!("indexed PNG missing PLTE");
    }
    let packed = bit_depth < 8;
    let mut raw = Vec::new();
    ZlibDecoder::new(&idat[..]).read_to_end(&mut raw).context("PNG zlib inflate")?;
    let bps = if bit_depth == 16 { 2usize } else { 1usize };
    let stride = if packed {
        (w as usize * bit_depth as usize).div_ceil(8)
    } else {
        w as usize * channels * bps
    };
    // PNG filters work on bytes; bpp is 1 for packed samples.
    let bpp = if packed { 1usize } else { channels * bps };
    let mut out = vec![0u8; w as usize * h as usize * 4];
    let mut prev = vec![0u8; stride];
    let mut cur = vec![0u8; stride];
    let mut in_pos = 0usize;
    for y in 0..h as usize {
        let filter = *raw.get(in_pos).unwrap_or(&0);
        in_pos += 1;
        let line = &raw[in_pos..(in_pos + stride).min(raw.len())];
        in_pos += stride;
        cur.clear();
        cur.resize(stride, 0);
        cur[..line.len().min(stride)].copy_from_slice(&line[..line.len().min(stride)]);
        for x in 0..stride {
            let a = if x >= bpp { cur[x - bpp] as i32 } else { 0 };
            let b = prev[x] as i32;
            let c = if x >= bpp { prev[x - bpp] as i32 } else { 0 };
            let v = cur[x] as i32;
            let recon = match filter {
                0 => v,
                1 => v + a,
                2 => v + b,
                3 => v + ((a + b) / 2),
                4 => v + paeth(a, b, c),
                other => anyhow::bail!("unknown PNG filter {other}"),
            };
            cur[x] = (recon & 0xFF) as u8;
        }
        // expand to RGBA8 (8-bit samples; 16-bit -> high byte; packed -> scale)
        for px in 0..w as usize {
            let sample = |i: usize| -> u8 {
                if packed {
                    // channels == 1 for low bit depths; MSB-first within each byte
                    let pos = px * bit_depth as usize;
                    let byte = cur[pos / 8];
                    let shift = 8 - bit_depth as usize - (pos % 8);
                    (byte >> shift) & ((1u16 << bit_depth) - 1) as u8
                } else {
                    cur[(px * channels + i) * bps] // MSB for 16-bit BE
                }
            };
            let gray8 = |v: u8| -> u8 {
                if packed {
                    (v as u16 * 255 / ((1u16 << bit_depth) - 1)) as u8
                } else { v }
            };
            let d = &mut out[y * w as usize * 4 + px * 4..y * w as usize * 4 + px * 4 + 4];
            match color_type {
                0 => { let g = gray8(sample(0)); d[0] = g; d[1] = g; d[2] = g; d[3] = 255; }
                2 => { d[0] = sample(0); d[1] = sample(1); d[2] = sample(2); d[3] = 255; }
                3 => {
                    let idx = sample(0) as usize;
                    let p = idx * 3;
                    if p + 2 < plte.len() {
                        d[0] = plte[p]; d[1] = plte[p + 1]; d[2] = plte[p + 2];
                    } else { d[0] = 0; d[1] = 0; d[2] = 0; }
                    d[3] = trns.get(idx).copied().unwrap_or(255);
                }
                4 => { let g = sample(0); let a = sample(1); d[0] = g; d[1] = g; d[2] = g; d[3] = a; }
                _ => { d[0] = sample(0); d[1] = sample(1); d[2] = sample(2); d[3] = sample(3); }
            }
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    Ok((w, h, out))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encode_then_decode_rgba8_roundtrip() {
        let (w, h) = (3, 2);
        let px: Vec<u8> = (0..w * h * 4).map(|i| (i * 7 % 256) as u8).collect();
        let png = encode_rgba_to_png(w, h, &px).unwrap();
        let (dw, dh, out) = decode_png_rgba8(&png).unwrap();
        assert_eq!((dw, dh), (w, h));
        assert_eq!(out, px);
    }

    #[test]
    fn decode_palette_bit_depth_1() {
        use flate2::{Compression, write::ZlibEncoder};
        use std::io::Write;
        let mut out = Vec::from(&[137, 80, 78, 71, 13, 10, 26, 10][..]);
        let mut ihdr = 8u32.to_be_bytes().to_vec();
        ihdr.extend_from_slice(&1u32.to_be_bytes());
        ihdr.extend_from_slice(&[1, 3, 0, 0, 0]);
        write_png_chunk(&mut out, b"IHDR", &ihdr);
        write_png_chunk(&mut out, b"PLTE", &[0xFF, 0, 0, 0, 0, 0xFF]);
        let mut enc = ZlibEncoder::new(Vec::new(), Compression::fast());
        enc.write_all(&[0, 0b1010_0000]).unwrap(); // filter 0 + packed pixels
        write_png_chunk(&mut out, b"IDAT", &enc.finish().unwrap());
        write_png_chunk(&mut out, b"IEND", &[]);
        let (w, h, px) = decode_png_rgba8(&out).unwrap();
        assert_eq!((w, h), (8, 1));
        assert_eq!(px[0..4], [0, 0, 0xFF, 255]); // idx 1 = blue
        assert_eq!(px[4..8], [0xFF, 0, 0, 255]); // idx 0 = red
        assert_eq!(px[8..12], [0, 0, 0xFF, 255]);
    }
}
