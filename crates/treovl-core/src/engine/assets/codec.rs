use anyhow::{Context, Result, bail};
use std::path::Path;

use crate::engine::assets::field_schema;
use crate::engine::assets::sniffer::AssetKind;
use crate::engine::container::schema::{parse_chunk_elements_as_values, parse_with_schema};
use crate::engine::format::Endian;
use serde_json::Value;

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
        }
        .map(|s| enrich_type_name(&s)))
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
                if let (Some(proj), Some(rel)) = (input.project_dir, input.rel_asset_path) {
                    // The exported FXE is named by the metadata field, not by
                    // the metadata JSON file name (e.g. `archy.fxe` next to
                    // `archie_chunk_0051_id0x0.json`).
                    let metadata: Value = serde_json::from_slice(input.asset_bytes)?;
                    let fxe_name = metadata
                        .get("fxe_filename")
                        .and_then(|v| v.as_str())
                        .unwrap_or_default();
                    if !fxe_name.is_empty() {
                        let fxe_path = Path::new(rel)
                            .parent()
                            .unwrap_or_else(|| Path::new(""))
                            .join(fxe_name);
                        let fxe_path = proj.join(fxe_path);
                        if fxe_path.is_file() {
                            let fxe_data = std::fs::read(&fxe_path)?;
                            if let Some(pos) = input
                                .baseline_chunk
                                .windows(4)
                                .position(|w| w == b"FACE")
                            {
                                let old_size = metadata
                                    .get("fxe_size")
                                    .and_then(|v| v.as_u64())
                                    .unwrap_or(fxe_data.len() as u64)
                                    as usize;
                                let payload_end =
                                    (pos + old_size).min(input.baseline_chunk.len());
                                let mut new_chunk = input.baseline_chunk[..pos].to_vec();
                                new_chunk.extend_from_slice(&fxe_data);
                                new_chunk.extend_from_slice(&input.baseline_chunk[payload_end..]);
                                return Ok(new_chunk);
                            }
                        }
                    }
                }
                Ok(input.baseline_chunk.to_vec())
            }
            AssetKind::Animation => {
                if input.rel_asset_path.is_some_and(|p| p.ends_with(".json")) {
                    let json = decode_text(input.asset_bytes, "Animation JSON")?;
                    crate::engine::assets::animation::import_animation_from_json(
                        json,
                        input.baseline_chunk,
                    )
                } else {
                    // GLB is the Blender-facing representation. If the sibling
                    // JSON was edited too, the precise JSON wins.
                    if let (Some(proj), Some(rel)) = (input.project_dir, input.rel_asset_path) {
                        let json_rel = Path::new(rel).with_extension("json");
                        let json_path = proj.join(&json_rel);
                        if json_path.is_file() {
                            let bytes = std::fs::read(&json_path)?;
                            let current = crate::engine::format::calculate_crc32(&bytes);
                            let changed = crate::engine::container::sync::read_state(proj)?
                                .and_then(|cache| {
                                    cache
                                        .entries
                                        .get(&json_rel.to_string_lossy().replace('\\', "/"))
                                        .map(|e| e.source_crc32 != current)
                                })
                                .unwrap_or(false);
                            if changed {
                                return Ok(input.baseline_chunk.to_vec());
                            }
                        }
                    }
                    crate::engine::assets::animation::import_animation_from_glb(
                        input.asset_bytes,
                        input.baseline_chunk,
                    )
                }
            }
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
    if !matches!(
        kind,
        AssetKind::Projectile | AssetKind::Character | AssetKind::Attachment | AssetKind::Material
    ) && let Ok(value) = serde_json::from_slice::<Value>(asset_bytes)
        && value
            .get("format_version")
            .and_then(Value::as_u64)
            .unwrap_or(1)
            >= 2
        && let Some(mut elements) = crate::engine::container::schema::elements_from_json(&value)
    {
        let typed = value
            .get("_engine_metadata")
            .and_then(|m| m.get("type_id_hex"))
            .and_then(Value::as_str)
            .and_then(|s| u32::from_str_radix(s.trim_start_matches("0x"), 16).ok())
            // VFX/Event exports put the id in `_engine_metadata.type_id` as a hex
            // string; without this arm the chunk is rebuilt without its type header.
            .or_else(|| {
                value
                    .get("_engine_metadata")
                    .and_then(|m| m.get("type_id"))
                    .and_then(|v| match v {
                        Value::String(s) => u32::from_str_radix(
                            s.trim_start_matches("0x").trim_start_matches("0X"),
                            16,
                        )
                        .ok(),
                        _ => v.as_u64().map(|x| x as u32),
                    })
            })
            .or_else(|| {
                value
                    .get("type_id")
                    .and_then(Value::as_u64)
                    .map(|v| v as u32)
            })
            .or_else(|| {
                value
                    .get("type_id_hex")
                    .and_then(Value::as_str)
                    .and_then(|s| u32::from_str_radix(s.trim_start_matches("0x"), 16).ok())
            });
        let engine_class = value
            .get("_engine_metadata")
            .and_then(|m| m.get("engine_class"))
            .and_then(Value::as_str)
            .or_else(|| value.get("engine_class").and_then(Value::as_str));
        if let Some(semantic) = value.get("semantic_view").and_then(Value::as_object) {
            for (fields_name, fields) in semantic {
                let _ = fields_name;
                let Some(fields) = fields.as_object() else {
                    continue;
                };
                for (name, node) in fields {
                    let Some(tag) = field_schema::tag_for_field(engine_class, name) else {
                        continue;
                    };
                    let Some(val) = node.get("value") else {
                        continue;
                    };
                    let data = if let Some(s) = val.as_str() {
                        Some(endian.write_length_prefixed_string(s))
                    } else if let Some(b) = val.as_bool() {
                        Some(vec![if b { 1 } else { 0 }])
                    } else {
                        val.get("f32")
                            .and_then(Value::as_f64)
                            .map(|f| endian.f32_to_bytes(f as f32).to_vec())
                            .or_else(|| {
                                val.get("u32")
                                    .and_then(Value::as_u64)
                                    .map(|u| endian.u32_to_bytes(u as u32).to_vec())
                            })
                    };
                    if let Some(data) = data
                        && let Some(entry) = elements.iter_mut().find(|(id, _, _)| *id == tag)
                    {
                        entry.2 = data;
                    }
                }
            }
        }
        let mut out = Vec::new();
        if let Some(type_id) = typed
            && type_id != 0
        {
            let _ = endian.write_u32(&mut out, type_id);
        }
        out.extend(
            crate::engine::format::serialize_container_payload_with_endian(
                elements
                    .iter()
                    .map(|(id, large, data)| (*id, *large, data.as_slice())),
                endian,
            ),
        );
        return Ok(out);
    }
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
    let json = kind.export_json(data, stem).ok().flatten()?;
    Some(enrich_with_schema(&json, data))
}

