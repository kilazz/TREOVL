use anyhow::Result;
use byteorder::{LittleEndian, WriteBytesExt};
use serde_json::json;
use std::collections::HashMap;
use std::fs;
use std::path::Path;

use super::package::*;
use crate::engine::assets::parse_chunk_elements;
use crate::engine::assets::terrain::{add_terrain_to_builder, parse_terrain_geometry};
use crate::engine::assets::texture::parse_texture_chunk;
use crate::utils::dds_decoder::decode_to_rgba;
use crate::utils::gltf_builder::GltfBuilder;
use crate::utils::png::encode_rgba_to_png;

pub fn export_level_to_glb(chunk_data: &[u8]) -> Result<Vec<u8>> {
    let parsed = parse_omp_package(chunk_data)?;
    let mut builder = GltfBuilder::new();
    let mut scene_nodes = Vec::new();

    if let Ok((_, elements)) = parse_chunk_elements(&parsed.raw_payload)
        && let Some((_, terr_data)) = elements.iter().find(|(id, _)| *id == 20)
        && let Ok(geom) = parse_terrain_geometry(terr_data)
    {
        let t_node = add_terrain_to_builder(
            &mut builder,
            &geom,
            &format!("Terrain_{}", parsed.manifest.map_name),
        )?;
        scene_nodes.push(t_node);
    }

    if let Some(spawn) = parsed.manifest.player_spawn {
        let spawn_node = builder.add_node(json!({
            "name": "Player_Start_Location",
            "translation": spawn
        }));
        scene_nodes.push(spawn_node);
    }

    for spawner in parsed.spawners {
        let s_node = builder.add_node(json!({
            "name": format!("{}_[{}]", spawner.name, spawner.category),
            "translation": spawner.position
        }));
        scene_nodes.push(s_node);
    }

    if scene_nodes.is_empty() {
        let empty = builder.add_node(json!({ "name": "EmptyMap" }));
        scene_nodes.push(empty);
    }

    builder.add_scene(scene_nodes);
    builder.build("Overlord Level Exporter")
}

