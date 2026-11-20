use anyhow::{Context, Result};
use std::fs;
use std::path::Path;

use super::entities::*;
use super::package::*;
use super::types::*;
use crate::engine::assets::parse_chunk_elements;
use crate::engine::assets::terrain::{add_terrain_to_builder, parse_terrain_geometry};
use crate::engine::container::builder::build_node;
use crate::engine::container::header::PrpHeader;
use crate::engine::container::node::parse_node;
use crate::engine::container::project::{ProgressCallback, ProjectManifest};
use crate::engine::format::Endian;
use crate::utils::gltf_builder::GltfBuilder;

pub fn unpack_omp_to_project_with_progress(
    omp_path: &Path,
    output_dir: &Path,
    progress: Option<ProgressCallback>,
) -> Result<(usize, String)> {
    if let Some(cb) = progress {
        cb(0.10, "Reading Overlord Map Package (.omp)...");
    }

    let data = fs::read(omp_path).with_context(|| format!("Failed to read {:?}", omp_path))?;
    let parsed = parse_omp_package(&data)?;

    let chunks_dir = output_dir.join("chunks");
    let vanilla_dir = output_dir.join("chunks_vanilla");
    let assets_dir = output_dir.join("assets");
    let scripts_dir = assets_dir.join("scripts");

    fs::create_dir_all(&chunks_dir)?;
    fs::create_dir_all(&vanilla_dir)?;
    fs::create_dir_all(&assets_dir)?;
    fs::create_dir_all(&scripts_dir)?;

    if let Some(cb) = progress {
        cb(0.35, "Extracting map chunks hierarchy...");
    }

    let mut chunk_counter = 0;
    let root_node = parse_node(
        &parsed.raw_payload,
        0,
        true,
        true,
        &mut chunk_counter,
        output_dir,
    );

    if let Ok((_, elements)) = parse_chunk_elements(&parsed.raw_payload)
        && let Some((_, terr_data)) = elements.iter().find(|(id, _)| *id == 20)
        && let Ok(geom) = parse_terrain_geometry(terr_data)
    {
        let mut builder = GltfBuilder::new();
        if let Ok(node_idx) = add_terrain_to_builder(
            &mut builder,
            &geom,
            &format!("Terrain_{}", parsed.manifest.map_name),
        ) {
            builder.add_scene(vec![node_idx]);
            if let Ok(glb) = builder.build("Overlord OMP Terrain") {
                let _ = fs::write(assets_dir.join("terrain.glb"), glb);
            }
        }
    }

    if let Some(cb) = progress {
        cb(0.60, "Exporting cutscenes and Lua scripts...");
    }

    fs::write(
        assets_dir.join("cutscenes.json"),
        serde_json::to_string_pretty(&parsed.cutscenes)?,
    )?;

    fs::write(
        assets_dir.join("quests.json"),
        serde_json::to_string_pretty(&parsed.quests)?,
    )?;

    for cs in &parsed.cutscenes {
        let mut script_content = String::new();
        script_content.push_str(&format!("-- Cutscene: {}\n\n", cs.id));

        for ev in &cs.events {
            let mut event_has_code = false;
            let mut track_texts = String::new();

            for tr in &ev.tracks {
                if let Some(ref sc) = tr.script_code {
                    track_texts.push_str(&format!("-- Track: {}\n{}\n\n", tr.label, sc));
                    event_has_code = true;
                }
            }

            if event_has_code {
                script_content.push_str(&format!("-- [Event] {}\n", ev.name));
                if let Some(ref d) = ev.description {
                    script_content.push_str(&format!("-- Description: {}\n", d));
                }
                script_content.push_str(&track_texts);
            }
        }

        if !script_content.trim().is_empty() {
            let safe_name = cs
                .id
                .replace(|c: char| !c.is_alphanumeric() && c != '_', "_");
            let file_path = scripts_dir.join(format!("{}.lua", safe_name));
            let _ = fs::write(file_path, script_content);
        }
    }

    let final_spawners = if !parsed.spawners.is_empty() {
        parsed.spawners
    } else {
        let mut sp = Vec::new();
        if let Ok(entries) = fs::read_dir(&chunks_dir) {
            for e in entries.flatten() {
                let p = e.path();
                if let Ok(meta) = p.metadata()
                    && meta.len() > 10_000
                    && meta.len() < 200_000
                    && let Ok(bytes) = fs::read(&p)
                {
                    let extracted = parse_omp_spawners(&bytes);
                    if !extracted.is_empty() {
                        sp = extracted;
                        break;
                    }
                }
            }
        }
        sp
    };

    let mut final_manifest = parsed.manifest.clone();
    final_manifest.spawner_count = final_spawners.len();

    fs::write(
        assets_dir.join("map_manifest.json"),
        serde_json::to_string_pretty(&final_manifest)?,
    )?;

    fs::write(
        assets_dir.join("dependencies.json"),
        serde_json::to_string_pretty(&parsed.dependencies)?,
    )?;

    fs::write(
        assets_dir.join("spawners.json"),
        serde_json::to_string_pretty(&final_spawners)?,
    )?;

    let prp_header = PrpHeader {
        magic: "OMP".into(),
        major_version: 3,
        minor_version: 0,
        file_id: parsed.header.root_chunk_id,
        data_size: parsed.raw_payload.len() as u32,
        pack_name: parsed.manifest.map_name.clone(),
        endian: Endian::Little,
    };

    let project_manifest = ProjectManifest {
        header: prp_header,
        has_footer: false,
        footer_hash2: 0,
        endian: Endian::Little,
        game: Default::default(),
        root: root_node,
        omp_header: Some(parsed.header.clone()),
    };

    fs::write(
        output_dir.join("project.json"),
        serde_json::to_string_pretty(&project_manifest)?,
    )?;

    let log = format!(
        "OMP Package: '{}' | Header Size: {} B\n\
         • Placed Entities & Spawners: {}\n\
         • Cinematic Cutscenes: {}\n\
         • Quest & Trigger Logic: {}\n\
         • Dependencies: {} archives\n\
         • Standalone Lua scripts saved to 'assets/scripts/*.lua'\n",
        final_manifest.map_name,
        parsed.header.header_size,
        final_manifest.spawner_count,
        final_manifest.cutscene_count,
        final_manifest.extracted_script_count,
        final_manifest.dependency_count
    );

    if let Some(cb) = progress {
        cb(1.0, "Level unpack complete.");
    }

    Ok((chunk_counter as usize, log))
}