pub fn enrich_with_schema(json: &str, data: &[u8]) -> String {
    let json = json.to_string();
    let mut value: Value = match serde_json::from_str(&json) {
        Ok(v) => v,
        Err(_) => return json,
    };
    value
        .as_object_mut()
        .map(|obj| obj.insert("format_version".to_string(), Value::from(2)));
    let type_id = value
        .get("_engine_metadata")
        .and_then(|m| m.get("type_id"))
        // VFX/Event exports store this as a hex string, not a number. Reading it as
        // u64 only used to force a fallback to parse_chunk_elements_as_values(), which
        // produced a bogus schema with empty `raw` blocks and broke the v2 reimport.
        .and_then(|v| match v {
            Value::String(s) => {
                u32::from_str_radix(s.trim_start_matches("0x").trim_start_matches("0X"), 16)
                    .ok()
                    .map(u64::from)
            }
            _ => v.as_u64(),
        })
        .or_else(|| {
            value
                .get("_engine_metadata")
                .and_then(|m| m.get("type_id_hex"))
                .and_then(Value::as_str)
                .and_then(|s| u32::from_str_radix(s.trim_start_matches("0x"), 16).ok())
                .map(u64::from)
        })
        .unwrap_or(0) as u32;
    let engine_class = value
        .get("_engine_metadata")
        .and_then(|m| m.get("engine_class"))
        .and_then(Value::as_str)
        .or_else(|| value.get("engine_class").and_then(Value::as_str))
        .map(str::to_string);
    if let Some(tree) =
        parse_with_schema(type_id, data).or_else(|| parse_chunk_elements_as_values(data))
    {
        let mut fields = serde_json::Map::new();
        for child in &tree.children {
            let key = format!("tag_{:02X}", child.tag_id);
            let mut entry = serde_json::Map::new();
            entry.insert("kind".to_string(), serde_json::json!(child.kind));
            if let Some(v) = &child.value {
                entry.insert("value".to_string(), v.clone());
            }
            fields.insert(key, serde_json::Value::Object(entry));
        }
        value["schema_fields"] = serde_json::Value::Object(fields);
        let mut semantic_view = serde_json::Map::new();
        for child in &tree.children {
            if let Some(meaning) =
                field_schema::field_meaning(engine_class.as_deref(), Some(type_id), child.tag_id)
                && let Some(group) =
                    field_schema::group_for(engine_class.as_deref(), Some(type_id), child.tag_id)
            {
                let group_obj = semantic_view
                    .entry(group.to_string())
                    .or_insert_with(|| Value::Object(serde_json::Map::new()));
                if let Value::Object(map) = group_obj {
                    map.insert(
                        meaning.name.to_string(),
                        serde_json::json!({
                            "value": child.value,
                            "confidence": meaning.confidence,
                        }),
                    );
                }
            }
        }
        value["semantic_view"] = serde_json::Value::Object(semantic_view);
        if let Ok(schema) = serde_json::to_value(tree) {
            value["schema"] = schema;
        }
    }
    serde_json::to_string_pretty(&value).unwrap_or(json)
}

