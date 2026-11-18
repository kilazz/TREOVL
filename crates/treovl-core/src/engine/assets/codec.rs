use anyhow::{Context, Result, bail};

use crate::engine::assets::sniffer::AssetKind;
use crate::engine::format::Endian;

/// Input bundle for a re-encode operation, kept in one place so every codec
/// receives the same context instead of a long argument list.
pub struct ReencodeInput<'a> {
    pub baseline_chunk: &'a [u8],
    pub asset_bytes: &'a [u8],
    pub endian: Endian,
    pub project_dir: Option<&'a std::path::Path>,
    pub rel_asset_path: Option<&'a str>,
}

/// Common contract for every asset kind handled by TREOVL.
///
/// The GUI, CLI, sync engine and coverage audit all go through this trait
/// instead of each carrying their own `match AssetKind`.
pub trait AssetCodec {
    /// The kind this codec handles.
    fn kind(&self) -> AssetKind;

    /// Best-effort export into the JSON/text form used by the editor.
    fn export_json(&self, data: &[u8], stem: &str) -> anyhow::Result<Option<String>>;

    /// Re-encode an edited asset back into a chunk.
    fn reencode(&self, input: &ReencodeInput) -> anyhow::Result<Vec<u8>>;
}

impl AssetCodec for AssetKind {
    fn kind(&self) -> AssetKind {
        *self
    }

    fn export_json(&self, data: &[u8], stem: &str) -> anyhow::Result<Option<String>> {
        use crate::engine::assets::sniffer::AssetKind;
        Ok(match self {
            AssetKind::Character => {
                crate::engine::assets::character::export_character_to_json(data, stem).ok()
            }
            AssetKind::Projectile => {
                crate::engine::assets::projectile::export_projectile_to_json(data, stem).ok()
            }
            AssetKind::Attachment => {
                crate::engine::assets::attachment::export_attachment_to_json(data).ok()
            }
            AssetKind::Material => {
                crate::engine::assets::material::export_material_to_json(data).ok()
            }
            AssetKind::Object => crate::engine::assets::object::export_object_to_json(data).ok(),
            AssetKind::TerrainPalette => {
                crate::engine::assets::terrain_palette::export_terrain_palette_to_json(data).ok()
            }
            AssetKind::Vfx => crate::engine::assets::vfx::export_vfx_to_json(data).ok(),
            AssetKind::Event => {
                crate::engine::assets::logic::event::export_event_to_json(data).ok()
            }
            AssetKind::Collision => {
                crate::engine::assets::collision::export_collision_to_json(data, stem).ok()
            }
            AssetKind::Font => crate::engine::assets::font::export_font_to_json(data).ok(),
            AssetKind::FaceFx => {
                crate::engine::assets::media::facefx::export_facefx_to_json(data, stem).ok()
            }
            AssetKind::Dta => crate::engine::assets::dta::export_dta_to_json(data, stem).ok(),
            AssetKind::VoicePackage => crate::engine::assets::vpk::export_vpk_to_json(data).ok(),
            AssetKind::M8ldMap => crate::engine::assets::m8ld::export_m8ld_to_json(data).ok(),
            AssetKind::UiSprite => crate::engine::assets::ui::cptx::export_cptx_to_json(data).ok(),
            AssetKind::Environment => {
                crate::engine::assets::environment::export_environment_to_json(data).ok()
            }
            AssetKind::Parameter => {
                crate::engine::assets::parameter::export_parameter_to_json(data, stem).ok()
            }
            AssetKind::UI => crate::engine::assets::ui::nodes::export_ui_to_json(data).ok(),
            AssetKind::Animation => {
                crate::engine::assets::animation::export_animation_to_json(data).ok()
            }
            _ => None,
        })
    }

