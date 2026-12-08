//! Texture mip generation and BC compression.
//!
//! BC7 keeps the diffuse and mask alpha quality, BC5 stores the two channels
//! of a normal map (the shader reconstructs Z).

/// What a texture is used for: picks the compressed format and the encoder
/// settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MaterialKind {
    /// Diffuse colour with alpha (sRGB).
    Diffuse,
    /// Tangent-space normal map (two channels, linear).
    Normal,
    /// Specular/gloss mask (linear).
    Mask,
}

/// One mip level of an encoded texture.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mip {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

/// Full mip chain of one encoded texture.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompressedTexture {
    pub mips: Vec<Mip>,
}

/// Box-filtered mip chain of tightly packed RGBA8 pixels, starting at the
/// full resolution and ending at 1x1.
pub fn mip_chain(width: u32, height: u32, rgba: &[u8]) -> Vec<(u32, u32, Vec<u8>)> {
    let mut levels = vec![(width, height, rgba.to_vec())];
    loop {
        let (w, h, ref data) = levels[levels.len() - 1];
        if w <= 1 && h <= 1 {
            break;
        }
        let nw = (w / 2).max(1);
        let nh = (h / 2).max(1);
        let mut next = vec![0u8; (nw * nh * 4) as usize];
        for y in 0..nh {
            for x in 0..nw {
                let mut sum = [0u32; 4];
                let mut count = 0u32;
                for dy in 0..2 {
                    for dx in 0..2 {
                        let sx = (x * 2 + dx).min(w - 1);
                        let sy = (y * 2 + dy).min(h - 1);
                        let offset = ((sy * w + sx) * 4) as usize;
                        for c in 0..4 {
                            sum[c] += u32::from(data[offset + c]);
                        }
                        count += 1;
                    }
                }
                let offset = ((y * nw + x) * 4) as usize;
                for c in 0..4 {
                    next[offset + c] = ((sum[c] + count / 2) / count) as u8;
                }
            }
        }
        levels.push((nw, nh, next));
    }
    levels
}

/// Encodes one texture to its BC format with a full mip chain.
pub fn compress(kind: MaterialKind, width: u32, height: u32, rgba: &[u8]) -> CompressedTexture {
    let mips: Vec<(u32, u32, Vec<u8>)> = mip_chain(width, height, rgba)
        .into_iter()
        // Every compressed mip must be whole 4x4 blocks: the encoder's
        // output size is only defined for block-aligned surfaces.
        .filter(|(w, h, _)| w.is_multiple_of(4) && h.is_multiple_of(4))
        .collect();
    CompressedTexture {
        mips: mips
            .into_iter()
            .map(|(w, h, data)| Mip {
                width: w,
                height: h,
                data: match kind {
                    MaterialKind::Normal => {
                        // Tightly packed RG: the BC5 kernel only reads two
                        // channels per texel.
                        let mut rg = Vec::with_capacity((w * h * 2) as usize);
                        for pixel in data.as_chunks::<4>().0 {
                            rg.push(pixel[0]);
                            rg.push(pixel[1]);
                        }
                        let surface = intel_tex_2::RgSurface {
                            data: &rg,
                            width: w,
                            height: h,
                            stride: w * 2,
                        };
                        intel_tex_2::bc5::compress_blocks(&surface)
                    }
                    MaterialKind::Diffuse => {
                        let surface = intel_tex_2::RgbaSurface {
                            data: &data,
                            width: w,
                            height: h,
                            stride: w * 4,
                        };
                        intel_tex_2::bc7::compress_blocks(
                            &intel_tex_2::bc7::alpha_fast_settings(),
                            &surface,
                        )
                    }
                    MaterialKind::Mask => {
                        let surface = intel_tex_2::RgbaSurface {
                            data: &data,
                            width: w,
                            height: h,
                            stride: w * 4,
                        };
                        intel_tex_2::bc7::compress_blocks(
                            &intel_tex_2::bc7::opaque_fast_settings(),
                            &surface,
                        )
                    }
                },
            })
            .collect(),
    }
}

/// Compressed formats require block-aligned dimensions.
pub fn block_aligned(width: u32, height: u32) -> bool {
    width.is_multiple_of(4) && height.is_multiple_of(4) && width > 0 && height > 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mip_chain_halves_down_to_one() {
        let rgba = vec![128u8; 8 * 8 * 4];
        let sizes: Vec<(u32, u32)> = mip_chain(8, 8, &rgba)
            .into_iter()
            .map(|(w, h, _)| (w, h))
            .collect();
        assert_eq!(sizes, [(8, 8), (4, 4), (2, 2), (1, 1)]);
    }
}