/// GUI-side v2 field extraction from the enriched v2 JSON (`semantic_view`).
///
/// `character_name`, `resource_tag` and the `model_binding` fields are read
/// from the v2 tree; each falls back to `None` when the character has no such
/// data (the GUI then reads the v1 fields as before).
#[derive(Debug, Clone, Default)]
pub struct EntityV2Fields {
    pub character_name: Option<String>,
    pub resource_tag: Option<String>,
    pub model_object_path: Option<String>,
    pub model_name: Option<String>,
    pub socket_offsets: Vec<crate::engine::assets::character::actor::types::ActorSocketOffsetJson>,
}

pub fn entity_fields_from_v2(json: &str) -> EntityV2Fields {
    let value: Value = match serde_json::from_str(json) {
        Ok(v) => v,
        Err(_) => return EntityV2Fields::default(),
    };
    let semantic = value.get("semantic_view").cloned().unwrap_or(Value::Null);
    let mut out = EntityV2Fields::default();
    let get_str = |path: &[&str]| -> Option<String> {
        let mut node = semantic.get(path[0])?;
        for key in &path[1..] {
            node = node.get(*key)?;
        }
        node.get("value")
            .and_then(Value::as_str)
            .map(str::to_string)
    };
    out.character_name = get_str(&["identity", "character_name"]);
    out.resource_tag = get_str(&["identity", "resource_tag"]);
    out.model_object_path = get_str(&["model_binding", "object_path"]);
    out.model_name = get_str(&["model_binding", "model_name"]);
    out
}

