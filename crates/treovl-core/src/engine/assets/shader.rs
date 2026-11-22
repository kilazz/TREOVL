use super::{parse_chunk_elements, parse_typed_container};
use crate::engine::format::read_length_prefixed_string;
use anyhow::{Result, bail};

#[derive(Debug, PartialEq)]
pub enum ShaderType {
    VertexDXBC,
    PixelDXBC,
    InternalHLSL,
}

/// One shader extracted from an RPK archive such as `Resources\System.psp`.
pub struct ExtractedShader {
    pub bytes: Vec<u8>,
    pub kind: ShaderType,
    pub name: String,
}

/// Extracts every compiled shader from an RPK image by scanning for the three
/// shader container type IDs. Shader containers are nested inside RPK chunks,
/// so a raw scan is more reliable than walking only the top-level chunk table.
pub fn extract_shaders_from_archive(data: &[u8]) -> Vec<ExtractedShader> {
    let mut offsets = Vec::new();
    for id in [0x00410002u32, 0x00410003, 0x004100BB] {
        let pat = id.to_le_bytes();
        let mut pos = 0usize;
        while let Some(rel) = data[pos..].windows(4).position(|w| w == pat) {
            let off = pos + rel;
            pos = off + 4;
            offsets.push(off);
        }
    }
    offsets.sort_unstable();
    let mut out = Vec::new();
    for off in offsets {
        if let Ok((bytes, kind, name)) = export_shader(&data[off..]) {
            out.push(ExtractedShader { bytes, kind, name });
        }
    }
    out
}

pub fn export_shader(chunk_data: &[u8]) -> Result<(Vec<u8>, ShaderType, String)> {
    let (type_id, elements) = parse_typed_container(chunk_data)?;

    let shader_type = match type_id {
        0x00410002 => ShaderType::VertexDXBC,
        0x00410003 => ShaderType::PixelDXBC,
        0x004100BB => ShaderType::InternalHLSL,
        _ => bail!("Not a valid shader container"),
    };

    let mut largest_chunk = Vec::new();
    let mut shader_name = String::from("unknown_shader");

    for (_, chunk) in &elements {
        if chunk.len() > largest_chunk.len() {
            largest_chunk = chunk.clone();
        }

        if let Some(s) = read_length_prefixed_string(chunk)
            && !s.starts_with("[SHADERS]")
            && s.len() > 2
        {
            shader_name = s;
        }
    }

    // The shader container's element 1 is itself a chunk container. Its
    // sub-element 61 holds the actual compiled shader (version token + CTAB);
    // sub-element 66 is a multi-megabyte shared shader library. Prefer 61.
    if let Some((_, blob)) = elements.iter().find(|(id, _)| *id == 1)
        && let Ok((_, subs)) = parse_chunk_elements(blob)
        && let Some((_, payload)) = subs.iter().find(|(id, data)| {
            *id == 61
                && data.len() >= 8
                && (data.windows(4).any(|w| w == b"CTAB")
                    || u32::from_le_bytes(data[0..4].try_into().unwrap_or_default()) >> 16
                        == 0xffff
                    || u32::from_le_bytes(data[0..4].try_into().unwrap_or_default()) >> 16
                        == 0xfffe)
        })
    {
        largest_chunk = payload.clone();
    }

    if largest_chunk.is_empty() {
        bail!("Shader payload not found in container");
    }

    if shader_type == ShaderType::InternalHLSL {
        // Search the raw container for a length-prefixed block of HLSL source.
        // The chunk table does not expose it reliably, but the source always
        // starts with `struct`/`float`/`void` after a u32 length.
        let mut best: Option<Vec<u8>> = None;
        let mut pos = 0usize;
        while pos + 8 <= chunk_data.len() {
            let len = u32::from_le_bytes(chunk_data[pos..pos + 4].try_into().unwrap_or_default()) as usize;
            // The real source is a small block (a few KB) right after the
            // shader name; cap the size to avoid matching whole-library blobs.
            if (32..=64_000).contains(&len) && pos + 4 + len <= chunk_data.len() {
                let text = &chunk_data[pos + 4..pos + 4 + len];
                let printable = text.iter()
                    .filter(|b| **b == b'\r' || **b == b'\n' || **b == b'\t' || **b >= 0x20)
                    .count();
                if printable * 10 >= text.len() * 9
                    && (text.windows(6).any(|w| w == b"struct")
                        || text.windows(5).any(|w| w == b"float")
                        || text.windows(4).any(|w| w == b"void"))
                    && best.is_none()
                {
                    best = Some(text.to_vec());
                }
            }
            pos += 1;
        }
        if let Some(source) = best {
            largest_chunk = source;
        } else if largest_chunk.len() > 4 {
            largest_chunk = largest_chunk[4..].to_vec();
            while largest_chunk.last() == Some(&0) {
                largest_chunk.pop();
            }
        }
    }

    Ok((largest_chunk, shader_type, shader_name))
}
