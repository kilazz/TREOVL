//! Minimal legacy/DX10 DDS cubemap reader for environment lighting.
//! Uncompressed 24/32-bit integer faces and DX10 half/float faces are decoded.
//! Block-compressed DDS cubemaps are rejected with a clear error, not misparsed.

use anyhow::{Result, bail};

const DDSCAPS2_CUBEMAP: u32 = 0x00000200;
const DDSCAPS2_CUBEMAP_ALL_FACES: u32 = 0x0000FC00;

#[derive(Copy, Clone)]
enum Channels {
    Rgba8,
    Bgra8,
    Rgb8,
    Bgr8,
    Rgba16f,
    Rgba32f,
}

impl Channels {
    fn bytes_per_pixel(self) -> usize {
        match self {
            Self::Rgb8 | Self::Bgr8 => 3,
            Self::Rgba8 | Self::Bgra8 => 4,
            Self::Rgba16f => 8,
            Self::Rgba32f => 16,
        }
    }
}

fn u32_at(data: &[u8], at: usize) -> Result<u32> {
    let bytes: [u8; 4] = data
        .get(at..at + 4)
        .ok_or_else(|| anyhow::anyhow!("truncated DDS header"))?
        .try_into()
        .map_err(|_| anyhow::anyhow!("invalid DDS u32"))?;
    Ok(u32::from_le_bytes(bytes))
}

fn four_cc(data: &[u8], at: usize) -> Result<u32> {
    u32_at(data, at)
}

/// Return `(edge, six faces)` in D3D order `+X -X +Y -Y +Z -Z`.
pub fn decode_dds_cube(data: &[u8]) -> Result<(u32, Vec<Vec<[f32; 4]>>)> {
    if data.len() < 128 || &data[..4] != b"DDS " {
        bail!("not a DDS file");
    }
    if u32_at(data, 4)? != 124 {
        bail!("unsupported DDS header size");
    }
    let height = u32_at(data, 8)? as usize;
    let width = u32_at(data, 12)? as usize;
    if width == 0 || height == 0 || width != height {
        bail!("DDS cubemap faces must be square");
    }
    let caps2 = u32_at(data, 112)?;
    if caps2 & DDSCAPS2_CUBEMAP == 0 || caps2 & DDSCAPS2_CUBEMAP_ALL_FACES == 0 {
        bail!("DDS is not a full cubemap");
    }

    // ddspf starts at byte 76; dwFlags at 80, dwFourCC at 84, masks at 88..104,
    // RGB bit count at 104.
    let pf_flags = u32_at(data, 80)?;
    let pf_four_cc = four_cc(data, 84)?;
    let r_mask = u32_at(data, 88)?;
    let g_mask = u32_at(data, 92)?;
    let b_mask = u32_at(data, 96)?;
    let a_mask = u32_at(data, 100)?;
    let bit_count = u32_at(data, 104)?;

    let mut data_start = 128usize;
    let channels = if pf_four_cc == u32::from_le_bytes(*b"DX10") {
        if data.len() < 148 {
            bail!("truncated DX10 DDS header");
        }
        let format = u32_at(data, 128)?;
        let misc_flag = u32_at(data, 136)?;
        if misc_flag & 0x4 == 0 {
            bail!("DX10 DDS is not a cubemap");
        }
        data_start = 148;
        match format {
            87 => Channels::Bgra8,   // DXGI_FORMAT_B8G8R8A8_UNORM
            88 => Channels::Rgba8,   // DXGI_FORMAT_R8G8B8A8_UNORM
            10 => Channels::Rgba16f, // DXGI_FORMAT_R16G16B16A16_FLOAT
            9 => Channels::Rgba32f,  // DXGI_FORMAT_R32G32B32A32_FLOAT
            other => bail!("unsupported DXGI cubemap format {other}"),
        }
    } else if pf_flags & 0x4 != 0 {
        // FourCC-compressed or explicit formats.
        match pf_four_cc {
            c if c == u32::from_le_bytes(*b"DXT1")
                || c == u32::from_le_bytes(*b"DXT3")
                || c == u32::from_le_bytes(*b"DXT5") =>
            {
                bail!("block-compressed DDS cubemaps are not supported")
            }
            _ => bail!("unsupported DDS cubemap FourCC {pf_four_cc:08X}"),
        }
    } else {
        match (bit_count, r_mask, g_mask, b_mask, a_mask) {
            (32, 0x00FF0000, 0x0000FF00, 0x000000FF, 0xFF000000)
            | (32, 0x000000FF, 0x0000FF00, 0x00FF0000, 0xFF000000) => Channels::Rgba8,
            (24, 0x00FF0000, 0x0000FF00, 0x000000FF, 0) => Channels::Rgb8,
            (24, 0x000000FF, 0x0000FF00, 0x00FF0000, 0) => Channels::Bgr8,
            _ => bail!(
                "unsupported DDS pixel format ({bit_count} bpp, masks {r_mask:08X}/{g_mask:08X}/{b_mask:08X}/{a_mask:08X})"
            ),
        }
    };

    let bpp = channels.bytes_per_pixel();
    let face_bytes = width * height * bpp;
    if data.len() < data_start + face_bytes * 6 {
        bail!("DDS cubemap is truncated");
    }
    let mut faces = Vec::with_capacity(6);
    for face in 0..6 {
        let start = data_start + face * face_bytes;
        let slice = &data[start..start + face_bytes];
        let mut pixels = Vec::with_capacity(width * height);
        for px in slice.chunks_exact(bpp) {
            let value = match channels {
                Channels::Rgba8 => [
                    px[0] as f32 / 255.0,
                    px[1] as f32 / 255.0,
                    px[2] as f32 / 255.0,
                    px[3] as f32 / 255.0,
                ],
                Channels::Bgra8 => [
                    px[2] as f32 / 255.0,
                    px[1] as f32 / 255.0,
                    px[0] as f32 / 255.0,
                    px[3] as f32 / 255.0,
                ],
                Channels::Rgb8 => [
                    px[0] as f32 / 255.0,
                    px[1] as f32 / 255.0,
                    px[2] as f32 / 255.0,
                    1.0,
                ],
                Channels::Bgr8 => [
                    px[2] as f32 / 255.0,
                    px[1] as f32 / 255.0,
                    px[0] as f32 / 255.0,
                    1.0,
                ],
                Channels::Rgba16f => {
                    let f = |i: usize| {
                        half::f16::from_bits(u16::from_le_bytes([px[i], px[i + 1]])).to_f32()
                    };
                    [f(0), f(2), f(4), f(6)]
                }
                Channels::Rgba32f => {
                    let f = |i: usize| f32::from_le_bytes([px[i], px[i + 1], px[i + 2], px[i + 3]]);
                    [f(0), f(4), f(8), f(12)]
                }
            };
            pixels.push(value);
        }
        faces.push(pixels);
    }
    Ok((width as u32, faces))
}