/// GUI-side v2 field write: stores `character_name`, `resource_tag` and the
/// `model_binding` fields into the enriched v2 tree (`semantic_view`).
///
/// Entry shape mirrors `entity_fields_from_v2`: `{"value": <string>}`.
/// GUI-side v2 read: socket offsets from the enriched v2 tree
/// (`semantic_view.attachments.socket_offsets`). Empty when the v2 tree has no
/// such entries (caller falls back to the v1 parse).
pub fn entity_socket_offsets_from_v2(
    json: &str,
) -> Vec<crate::engine::assets::character::actor::types::ActorSocketOffsetJson> {
    let Ok(value) = serde_json::from_str::<Value>(json) else {
        return Vec::new();
    };
    let Some(entry) = value
        .get("semantic_view")
        .and_then(|m| m.get("attachments"))
        .and_then(|m| m.get("socket_offsets"))
        .and_then(|e| e.get("value"))
    else {
        return Vec::new();
    };
    serde_json::from_value(entry.clone()).unwrap_or_default()
}

pub fn entity_fields_to_v2(json: &str, fields: &EntityV2Fields) -> String {
    let mut value: Value = match serde_json::from_str(json) {
        Ok(v) => v,
        Err(_) => return json.to_string(),
    };
    if let Some(obj) = value.as_object_mut() {
        obj.entry("semantic_view".to_string())
            .or_insert_with(|| Value::Object(serde_json::Map::new()));
    }
    let Some(semantic) = value
        .get_mut("semantic_view")
        .and_then(Value::as_object_mut)
    else {
        return json.to_string();
    };
    let put = |semantic: &mut serde_json::Map<String, Value>, group: &str, key: &str, val: &str| {
        let group_value = semantic
            .entry(group.to_string())
            .or_insert_with(|| Value::Object(serde_json::Map::new()));
        if let Value::Object(group_map) = group_value {
            let entry = group_map
                .entry(key.to_string())
                .or_insert_with(|| serde_json::json!({"value": val}));
            if let Value::Object(entry_map) = entry {
                entry_map.insert("value".to_string(), Value::String(val.to_string()));
            }
        }
    };
    if let Some(name) = &fields.character_name {
        put(semantic, "identity", "character_name", name);
    }
    if let Some(tag) = &fields.resource_tag {
        put(semantic, "identity", "resource_tag", tag);
    }
    if let Some(path) = &fields.model_object_path {
        put(semantic, "model_binding", "object_path", path);
    }
    if let Some(name) = &fields.model_name {
        put(semantic, "model_binding", "model_name", name);
    }
    if !fields.socket_offsets.is_empty() {
        let entry = semantic
            .entry("attachments".to_string())
            .or_insert_with(|| Value::Object(serde_json::Map::new()));
        if let Value::Object(map) = entry {
            map.insert(
                "socket_offsets".to_string(),
                serde_json::json!({"value": fields.socket_offsets}),
            );
        }
    }
    serde_json::to_string_pretty(&value).unwrap_or_else(|_| json.to_string())
}

pub fn type_id_name(type_id: u32) -> Option<&'static str> {
    match type_id {
        0x0041004B | 0x00410025 | 0x00000001 => Some("Object"),
        0x00410624 | 0x00410604 | 0x00410602 => Some("Material"),
        0x0046200D | 0x0046304A | 0x0046461D | 0x00461043 => Some("Projectile"),
        0x00464003 | 0x00464019 => Some("Character"),
        0x0046BA00 | 0x0400005F => Some("FaceFX"),
        0x040000B0 | 0x0073003F => Some("Event"),
        _ => None,
    }
}

/// Maps a known unmapped-property id to a readable name.
pub fn property_id_name(id: u32) -> Option<&'static str> {
    match id {
        20 => Some("resource_tag"),
        25 => Some("projectile_name"),
        74 => Some("physics_params"),
        100 => Some("move_animation"),
        102 => Some("direction_vector"),
        _ => None,
    }
}

/// Preferred numeric interpretation for known 4-byte gameplay scalars.
pub fn scalar_preference_for_property(id: u32) -> Option<&'static str> {
    match id {
        80..=93 | 250..=254 => Some("f32"),
        70 | 108 | 111 | 112 | 115 => Some("u32"),
        _ => None,
    }
}