pub fn pack_omp_from_project_with_progress(
    project_dir: &Path,
    output_archive: &Path,
    compression_level: u32,
    progress: Option<ProgressCallback>,
) -> Result<usize> {
    let manifest_path = project_dir.join("project.json");
    let manifest_str = fs::read_to_string(&manifest_path)?;
    let manifest: ProjectManifest = serde_json::from_str(&manifest_str)?;

    let omp_hdr = manifest
        .omp_header
        .as_ref()
        .context("Missing omp_header metadata in project.json")?;

    if let Some(cb) = progress {
        cb(0.30, "Rebuilding map container chunks...");
    }

    let payload = build_node(
        &manifest.root,
        project_dir,
        compression_level,
        manifest.endian,
    )?;

    let header_bytes = if let Ok(h_raw) = hex::decode(&omp_hdr.raw_header_hex) {
        if h_raw.len() == omp_hdr.header_size as usize {
            h_raw
        } else {
            rebuild_omp_header_bytes(omp_hdr)?
        }
    } else {
        rebuild_omp_header_bytes(omp_hdr)?
    };

    if let Some(cb) = progress {
        cb(0.80, "Writing binary map package (.omp)...");
    }

    let mut final_file = Vec::with_capacity(header_bytes.len() + payload.len());
    final_file.extend_from_slice(&header_bytes);
    final_file.extend_from_slice(&payload);

    fs::write(output_archive, &final_file)?;

    if let Some(cb) = progress {
        cb(1.0, "Map package built successfully.");
    }

    Ok(final_file.len())
}

fn rebuild_omp_header_bytes(hdr: &OmpHeaderJson) -> Result<Vec<u8>> {
    let size = hdr.header_size as usize;
    let mut out = vec![0u8; size];
    out[0..4].copy_from_slice(OMP_MAGIC);
    if size >= 8 {
        out[4..8].copy_from_slice(&hdr.header_size.to_le_bytes());
    }
    if size >= 16 {
        out[12..16].copy_from_slice(&hdr.root_chunk_id.to_le_bytes());
    }
    if size >= 20 {
        let type_id =
            u32::from_str_radix(hdr.type_id_hex.trim_start_matches("0x"), 16).unwrap_or(0x00460003);
        out[16..20].copy_from_slice(&type_id.to_le_bytes());
    }
    if size >= 52 {
        out[48..52].copy_from_slice(&hdr.map_width.to_le_bytes());
    }
    if size >= 56 {
        out[52..56].copy_from_slice(&hdr.map_height.to_le_bytes());
    }
    Ok(out)
}
