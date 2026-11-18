use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

use crate::engine::assets::parse_typed_container;
use crate::engine::format::read_length_prefixed_string;

/// Marker of the object that lists the bones and the phonemes of the FaceFX rig.
const LINK_FN_PARAMETERS: &[u8] = b"FxLinkFnParameters";

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct FaceFxJson {
    pub _engine_metadata: FaceFxEngineMetadataJson,
    pub actor_name: String,
    pub fxe_filename: String,
    pub fxe_size: usize,
    /// The names the FaceFX rig is built from.
    ///
    /// The first entry is the actor, the following ones are the bones of the face rig
    /// and the rest are the phonemes of the lip sync.
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub face_rig_names: Vec<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct FaceFxEngineMetadataJson {
    pub type_id_hex: String,
    pub resource_path: String,
}

#[derive(Debug, Clone)]
pub struct ExtractedFaceFx {
    pub metadata: FaceFxJson,
    pub fxe_filename: String,
    pub fxe_payload: Vec<u8>,
}

/// Finds the first occurrence of `needle` in `haystack`.
fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

/// Reads the names the FaceFX rig is built from.
///
/// A `.fxe` file is a tagged object graph. The object `FxLinkFnParameters` carries
/// the plain list of the rig: the actor name, the bones of the face rig and the
/// phonemes of the lip sync. The bones are the entries that also appear in the bone
/// palette of the mesh.
pub fn parse_face_rig_names(data: &[u8]) -> Vec<String> {
    crate::engine::assets::media::facefx_archive::parse_facefx_rig_names(data)
}

/// Returns `true` when the `.fxe` payload carries the `FxLinkFnParameters`
/// object that stores the bone palette and the phoneme list of the FaceFX rig.
///
/// A payload without the marker still parses, but the resulting rig list will
/// be empty, so a caller that needs a skinnable rig can check first instead of
/// discovering the empty list later.
pub fn has_rig_list(fxe_payload: &[u8]) -> bool {
    find_subslice(fxe_payload, LINK_FN_PARAMETERS).is_some()
}

pub fn export_facefx(chunk_data: &[u8], stem: &str) -> Result<ExtractedFaceFx> {
    if chunk_data.len() < 5 {
        bail!("Chunk data too short to be a FaceFX container");
    }

    let (type_id, elements) =
        parse_typed_container(chunk_data).context("Failed to parse FaceFX typed container")?;

    let mut resource_path = String::new();
    let mut actor_name = String::new();
    let mut fxe_filename = String::new();
    let mut fxe_payload = Vec::new();

    for (id, chunk) in elements {
        match id {
            20 => {
                if let Some(s) = read_length_prefixed_string(&chunk) {
                    resource_path = s;
                }
            }
            21 => {
                if let Some(s) = read_length_prefixed_string(&chunk) {
                    actor_name = s;
                }
            }
            40 => {
                if let Some(s) = read_length_prefixed_string(&chunk) {
                    fxe_filename = s;
                }
            }
            41 | 30 | 22 => {
                // The payload starts at the "FACE" magic. Everything before it is
                // container bookkeeping and is not part of the .fxe archive.
                if let Some(pos) = find_subslice(&chunk, b"FACE") {
                    fxe_payload = chunk[pos..].to_vec();
                } else if chunk.len() > 100 {
                    fxe_payload = chunk.clone();
                }
            }
            _ => {}
        }
    }

    if fxe_filename.is_empty() {
        fxe_filename = if !actor_name.is_empty() {
            format!("{}.fxe", actor_name)
        } else {
            format!("{}.fxe", stem)
        };
    }

    let face_rig_names = parse_face_rig_names(&fxe_payload);

    let metadata = FaceFxEngineMetadataJson {
        type_id_hex: format!("{:08X}", type_id),
        resource_path,
    };

    let fx_json = FaceFxJson {
        _engine_metadata: metadata,
        actor_name,
        fxe_filename: fxe_filename.clone(),
        fxe_size: fxe_payload.len(),
        face_rig_names,
    };

    Ok(ExtractedFaceFx {
        metadata: fx_json,
        fxe_filename,
        fxe_payload,
    })
}

pub fn export_facefx_to_json(chunk_data: &[u8], stem: &str) -> Result<String> {
    let extracted = export_facefx(chunk_data, stem)?;
    serde_json::to_string_pretty(&extracted.metadata).map_err(|e| anyhow::anyhow!(e))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Builds a minimal `.fxe` that carries a rig list.
    fn rig_file(names: &[&str]) -> Vec<u8> {
        let mut data = Vec::new();
        data.extend_from_slice(b"FACE");
        data.extend_from_slice(&1700u32.to_le_bytes());
        data.extend_from_slice(&9u32.to_le_bytes());
        data.extend_from_slice(b"FaceFX\0\0\0\0");
        data.extend_from_slice(&1000u32.to_le_bytes());
        data.extend_from_slice(&1u16.to_le_bytes());
        data.extend_from_slice(&1u32.to_le_bytes());
        data.extend_from_slice(&26u32.to_le_bytes());
        data.extend_from_slice(&1u32.to_le_bytes());

        data.extend_from_slice(&(LINK_FN_PARAMETERS.len() as u32).to_le_bytes());
        data.extend_from_slice(LINK_FN_PARAMETERS);
        data.extend_from_slice(&0u16.to_le_bytes());
        data.extend_from_slice(&(names.len() as u32).to_le_bytes());
        for name in names {
            data.extend_from_slice(&(name.len() as u32).to_le_bytes());
            data.extend_from_slice(name.as_bytes());
        }
        data
    }

    #[test]
    fn the_rig_names_are_read() {
        let data = rig_file(&["NewActor", "Jaw", "Eye_L"]);
        assert_eq!(
            parse_face_rig_names(&data),
            vec![
                "NewActor".to_string(),
                "Jaw".to_string(),
                "Eye_L".to_string()
            ]
        );
    }

    #[test]
    fn a_file_without_a_rig_list_yields_nothing() {
        assert!(parse_face_rig_names(b"FACE not a rig").is_empty());
    }

    #[test]
    fn has_rig_list_detects_the_marker() {
        assert!(has_rig_list(&rig_file(&["NewActor", "Jaw"])));
        assert!(!has_rig_list(b"FACE not a rig"));
    }
}
