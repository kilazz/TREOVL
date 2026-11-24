//! Minimal PNG decoder for 8-bit RGB/RGBA images (non-interlaced).
//! Used to turn an exported PNG back into a DDS that the texture chunk
//! importer understands. No external image crate is needed.
use anyhow::{Result, bail};
use flate2::read::ZlibDecoder;
use std::io::Read;

pub fn decode_png(data: &[u8]) -> Result<(u32, u32, Vec<u8>)> {
    if data.len() < 33 || &data[..8] != b"\x89PNG\r\n\x1a\n" {
        bail!("not a PNG file");
    }
    let mut pos = 8usize;
    let mut width = 0u32;
    let mut height = 0u32;
    let mut color_type = 0u8;
    let mut bit_depth = 0u8;
    let mut interlace = 0u8;
    let mut idat = Vec::new();

    while pos + 8 <= data.len() {
        let len = u32::from_be_bytes(data[pos..pos + 4].try_into()?) as usize;
        let tag = &data[pos + 4..pos + 8];
        if pos + 12 + len > data.len() {
            bail!("truncated PNG chunk");
        }
        let body = &data[pos + 8..pos + 8 + len];
        match tag {
            b"IHDR" if body.len() >= 13 => {
                width = u32::from_be_bytes(body[0..4].try_into()?);
                height = u32::from_be_bytes(body[4..8].try_into()?);
                bit_depth = body[8];
                color_type = body[9];
                interlace = body[12];
            }
            b"IDAT" => idat.extend_from_slice(body),
            b"IEND" => break,
            _ => {}
        }
        pos += 12 + len;
    }

    if width == 0 || height == 0 {
        bail!("invalid PNG dimensions");
    }
    if bit_depth != 8 || !matches!(color_type, 2 | 6) || interlace != 0 {
        bail!("only 8-bit RGB/RGBA non-interlaced PNG is supported");
    }
    let bpp = if color_type == 6 { 4usize } else { 3usize };
    let stride = width as usize * bpp;

    let mut raw = Vec::new();
    ZlibDecoder::new(&idat[..]).read_to_end(&mut raw)?;
    if raw.len() < (stride + 1) * height as usize {
        bail!("truncated PNG pixel data");
    }

    let mut out = vec![0u8; stride * height as usize];
    let mut prev = vec![0u8; stride];
    let mut src = 0usize;
    for y in 0..height as usize {
        let filter = raw[src];
        src += 1;
        let row = &mut out[y * stride..(y + 1) * stride];
        row.copy_from_slice(&raw[src..src + stride]);
        src += stride;
        for x in 0..stride {
            let a = if x >= bpp { row[x - bpp] } else { 0 };
            let b = prev[x];
            let c = if x >= bpp { prev[x - bpp] } else { 0 };
            row[x] = match filter {
                0 => row[x],
                1 => row[x].wrapping_add(a),
                2 => row[x].wrapping_add(b),
                3 => row[x].wrapping_add(((a as u16 + b as u16) / 2) as u8),
                4 => {
                    let p = a as i32 + b as i32 - c as i32;
                    let pa = (p - a as i32).abs();
                    let pb = (p - b as i32).abs();
                    let pc = (p - c as i32).abs();
                    let pred = if pa <= pb && pa <= pc {
                        a
                    } else if pb <= pc {
                        b
                    } else {
                        c
                    };
                    row[x].wrapping_add(pred)
                }
                _ => bail!("unsupported PNG filter {filter}"),
            };
        }
        prev.copy_from_slice(row);
    }

    // Expand RGB to RGBA so the DDS builder gets a uniform pixel format.
    let rgba = if bpp == 4 {
        out
    } else {
        let mut v = Vec::with_capacity(width as usize * height as usize * 4);
        for px in out.as_chunks::<3>().0 {
            v.extend_from_slice(&[px[0], px[1], px[2], 255]);
        }
        v
    };
    Ok((width, height, rgba))
}
