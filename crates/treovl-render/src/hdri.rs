//! Minimal Radiance `.hdr` (RGBE, flat or new RLE) decoder for environment lighting.
use anyhow::{Result, bail};

/// Returns (width, height, RGBA float pixels) in top-down order.
pub fn decode_hdr(data: &[u8]) -> Result<(u32, u32, Vec<[f32; 4]>)> {
    // Locate the blank line that terminates the header.
    let mut cursor = 0usize;
    let mut res_line: Option<(u32, u32)> = None;
    while cursor < data.len() {
        let end = data[cursor..]
            .iter()
            .position(|&b| b == b'\n')
            .map(|i| cursor + i)
            .unwrap_or(data.len());
        let line = &data[cursor..end];
        if !line.starts_with(b"#?RADIANCE") && cursor == 0 {
            bail!("not a Radiance HDR file");
        }
        if line.starts_with(b"-Y ") {
            let text = std::str::from_utf8(line)?;
            let mut it = text.split_whitespace();
            it.next();
            let h: u32 = it
                .next()
                .ok_or_else(|| anyhow::anyhow!("bad HDR size"))?
                .parse()?;
            let _axis = it.next().ok_or_else(|| anyhow::anyhow!("bad HDR size"))?;
            let ws = it.next().ok_or_else(|| anyhow::anyhow!("bad HDR size"))?;
            let w: u32 = ws.parse()?;
            if w == 0 || h == 0 {
                bail!("empty HDR image");
            }
            res_line = Some((w, h));
            // Stop scanning lines here. The resolution line may come before
            // or after the header's blank line; continuing to parse lines
            // would walk into binary pixel data. Skip only the empty lines
            // directly following the resolution line.
            cursor = end + 1;
            while cursor < data.len() && matches!(data[cursor], b'\n' | b'\r') {
                cursor += 1;
            }
            break;
        }
        cursor = end + 1;
    }
    let Some((width, height)) = res_line else {
        bail!("HDR resolution line not found");
    };
    if cursor >= data.len() {
        bail!("HDR pixel data missing");
    }

    // New-style per-component RLE scanlines (the common Radiance format).
    {
        let mut out = Vec::with_capacity(width as usize * height as usize);
        let mut p = cursor;
        for _y in 0..height {
            // New-style RLE scanline header: 2, 2, width_hi, width_lo.
            if data.get(p) == Some(&2) && data.get(p + 1) == Some(&2) {
                p += 4;
            }
            let mut comps = vec![[0u8; 4]; width as usize];
            for c in 0..4 {
                let mut x = 0usize;
                while x < width as usize {
                    let first = *data
                        .get(p)
                        .ok_or_else(|| anyhow::anyhow!("truncated HDR"))?;
                    p += 1;
                    if first > 128 {
                        let count = (first - 128) as usize;
                        let value = *data
                            .get(p)
                            .ok_or_else(|| anyhow::anyhow!("truncated HDR"))?;
                        p += 1;
                        for px in comps
                            .iter_mut()
                            .take((x + count).min(width as usize))
                            .skip(x)
                        {
                            px[c] = value;
                        }
                        x += count;
                    } else {
                        let count = first as usize;
                        if count == 0 || p + count > data.len() {
                            bail!("bad HDR RLE run");
                        }
                        for k in 0..count.min(width as usize - x) {
                            comps[x + k][c] = data[p + k];
                        }
                        p += count;
                        x += count;
                    }
                }
            }
            for px in comps {
                out.push(rgbe_to_rgba(&px));
            }
        }
        if out.len() < width as usize * height as usize {
            bail!("HDR image truncated");
        }
        out.truncate(width as usize * height as usize);
        Ok((width, height, out))
    }
}

fn rgbe_to_rgba(c: &[u8]) -> [f32; 4] {
    if c[3] == 0 {
        return [0.0, 0.0, 0.0, 1.0];
    }
    let s = 2.0_f32.powi(c[3] as i32 - 136);
    [
        (c[0] as f32 + 0.5) * s,
        (c[1] as f32 + 0.5) * s,
        (c[2] as f32 + 0.5) * s,
        1.0,
    ]
}

#[cfg(test)]
mod tests {
    use super::{decode_hdr, rgbe_to_rgba};

    #[test]
    fn decodes_rgbe() {
        let c = [0u8, 0, 0, 128];
        let p = rgbe_to_rgba(&c);
        assert_eq!(p[3], 1.0);
        assert!(p[0] > 0.0 && p[0] < 1.0);
    }

    #[test]
    fn decodes_header_with_blank_line_before_resolution() {
        // Some encoders put the blank line before `-Y`, not after it.
        let mut data = b"#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n-Y 1 +X 2\n".to_vec();
        data.extend_from_slice(&[2, 2, 0, 2, 130, 128, 130, 64, 130, 32, 130, 136]);
        let (w, h, pixels) = decode_hdr(&data).unwrap();
        assert_eq!((w, h), (2, 1));
        assert_eq!(pixels.len(), 2);
    }

    #[test]
    fn decodes_rle_scanline() {
        // 2x1 image: each component is a run of 2 identical bytes.
        let mut data = b"#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n-Y 1 +X 2\n\n".to_vec();
        // Radiance RLE scanlines start with 2,2, then four component runs.
        data.extend_from_slice(&[2, 2, 0, 2, 130, 128, 130, 64, 130, 32, 130, 136]);
        let (w, h, pixels) = decode_hdr(&data).unwrap();
        assert_eq!((w, h), (2, 1));
        assert_eq!(pixels.len(), 2);
        assert!(pixels[0][0] > 0.0);
    }
}