pub fn assemble_level_scene_glb(omp_data: &[u8], assets_dir: &Path) -> Result<Vec<u8>> {
    let map_info = parse_omp_map(omp_data)?;
    let mut builder = GltfBuilder::new();
    let mut scene_nodes = Vec::new();

    let mut texture_cache: HashMap<String, usize> = HashMap::new();
    let textures_dir = assets_dir.join("textures");

    let mut load_or_convert_texture =
        |tex_name: &str, builder: &mut GltfBuilder| -> Option<usize> {
            let clean = tex_name
                .trim_start_matches("[TEXTURES]\\")
                .trim_start_matches("textures\\")
                .trim_end_matches(".tga")
                .trim_end_matches(".dds");

            if let Some(&idx) = texture_cache.get(clean) {
                return Some(idx);
            }

            let dds_candidate = textures_dir.join(format!("{}.dds", clean));
            let tga_candidate = textures_dir.join(format!("{}.tga", clean));

            let file_path = if dds_candidate.exists() {
                Some(dds_candidate)
            } else if tga_candidate.exists() {
                Some(tga_candidate)
            } else {
                None
            }?;

            let bytes = fs::read(&file_path).ok()?;
            let parsed_tex = parse_texture_chunk(&bytes).ok()?;
            let rgba = decode_to_rgba(
                parsed_tex.width,
                parsed_tex.height,
                parsed_tex.format,
                &parsed_tex.pixel_data,
            );
            let png_bytes = encode_rgba_to_png(parsed_tex.width, parsed_tex.height, &rgba).ok()?;

            let img_idx = builder.add_image(&png_bytes, "image/png");
            let tex_idx = builder.add_texture(img_idx);
            texture_cache.insert(clean.to_string(), tex_idx);
            Some(tex_idx)
        };

    let offset = if omp_data.starts_with(b"OMP") {
        find_omp_master_table_offset(omp_data)
    } else {
        0
    };
    let payload = &omp_data[offset..];
    let (_, elements) = parse_chunk_elements(payload)?;

    if let Some((_, terr_data)) = elements.iter().find(|(id, _)| *id == 20)
        && let Ok(terrain_geom) = parse_terrain_geometry(terr_data)
    {
        let terr_node = add_terrain_to_builder(
            &mut builder,
            &terrain_geom,
            &format!("Terrain_{}", map_info.map_name),
        )?;
        scene_nodes.push(terr_node);
    }

    let meshes_dir = assets_dir.join("meshes");
    let mut mesh_files = Vec::new();
    if meshes_dir.exists()
        && let Ok(entries) = fs::read_dir(&meshes_dir)
    {
        for e in entries.flatten() {
            let fname = e.file_name().to_string_lossy().to_string();
            if fname.ends_with(".glb") {
                mesh_files.push(fname);
            }
        }
    }

    let materials_dir = assets_dir.join("materials");
    let mut model_to_texture: HashMap<String, String> = HashMap::new();

    if materials_dir.exists()
        && let Ok(entries) = fs::read_dir(&materials_dir)
    {
        for e in entries.flatten() {
            let path = e.path();
            if path.extension().is_some_and(|ext| ext == "json")
                && let Ok(text) = fs::read_to_string(&path)
                && let Ok(v) = serde_json::from_str::<serde_json::Value>(&text)
            {
                let mat_stem = path
                    .file_stem()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_lowercase();
                if let Some(blocks) = v["blocks"].as_array() {
                    for b in blocks {
                        if b["btype"] == "texture_link"
                            && let Some(ptr) = b["ptr"].as_str()
                        {
                            model_to_texture.insert(mat_stem.clone(), ptr.to_string());
                            break;
                        }
                    }
                }
            }
        }
    }

    let instances = extract_map_instances(omp_data)?;
    for (i, ent) in instances.iter().enumerate() {
        let mut model_name = format!("{}_{}", ent.name, i + 1);
        let lower_ent = ent.name.to_lowercase();
        let mut node_mesh_idx = None;

        if let Some(matched) = mesh_files
            .iter()
            .find(|f| f.to_lowercase().contains(&lower_ent))
        {
            model_name = format!("{}_[Model: {}]", ent.name, matched);

            if let Some(tex_ptr) = model_to_texture.get(&lower_ent)
                && let Some(tex_idx) = load_or_convert_texture(tex_ptr, &mut builder)
            {
                let mat_idx = builder.add_material(json!({
                    "name": format!("{}_Mat", ent.name),
                    "pbrMetallicRoughness": {
                        "baseColorTexture": { "index": tex_idx },
                        "metallicFactor": 0.05,
                        "roughnessFactor": 0.75
                    }
                }));

                let mut p_bytes = Vec::new();
                p_bytes.write_f32::<LittleEndian>(-1.0)?;
                p_bytes.write_f32::<LittleEndian>(0.0)?;
                p_bytes.write_f32::<LittleEndian>(0.0)?;
                p_bytes.write_f32::<LittleEndian>(1.0)?;
                p_bytes.write_f32::<LittleEndian>(0.0)?;
                p_bytes.write_f32::<LittleEndian>(0.0)?;
                p_bytes.write_f32::<LittleEndian>(1.0)?;
                p_bytes.write_f32::<LittleEndian>(2.0)?;
                p_bytes.write_f32::<LittleEndian>(0.0)?;
                p_bytes.write_f32::<LittleEndian>(-1.0)?;
                p_bytes.write_f32::<LittleEndian>(2.0)?;
                p_bytes.write_f32::<LittleEndian>(0.0)?;

                let p_view = builder.add_buffer_view(&p_bytes, Some(34962));
                let p_acc = builder.add_accessor(p_view, 4, 5126, "VEC3", None, None);

                let mut uv_bytes = Vec::new();
                uv_bytes.write_f32::<LittleEndian>(0.0)?;
                uv_bytes.write_f32::<LittleEndian>(1.0)?;
                uv_bytes.write_f32::<LittleEndian>(1.0)?;
                uv_bytes.write_f32::<LittleEndian>(1.0)?;
                uv_bytes.write_f32::<LittleEndian>(1.0)?;
                uv_bytes.write_f32::<LittleEndian>(0.0)?;
                uv_bytes.write_f32::<LittleEndian>(0.0)?;
                uv_bytes.write_f32::<LittleEndian>(0.0)?;

                let uv_view = builder.add_buffer_view(&uv_bytes, Some(34962));
                let uv_acc = builder.add_accessor(uv_view, 4, 5126, "VEC2", None, None);

                let idx_bytes = [0u16, 1, 2, 0, 2, 3]
                    .iter()
                    .flat_map(|idx| idx.to_le_bytes())
                    .collect::<Vec<u8>>();
                let idx_view = builder.add_buffer_view(&idx_bytes, Some(34963));
                let idx_acc = builder.add_accessor(idx_view, 6, 5123, "SCALAR", None, None);

                let mesh_idx = builder.add_mesh(json!({
                    "name": format!("{}_TexturedMesh", ent.name),
                    "primitives": [{
                        "attributes": {
                            "POSITION": p_acc,
                            "TEXCOORD_0": uv_acc
                        },
                        "indices": idx_acc,
                        "material": mat_idx,
                        "mode": 4
                    }]
                }));
                node_mesh_idx = Some(mesh_idx);
            }
        }

        let mut node_data = json!({
            "name": model_name,
            "translation": ent.position
        });
        if let Some(m_idx) = node_mesh_idx {
            node_data["mesh"] = json!(m_idx);
        }

        let node_id = builder.add_node(node_data);
        scene_nodes.push(node_id);
    }

    if scene_nodes.is_empty() {
        let empty_node = builder.add_node(json!({ "name": "EmptyMap" }));
        scene_nodes.push(empty_node);
    }

    builder.add_scene(scene_nodes);
    builder.build("Overlord Modding Studio Full Textured Level Assembler")
}