#[cfg(test)]
mod tests {
    use super::decode_dds_cube;

    #[test]
    fn decodes_uncompressed_cube() {
        let mut data = vec![0u8; 128 + 6 * 2 * 2 * 4];
        data[..4].copy_from_slice(b"DDS ");
        data[4..8].copy_from_slice(&124u32.to_le_bytes());
        data[8..12].copy_from_slice(&2u32.to_le_bytes()); // height
        data[12..16].copy_from_slice(&2u32.to_le_bytes()); // width
        data[24..28].copy_from_slice(&1u32.to_le_bytes()); // mip count
        data[76..80].copy_from_slice(&32u32.to_le_bytes()); // ddspf size
        data[80..84].copy_from_slice(&0x40u32.to_le_bytes()); // DDPF_RGB
        data[88..92].copy_from_slice(&0x00FF0000u32.to_le_bytes());
        data[92..96].copy_from_slice(&0x0000FF00u32.to_le_bytes());
        data[96..100].copy_from_slice(&0x000000FFu32.to_le_bytes());
        data[100..104].copy_from_slice(&0xFF000000u32.to_le_bytes());
        data[104..108].copy_from_slice(&32u32.to_le_bytes());
        data[112..116].copy_from_slice(&(0x200 | 0xFC00u32).to_le_bytes());
        for byte in data[128..].iter_mut() {
            *byte = 128;
        }
        let (side, faces) = decode_dds_cube(&data).unwrap();
        assert_eq!(side, 2);
        assert_eq!(faces.len(), 6);
        assert_eq!(faces[0].len(), 4);
        assert_eq!(faces[0][0][3], 128.0 / 255.0);
    }
}
