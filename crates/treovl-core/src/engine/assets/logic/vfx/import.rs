use anyhow::{Context, Result};

use super::rebuild::rebuild_emitter_hierarchy;
use super::types::*;
use crate::engine::assets::build_typed_container_with_endian;
use crate::engine::format::Endian;

pub fn import_vfx_from_json(json_str: &str) -> Result<Vec<u8>> {
    import_vfx_from_json_with_endian(json_str, Endian::Little)
}

pub fn import_vfx_from_json_with_endian(json_str: &str, endian: Endian) -> Result<Vec<u8>> {
    import_vfx_from_json_with_baseline(json_str, endian, None)
}

pub fn import_vfx_from_json_with_baseline(
    json_str: &str,
    endian: Endian,
    baseline: Option<&[u8]>,
) -> Result<Vec<u8>> {
    let parsed: VfxGraphJson = serde_json::from_str(json_str)?;
    let clean_type_id = parsed._engine_metadata.type_id.trim_start_matches("0x");
    let type_id = u32::from_str_radix(clean_type_id, 16)
        .context("Invalid TypeID hex in VFX JSON metadata")?;

    let mut elements = Vec::new();

    if let Some(ref path) = parsed.group_path {
        elements.push((20, endian.write_length_prefixed_string(path)));
    }

    if let Some(ref name) = parsed.vfx_name {
        elements.push((21, endian.write_length_prefixed_string(name)));
    }

    if let Some(ref flags_str) = parsed.trigger_flags {
        let clean = flags_str
            .trim()
            .trim_start_matches("0x")
            .trim_start_matches("0X");
        let mask = u32::from_str_radix(clean, 16).unwrap_or(0x16004007);
        elements.push((22, endian.u32_to_bytes(mask).to_vec()));
    }

    if let Some(en) = parsed.enabled {
        elements.push((23, vec![if en { 1 } else { 0 }]));
    }

    for comp in &parsed._engine_metadata.unmapped_components {
        if let Ok(b) = hex::decode(&comp.hex) {
            elements.push((comp.id, b));
        }
    }

    elements.push((19, vec![0xFF, 0xFF, 0xFF, 0xFF]));

    if !parsed.emitters.is_empty() {
        let rebuilt = rebuild_emitter_hierarchy(&parsed.emitters, endian)?;
        elements.push((1, rebuilt));
    }

    // Preserve the elements we do not model, and prefer the baseline bytes for the
    // elements whose rebuild shrank them, so that nothing is lost on a round trip.
    if let Some(baseline) = baseline {
        let owned: std::collections::HashSet<u32> = elements.iter().map(|(id, _)| *id).collect();
        if let Ok((_, baseline_elements)) = crate::engine::assets::parse_typed_container(baseline) {
            for (id, bytes) in &baseline_elements {
                if !owned.contains(id) {
                    elements.push((*id, bytes.clone()));
                }
            }
            for (id, baseline_bytes) in &baseline_elements {
                if let Some((_, modelled_bytes)) = elements.iter_mut().find(|(i, _)| *i == *id)
                    && modelled_bytes.len() < baseline_bytes.len()
                {
                    *modelled_bytes = baseline_bytes.clone();
                }
            }
        }
    }

    elements.sort_by_key(|&(id, _)| id);
    Ok(build_typed_container_with_endian(
        type_id, &elements, endian,
    ))
}
