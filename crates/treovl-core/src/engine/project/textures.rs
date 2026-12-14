//! Resolution of the diffuse and normal map that belong to a mesh.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use crate::engine::container::identity::IdentityMap;
use crate::utils::dds_decoder;

use super::normalize_asset_tag;
use super::types::ResolvedTexture;

/// Identity maps are large; a level loads hundreds of meshes from the same
/// handful of projects, so parse each project once.
static IDENTITY_CACHE: OnceLock<Mutex<HashMap<PathBuf, Arc<IdentityMap>>>> = OnceLock::new();

fn identity_for(project_dir: &Path) -> Option<Arc<IdentityMap>> {
    let cache = IDENTITY_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(map) = cache.lock().ok()?.get(project_dir).cloned() {
        return Some(map);
    }
    let map = Arc::new(IdentityMap::load(project_dir).ok()?);
    if let Ok(mut cache) = cache.lock() {
        cache.insert(project_dir.to_path_buf(), map.clone());
    }
    Some(map)
}

/// Discovers diffuse, normal and specular/mask textures for a mesh.
pub fn resolve_smart_textures_for_mesh(
    project_dir: Option<&Path>,
    mesh_stem: &str,
    mesh_bytes: Option<&[u8]>,
) -> (
    Option<ResolvedTexture>,
    Option<ResolvedTexture>,
    Option<ResolvedTexture>,
) {
    let base_dir = match project_dir {
        Some(d) => d,
        None => return (None, None, None),
    };

    let assets_dir = base_dir.join("edit");
    let textures_dir = assets_dir.join("textures");
    let objects_dir = assets_dir.join("objects");
    let materials_dir = assets_dir.join("materials");

    let mut candidate_tags: Vec<String> = Vec::new();
    candidate_tags.push(normalize_asset_tag(mesh_stem));

    if let Some(bytes) = mesh_bytes {
        let sniffed = crate::engine::assets::sniffer::sniff_asset(bytes, mesh_stem);
        candidate_tags.push(normalize_asset_tag(&sniffed.display_name));
    }

    if let Ok(Some(cache)) = crate::engine::container::sync::read_state(base_dir) {
        for (glb_path, entry) in &cache.entries {
            let rel = &entry.chunk_rel_path;
            if rel.contains(mesh_stem) || mesh_stem.contains(rel) {
                candidate_tags.push(normalize_asset_tag(glb_path));
            }
        }
    }

    // A mesh loaded from a chunk path (OMP instance id or template reference)
    // arrives with a file name like `chunk_0142_id0x74.bin`. The object JSON
    // binds textures to the engine key `[X]MESH\N`, so recover that key from
    // this project's own identity map. This also covers level-dependency
    // unpack folders, which are not part of the scanned asset library.
    let stem_tag = normalize_asset_tag(mesh_stem);
    if let Some(identity) = identity_for(base_dir) {
        for (identity_name, value) in &identity.entries {
            let field =
                |key: &str| -> &str { value.get(key).and_then(|v| v.as_str()).unwrap_or_default() };
            let key_tag = normalize_asset_tag(field("key"));
            let name_tag = normalize_asset_tag(field("name"));
            let chunk = field("chunk");
            let chunk_tag = normalize_asset_tag(
                Path::new(chunk)
                    .file_stem()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .as_ref(),
            );
            let exact = [key_tag.as_str(), name_tag.as_str(), chunk_tag.as_str()]
                .into_iter()
                .any(|tag| !tag.is_empty() && tag == stem_tag);
            let loose = stem_tag.len() >= 8
                && [key_tag.as_str(), name_tag.as_str(), chunk_tag.as_str()]
                    .into_iter()
                    .any(|tag| {
                        tag.len() >= 8 && (tag.contains(&stem_tag) || stem_tag.contains(tag))
                    });
            if exact || loose {
                candidate_tags.push(key_tag);
                candidate_tags.push(name_tag);
                candidate_tags.push(normalize_asset_tag(identity_name));
            }
        }
    }

    let mut bound_material_name: Option<String> = None;
    if objects_dir.exists()
        && let Ok(entries) = fs::read_dir(&objects_dir)
    {
        for e in entries.flatten() {
            if e.path().extension().is_some_and(|ext| ext == "json")
                && let Ok(content) = fs::read_to_string(e.path())
                && let Ok(v) = serde_json::from_str::<serde_json::Value>(&content)
                && let Some(bindings) = v["mesh_bindings"].as_array()
            {
                for b in bindings {
                    let m_path = b["mesh_path"].as_str().unwrap_or_default();
                    let norm_path = normalize_asset_tag(m_path);

                    if candidate_tags
                        .iter()
                        .any(|tag| tag.contains(&norm_path) || norm_path.contains(tag))
                        && let Some(mat_path) = b["material_path"].as_str()
                    {
                        bound_material_name = Some(mat_path.to_string());
                        break;
                    }
                }
            }
            if bound_material_name.is_some() {
                break;
            }
        }
    }

    let mut diffuse_filename: Option<String> = None;
    let mut normal_filename: Option<String> = None;
    let mut mask_filename: Option<String> = None;

    if let Some(ref mat_target) = bound_material_name
        && materials_dir.exists()
        && let Ok(entries) = fs::read_dir(&materials_dir)
    {
        let target_norm = normalize_asset_tag(mat_target);

        for e in entries.flatten() {
            if e.path().extension().is_some_and(|ext| ext == "json")
                && let Ok(content) = fs::read_to_string(e.path())
                && let Ok(v) = serde_json::from_str::<serde_json::Value>(&content)
            {
                let mat_val = v["blocks"]
                    .as_array()
                    .and_then(|blocks| {
                        blocks
                            .iter()
                            .find(|b| b["id"] == 20)
                            .and_then(|b| b["value"].as_str())
                    })
                    .unwrap_or_default();

                if normalize_asset_tag(mat_val) == target_norm
                    && let Some(blocks) = v["blocks"].as_array()
                {
                    for b in blocks {
                        let role = b["role"].as_str().unwrap_or_default();
                        let b_id = b["id"].as_u64().unwrap_or(0);

                        if let Some(tex_name) = b["name"].as_str() {
                            if (role.contains("Diffuse")
                                || role.contains("Base Color")
                                || b_id == 30)
                                && diffuse_filename.is_none()
                            {
                                diffuse_filename = Some(tex_name.to_string());
                            } else if (role.contains("Normal") || b_id == 42 || b_id == 50)
                                && normal_filename.is_none()
                            {
                                normal_filename = Some(tex_name.to_string());
                            } else if (role.contains("Mask")
                                || role.contains("Specular")
                                || role.contains("Gloss")
                                || b_id == 41
                                || b_id == 44)
                                && mask_filename.is_none()
                            {
                                mask_filename = Some(tex_name.to_string());
                            }
                        }
                    }

                    if diffuse_filename.is_none() {
                        let stem = e
                            .path()
                            .file_stem()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .to_string();
                        if let Some(pos) = stem.find(".dds") {
                            diffuse_filename = Some(stem[..pos + 4].to_string());
                        }
                    }
                }
            }
        }
    }

    let load_texture_by_target = |name_opt: Option<&str>| -> Option<ResolvedTexture> {
        let name = name_opt?;
        let norm_name = normalize_asset_tag(name);

        if textures_dir.exists()
            && let Ok(entries) = fs::read_dir(&textures_dir)
        {
            for e in entries.flatten() {
                let p = e.path();
                if p.is_file() && p.extension().is_some_and(|ext| ext == "dds") {
                    let fname = p.file_name().unwrap_or_default().to_string_lossy();
                    let norm_fname = normalize_asset_tag(&fname);

                    if (norm_fname.contains(&norm_name) || norm_name.contains(&norm_fname))
                        && let Ok(bytes) = fs::read(&p)
                        && let Ok(parsed) =
                            crate::engine::assets::texture::parse_texture_chunk(&bytes)
                    {
                        let rgba = dds_decoder::decode_to_rgba(
                            parsed.width,
                            parsed.height,
                            parsed.format,
                            &parsed.pixel_data,
                        );
                        return Some(ResolvedTexture {
                            filename: fname.to_string(),
                            width: parsed.width,
                            height: parsed.height,
                            rgba,
                        });
                    }
                }
            }
        }
        None
    };

    let resolved_diffuse = load_texture_by_target(diffuse_filename.as_deref());

    let resolved_normal = if let Some(ref n) = normal_filename {
        load_texture_by_target(Some(n))
    } else if let Some(ref diff) = diffuse_filename {
        let base_stem = diff
            .trim_end_matches(".dds")
            .trim_end_matches(".tga")
            .trim_end_matches("_d")
            .trim_end_matches("_diffuse");

        let n_candidates = [
            format!("{}_n.dds", base_stem),
            format!("{}_norm.dds", base_stem),
            format!("{}_normal.dds", base_stem),
        ];

        n_candidates
            .iter()
            .find_map(|c| load_texture_by_target(Some(c)))
    } else {
        None
    };

    let resolved_mask = if let Some(ref m) = mask_filename {
        load_texture_by_target(Some(m))
    } else if let Some(ref diff) = diffuse_filename {
        let base_stem = diff
            .trim_end_matches(".dds")
            .trim_end_matches(".tga")
            .trim_end_matches("_d")
            .trim_end_matches("_diffuse");
        [
            format!("{}_masks.dds", base_stem),
            format!("{}_mask.dds", base_stem),
            format!("{}_s.dds", base_stem),
        ]
        .iter()
        .find_map(|c| load_texture_by_target(Some(c)))
    } else {
        None
    };

    (resolved_diffuse, resolved_normal, resolved_mask)
}

