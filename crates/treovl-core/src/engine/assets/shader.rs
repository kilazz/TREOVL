use super::{parse_chunk_elements, parse_typed_container};
use crate::engine::format::read_length_prefixed_string;
use anyhow::{Result, bail};

#[derive(Debug, PartialEq)]
pub enum ShaderType {
    VertexDXBC,
    PixelDXBC,
    InternalHLSL,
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

    if shader_type == ShaderType::InternalHLSL && largest_chunk.len() > 4 {
        largest_chunk = largest_chunk[4..].to_vec();
        while largest_chunk.last() == Some(&0) {
            largest_chunk.pop();
        }
    }

    Ok((largest_chunk, shader_type, shader_name))
}
