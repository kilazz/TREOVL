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

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::write::ZlibEncoder;
    use flate2::Compression;
    use std::io::Write;

    fn chunk(tag: &[u8; 4], data: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        out.extend_from_slice(tag);
        out.extend_from_slice(data);
        out.extend_from_slice(&[0; 4]); // CRC is not checked by the decoder
        out
    }

    #[test]
    fn decodes_rgb_png_with_filters() {
        let (w, h) = (2u32, 2u32);
        // Two rows: filter byte + 6 RGB bytes each (sub filter on row 1).
        let raw = [
            0u8, 255, 0, 0, 0, 255, 0,
            1u8, 10, 20, 30, 5, 5, 5,
        ];
        let mut enc = ZlibEncoder::new(Vec::new(), Compression::fast());
        enc.write_all(&raw).unwrap();
        let idat = enc.finish().unwrap();
        let mut ihdr = Vec::new();
        ihdr.extend_from_slice(&w.to_be_bytes());
        ihdr.extend_from_slice(&h.to_be_bytes());
        ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
        let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
        png.extend(chunk(b"IHDR", &ihdr));
        png.extend(chunk(b"IDAT", &idat));
        png.extend(chunk(b"IEND", &[]));

        let (dw, dh, rgba) = decode_png(&png).unwrap();
        assert_eq!((dw, dh), (w, h));
        assert_eq!(rgba.len(), 16);
        assert_eq!(&rgba[0..4], &[255, 0, 0, 255]);
        assert_eq!(&rgba[4..8], &[0, 255, 0, 255]);
        // Row 1 uses the Sub filter: first pixel is verbatim, second adds 10/20/30.
        assert_eq!(&rgba[8..12], &[10, 20, 30, 255]);
        assert_eq!(&rgba[12..16], &[15, 25, 35, 255]);
    }

    #[test]
    fn rejects_non_png() {
        assert!(decode_png(b"not a png").is_err());
    }
}