pub fn resolve_smart_texture_for_mesh(
    project_dir: Option<&Path>,
    mesh_stem: &str,
    mesh_bytes: Option<&[u8]>,
) -> Option<ResolvedTexture> {
    let (diffuse, _, _) = resolve_smart_textures_for_mesh(project_dir, mesh_stem, mesh_bytes);
    diffuse
}

/// Resolves textures of a level model through the asset library instead of an
/// unpacked `edit/` folder: the model names materials, a material record names
/// its textures, and the texture record holds the pixels.
///
/// This is the path for pack-backed libraries and for level parts whose
/// project folder is not on disk. `material_refs` are the `[X]MAT\N` identity
/// strings bound by the model chunk.
pub fn resolve_library_textures(
    library: &super::library::AssetLibrary,
    material_refs: &[String],
) -> (
    Option<ResolvedTexture>,
    Option<ResolvedTexture>,
    Option<ResolvedTexture>,
) {
    use crate::engine::assets::media::material::export_material_to_json;

    let mut diffuse = None;
    let mut normal = None;
    let mut mask = None;
    for material_ref in material_refs {
        let Some(material) = library.resolve_identity(material_ref) else {
            continue;
        };
        let Some(bytes) = library.read_asset(material) else {
            continue;
        };
        let Ok(text) = export_material_to_json(&bytes) else {
            continue;
        };
        let Ok(doc) = serde_json::from_str::<serde_json::Value>(&text) else {
            continue;
        };
        let Some(blocks) = doc["blocks"].as_array() else {
            continue;
        };
        let candidates = |ids: &[u64], roles: &[&str]| -> Vec<(String, String)> {
            blocks
                .iter()
                .filter(|block| {
                    block["id"].as_u64().is_some_and(|id| ids.contains(&id))
                        || block["role"].as_str().is_some_and(|text| {
                            let text = text.to_lowercase();
                            roles.iter().any(|role| text.contains(role))
                        })
                })
                .map(|block| {
                    (
                        block["name"].as_str().unwrap_or_default().to_string(),
                        block["ptr"].as_str().unwrap_or_default().to_string(),
                    )
                })
                .collect()
        };
        let load_any = |candidates: Vec<(String, String)>| -> Option<ResolvedTexture> {
            candidates.into_iter().find_map(|(name, ptr)| {
                let asset = library
                    .resolve_identity(&ptr)
                    .or_else(|| library.resolve(&name, None))?;
                let bytes = library.read_asset(asset)?;
                let parsed = crate::engine::assets::texture::parse_texture_chunk(&bytes).ok()?;
                let rgba = dds_decoder::decode_to_rgba(
                    parsed.width,
                    parsed.height,
                    parsed.format,
                    &parsed.pixel_data,
                );
                Some(ResolvedTexture {
                    filename: name,
                    width: parsed.width,
                    height: parsed.height,
                    rgba,
                })
            })
        };
        diffuse = diffuse.or_else(|| load_any(candidates(&[30], &["diffuse", "base color"])));
        normal = normal.or_else(|| load_any(candidates(&[42, 50], &["normal"])));
        mask = mask.or_else(|| load_any(candidates(&[41, 44], &["mask", "specular", "gloss"])));
        if diffuse.is_some() && normal.is_some() && mask.is_some() {
            break;
        }
    }
    // Sibling maps derived from the diffuse name, like the smart path does.
    let load_by_name = |name: Option<String>| -> Option<ResolvedTexture> {
        let name = name?;
        let asset = library.resolve(&name, None)?;
        let bytes = library.read_asset(asset)?;
        let parsed = crate::engine::assets::texture::parse_texture_chunk(&bytes).ok()?;
        let rgba = dds_decoder::decode_to_rgba(
            parsed.width,
            parsed.height,
            parsed.format,
            &parsed.pixel_data,
        );
        Some(ResolvedTexture {
            filename: name,
            width: parsed.width,
            height: parsed.height,
            rgba,
        })
    };
    if let Some(diffuse) = &diffuse {
        let base = diffuse
            .filename
            .trim_end_matches(".dds")
            .trim_end_matches(".tga")
            .trim_end_matches("_d")
            .trim_end_matches("_diffuse")
            .to_string();
        if normal.is_none() {
            normal = [
                format!("{base}_n.dds"),
                format!("{base}_norm.dds"),
                format!("{base}_normal.dds"),
            ]
            .into_iter()
            .find_map(|candidate| load_by_name(Some(candidate)));
        }
        if mask.is_none() {
            mask = [
                format!("{base}_masks.dds"),
                format!("{base}_mask.dds"),
                format!("{base}_s.dds"),
            ]
            .into_iter()
            .find_map(|candidate| load_by_name(Some(candidate)));
        }
    }
    (diffuse, normal, mask)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::project::AssetLibrary;

    #[test]
    #[ignore = "scans the whole game library; run with --ignored and TREOVL_TEST_GAME"]
    fn chunk_stem_resolves_the_same_texture_as_engine_key() {
        let root = treovl_base::data::test_game_root();
        if !AssetLibrary::extract_root(&root).is_dir() {
            return;
        }
        let Ok(lib) = AssetLibrary::scan(&root) else {
            return;
        };
        let mut checked = 0;
        for asset in lib
            .assets
            .iter()
            .filter(|a| a.key.contains("MESH"))
            .take(200)
        {
            let Some(project) = asset
                .chunk_path
                .ancestors()
                .find(|d| d.join("edit").is_dir() && d.join("data").is_dir())
            else {
                continue;
            };
            let by_key = resolve_smart_textures_for_mesh(Some(project), &asset.key, None).0;
            if by_key.is_none() {
                continue;
            }
            let stem = asset
                .chunk_path
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            let by_chunk = resolve_smart_textures_for_mesh(Some(project), &stem, None).0;
            assert!(
                by_chunk.is_some(),
                "{}: chunk stem `{stem}` lost the diffuse resolved by key `{}`",
                asset.display_name,
                asset.key
            );
            checked += 1;
            if checked >= 3 {
                break;
            }
        }
    }
}