    fn reencode(&self, input: &ReencodeInput) -> anyhow::Result<Vec<u8>> {
        use crate::engine::assets::sniffer::AssetKind;
        match self {
            AssetKind::Projectile => import_json(input.asset_bytes, "Projectile JSON", |json| {
                crate::engine::assets::projectile::import_projectile_from_json(json, input.endian)
            }),
            AssetKind::Character => import_json(input.asset_bytes, "Character JSON", |json| {
                crate::engine::assets::character::import::import_character_from_json_files_with_baseline(
                    json,
                    input.project_dir,
                    input.endian,
                    Some(input.baseline_chunk),
                )
            }),
            AssetKind::Attachment => import_json(input.asset_bytes, "Attachment JSON", |json| {
                crate::engine::assets::attachment::import_attachment_from_json_with_endian(
                    json,
                    input.endian,
                )
            }),
            AssetKind::Texture => crate::engine::assets::texture::replace_texture_in_chunk(
                input.baseline_chunk,
                input.asset_bytes,
            ),
            AssetKind::Audio => {
                crate::engine::assets::audio::replace_wav(input.baseline_chunk, input.asset_bytes)
            }
            AssetKind::Material => import_json(input.asset_bytes, "Material JSON", |json| {
                crate::engine::assets::material::import_material_from_json_with_endian(
                    json,
                    input.endian,
                )
            }),
            AssetKind::Mesh => {
                let is_glb = input.rel_asset_path.is_some_and(|p| p.ends_with(".glb"))
                    || input.asset_bytes.starts_with(b"glTF");
                if is_glb {
                    crate::engine::assets::mesh::import_glb_to_mesh(
                        input.baseline_chunk,
                        input.asset_bytes,
                    )
                } else {
                    let obj_str = decode_text(input.asset_bytes, "OBJ file")?;
                    crate::engine::assets::mesh::import_obj_to_mesh(input.baseline_chunk, obj_str)
                }
            }
            AssetKind::Lua => {
                let bytecode = if input.rel_asset_path.is_some_and(|p| p.ends_with(".lua")) {
                    if let Some(proj) = input.project_dir
                        && let Some(rel) = input.rel_asset_path
                    {
                        let abs_path = proj.join(rel);
                        match crate::engine::assets::lua::compile_lua_script(&abs_path) {
                            Ok(compiled_bin) => compiled_bin,
                            Err(e) => {
                                eprintln!("[!] {}", e);
                                let luac_path = abs_path.with_extension("luac");
                                if luac_path.exists() {
                                    std::fs::read(luac_path)?
                                } else {
                                    bail!("Cannot sync Lua script: {}", e);
                                }
                            }
                        }
                    } else {
                        input.asset_bytes.to_vec()
                    }
                } else {
                    input.asset_bytes.to_vec()
                };
                crate::engine::assets::lua::replace_lua_bytecode(input.baseline_chunk, &bytecode)
            }
            AssetKind::UI => import_json(input.asset_bytes, "UI JSON", |json| {
                crate::engine::assets::ui::import_ui_from_json(json)
            }),
            AssetKind::Object => import_json(input.asset_bytes, "Object JSON", |json| {
                crate::engine::assets::object::import::import_object_from_json_with_baseline(
                    json,
                    input.endian,
                    Some(input.baseline_chunk),
                )
            }),
            AssetKind::TerrainPalette => {
                import_json(input.asset_bytes, "Terrain Palette JSON", |json| {
                    crate::engine::assets::terrain_palette::import_terrain_palette_from_json_with_endian(
                    json, input.endian,
                )
                })
            }
            AssetKind::Vfx => import_json(input.asset_bytes, "VFX JSON", |json| {
                crate::engine::assets::logic::vfx::import::import_vfx_from_json_with_baseline(
                    json,
                    input.endian,
                    Some(input.baseline_chunk),
                )
            }),
            AssetKind::Event => import_json(input.asset_bytes, "Event JSON", |json| {
                crate::engine::assets::event::import_event_from_json_with_baseline(
                    json,
                    Some(input.baseline_chunk),
                )
            }),
            AssetKind::Collision => import_json(input.asset_bytes, "Collision JSON", |json| {
                crate::engine::assets::collision::import_collision_from_json(
                    json,
                    input.baseline_chunk,
                )
            }),
            AssetKind::Font => import_json(input.asset_bytes, "Font JSON", |json| {
                crate::engine::assets::font::import_font_from_json_with_endian(
                    json,
                    input.baseline_chunk,
                    input.endian,
                )
            }),
            AssetKind::FaceFx => {
                if let Some(proj) = input.project_dir
                    && let Some(rel) = input.rel_asset_path
                {
                    let fxe_path = proj.join(rel).with_extension("fxe");
                    if fxe_path.exists() {
                        let fxe_data = std::fs::read(&fxe_path)?;
                        if let Some(pos) =
                            input.baseline_chunk.windows(4).position(|w| w == b"FACE")
                        {
                            let mut new_chunk = input.baseline_chunk[..pos].to_vec();
                            new_chunk.extend_from_slice(&fxe_data);
                            return Ok(new_chunk);
                        }
                    }
                }
                Ok(input.baseline_chunk.to_vec())
            }
            AssetKind::Animation => Ok(input.baseline_chunk.to_vec()),
            AssetKind::Dta => import_json(input.asset_bytes, "DTA JSON", |json| {
                crate::engine::assets::dta::import_dta_from_json(json, input.baseline_chunk)
            }),
            AssetKind::VoicePackage => {
                import_json(input.asset_bytes, "Voice Package JSON", |json| {
                    crate::engine::assets::vpk::import_vpk_from_json(json, input.baseline_chunk)
                })
            }
            AssetKind::M8ldMap => {
                let xml_str = decode_text(input.asset_bytes, "M8LD XML file")?;
                let crc = if input.baseline_chunk.len() >= 8
                    && input.baseline_chunk.starts_with(b"M8LD")
                {
                    u32::from_le_bytes(input.baseline_chunk[4..8].try_into().unwrap_or_default())
                } else {
                    0x3707714B
                };
                Ok(crate::engine::assets::m8ld::compile_xml_to_8ld(
                    xml_str, crc,
                ))
            }
            AssetKind::UiSprite => import_json(input.asset_bytes, "UiSprite JSON", |json| {
                if input.baseline_chunk.starts_with(b"CPTX") {
                    crate::engine::assets::cptx::import_cptx_from_json_with_endian(
                        json,
                        input.baseline_chunk,
                        input.endian,
                    )
                } else {
                    crate::engine::assets::ui_sprite::import_ui_sprite_collection_with_endian(
                        json,
                        input.endian,
                    )
                }
            }),
            AssetKind::Environment => import_json(input.asset_bytes, "Environment JSON", |json| {
                crate::engine::assets::environment::import_environment_from_json(
                    json,
                    input.baseline_chunk,
                )
            }),
            AssetKind::Parameter => crate::engine::assets::parameter::import_parameter_from_json(
                input.asset_bytes,
                input.baseline_chunk,
            ),
            AssetKind::Xml => crate::engine::assets::xml::import_xml_payload(
                input.baseline_chunk,
                input.asset_bytes,
            ),
            AssetKind::Generic | AssetKind::Behavior => Ok(input.asset_bytes.to_vec()),
            AssetKind::TypedContainer => Ok(input.baseline_chunk.to_vec()),
        }
    }
}

/// Decodes a UTF-8 text payload.
fn decode_text<'a>(bytes: &'a [u8], label: &str) -> Result<&'a str> {
    std::str::from_utf8(bytes).with_context(|| format!("{} is not valid UTF-8", label))
}

/// Imports a JSON payload back into a chunk.
fn import_json(
    asset_bytes: &[u8],
    label: &str,
    import: impl FnOnce(&str) -> Result<Vec<u8>>,
) -> Result<Vec<u8>> {
    import(decode_text(asset_bytes, label)?)
}

pub fn reencode_asset_to_chunk(
    kind: AssetKind,
    baseline_chunk: &[u8],
    asset_bytes: &[u8],
    endian: Endian,
    project_dir: Option<&std::path::Path>,
    rel_asset_path: Option<&str>,
) -> Result<Vec<u8>> {
    let input = ReencodeInput {
        baseline_chunk,
        asset_bytes,
        endian,
        project_dir,
        rel_asset_path,
    };
    kind.reencode(&input)
}

pub fn export_asset_to_json(kind: AssetKind, data: &[u8], stem: &str) -> Option<String> {
    kind.export_json(data, stem).ok().flatten()
}