pub fn enrich_type_name(json: &str) -> String {
    let mut value: Value = match serde_json::from_str(json) {
        Ok(v) => v,
        Err(_) => return json.to_string(),
    };
    let engine_class = value
        .get("_engine_metadata")
        .and_then(|m| m.get("engine_class"))
        .and_then(Value::as_str)
        .or_else(|| value.get("engine_class").and_then(Value::as_str))
        .map(str::to_string);
    if let Some(meta) = value.get_mut("_engine_metadata") {
        let type_id = meta.get("type_id").and_then(Value::as_u64).or_else(|| {
            meta.get("type_id_hex")
                .and_then(Value::as_str)
                .and_then(|s| u32::from_str_radix(s.trim_start_matches("0x"), 16).ok())
                .map(u64::from)
        });
        let type_id_u32 = type_id.map(|v| v as u32);
        if let Some(type_id) = type_id
            && let Some(name) = type_id_name(type_id as u32)
        {
            meta["type_name"] = Value::String(name.to_string());
        }
        let template = field_schema::projectile_template(type_id_u32);
        meta["template"] = Value::String(field_schema::template_name(template).to_string());
        let material = field_schema::material_template(type_id_u32);
        if material != field_schema::MaterialTemplate::Generic {
            meta["template"] =
                Value::String(field_schema::material_template_name(material).to_string());
            let slots: Vec<serde_json::Value> = field_schema::material_texture_slots(material)
                .iter()
                .map(|s| Value::String((*s).to_string()))
                .collect();
            meta["texture_slots"] = Value::Array(slots);
        }
        if let Some(props) = meta
            .get_mut("unmapped_properties")
            .and_then(Value::as_array_mut)
        {
            for prop in props.iter_mut() {
                if let Some(id) = prop.get("id").and_then(Value::as_u64)
                    && let Some(name) = property_id_name(id as u32)
                {
                    prop["name"] = Value::String(name.to_string());
                }
            }
        }

        let mut present_ids = Vec::new();
        if let Some(blocks) = meta
            .get_mut("unmapped_raw_blocks")
            .and_then(Value::as_array_mut)
        {
            for block in blocks.iter_mut() {
                let Some(id) = block.get("id").and_then(Value::as_u64) else {
                    continue;
                };
                present_ids.push(id as u32);
                if let Some(meaning) =
                    field_schema::field_meaning(engine_class.as_deref(), type_id_u32, id as u32)
                {
                    block["semantics"] = serde_json::json!({
                        "name": meaning.name,
                        "confidence": meaning.confidence,
                    });
                }
            }
        }

        let expected: Vec<serde_json::Value> =
            field_schema::expected_blocks(engine_class.as_deref(), type_id_u32)
                .iter()
                .filter(|id| !present_ids.contains(id))
                .map(|id| {
                    serde_json::json!({
                        "id": id,
                        "confidence": field_schema::Confidence::Inferred,
                        "reason": "expected for engine class but absent from this file",
                    })
                })
                .collect();
        if !expected.is_empty() {
            meta["missing_inferred_blocks"] = Value::Array(expected);
        }

        if let Some(raw_flags) = meta.get_mut("raw_flags")
            && let Some(bits) = raw_flags.get("set_bits").and_then(Value::as_array)
        {
            let meanings: Vec<serde_json::Value> = bits
                .iter()
                .filter_map(Value::as_u64)
                .filter_map(|bit| {
                    field_schema::flag_meaning(engine_class.as_deref(), type_id_u32, bit as u32)
                        .map(|m| {
                            serde_json::json!({
                                "bit": bit,
                                "name": m.name,
                                "confidence": m.confidence,
                            })
                        })
                })
                .collect();
            if !meanings.is_empty() {
                raw_flags["meanings"] = Value::Array(meanings);
            }
        }
    }
    serde_json::to_string_pretty(&value).unwrap_or_else(|_| json.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entity_fields_v2_roundtrip() {
        let fields = EntityV2Fields {
            character_name: Some("Warrior02".to_string()),
            resource_tag: Some("tags:character:warrior".to_string()),
            model_object_path: Some("Resources/objects/Warrior02_body.fbx".to_string()),
            model_name: Some("Warrior02_body".to_string()),
            socket_offsets: Vec::new(),
        };
        let out = entity_fields_to_v2("{}", &fields);
        let read = entity_fields_from_v2(&out);
        assert_eq!(read.character_name, fields.character_name);
        assert_eq!(read.resource_tag, fields.resource_tag);
        assert_eq!(read.model_object_path, fields.model_object_path);
        assert_eq!(read.model_name, fields.model_name);
    }

    #[test]
    fn entity_socket_offsets_from_v2_reads_attachments() {
        let json = r#"{
            "semantic_view": {
                "attachments": {
                    "socket_offsets": {
                        "value": [
                            {"socket_name": "Hand", "translation": [1.0, 2.0, 3.0],
                             "rotation_quat": [0.0, 0.0, 0.0, 1.0]},
                            {"socket_name": "Back", "translation": [0.1, 0.2, 0.3],
                             "rotation_quat": [0.0, 1.0, 0.0, 0.0]}
                        ],
                        "confidence": "Inferred"
                    }
                }
            }
        }"#;
        let socks = entity_socket_offsets_from_v2(json);
        assert_eq!(socks.len(), 2);
        assert_eq!(socks[0].socket_name, "Hand");
        assert_eq!(socks[0].translation[0], 1.0);
        assert_eq!(socks[1].socket_name, "Back");
        // Empty when nothing there.
        assert!(entity_socket_offsets_from_v2("{}").is_empty());
    }

    #[test]
    fn entity_fields_to_v2_roundtrips_socket_offsets() {
        let socks = vec![
            crate::engine::assets::character::actor::types::ActorSocketOffsetJson {
                socket_name: "Hand".to_string(),
                translation: [1.0, 2.0, 3.0],
                rotation_quat: [0.0, 0.0, 0.0, 1.0],
            },
        ];
        let out = entity_fields_to_v2(
            "{}",
            &EntityV2Fields {
                socket_offsets: socks.clone(),
                ..Default::default()
            },
        );
        let read = entity_socket_offsets_from_v2(&out);
        assert_eq!(read.len(), 1);
        assert_eq!(read[0].socket_name, "Hand");
        assert_eq!(read[0].translation[1], 2.0);
        assert_eq!(read[0].rotation_quat[3], 1.0);
        // And preserves an existing entry shape on re-write.
        let out2 = entity_fields_to_v2(
            &out,
            &EntityV2Fields {
                socket_offsets: socks,
                ..Default::default()
            },
        );
        assert_eq!(entity_socket_offsets_from_v2(&out2).len(), 1);
    }

    #[test]
    fn entity_fields_to_v2_preserves_existing_tree() {
        let json = r#"{"semantic_view": {"identity": {"group": "A"}, "extra": 1}, "schema_fields": {"tag_05": {"kind": "f32", "value": 3.5}}}"#;
        let out = entity_fields_to_v2(
            json,
            &EntityV2Fields {
                character_name: Some("Hero".to_string()),
                resource_tag: None,
                model_object_path: None,
                model_name: None,
                socket_offsets: Vec::new(),
            },
        );
        let value: Value = serde_json::from_str(&out).unwrap();
        // Pre-existing semantic entries preserved.
        assert_eq!(
            value["semantic_view"]["identity"]["group"].as_str(),
            Some("A")
        );
        assert_eq!(value["semantic_view"]["extra"].as_i64(), Some(1));
        // New field written with the same entry shape.
        assert_eq!(
            value["semantic_view"]["identity"]["character_name"]["value"].as_str(),
            Some("Hero")
        );
        // entity_fields_from_v2 reads it back.
        let read = entity_fields_from_v2(&out);
        assert_eq!(read.character_name.as_deref(), Some("Hero"));
    }
}
