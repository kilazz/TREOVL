mod commands;
mod lua_api;
mod mcp;
mod mod_recipes;

use anyhow::{Context, Result};
use clap::Parser;
use std::fs;
use std::path::PathBuf;

use treovl_core::engine::assets::animation::{parse_animation_clip, parse_facefx_master_bones};
use treovl_core::engine::assets::dta::{
    decompress_dta_payload, export_dta_to_json, import_dta_from_json,
};
use treovl_core::engine::assets::lua::{
    decompile_lua_bytecode, disassemble_lua_bytecode, inspect_lua_bytecode,
};
use treovl_core::engine::assets::map::{
    assemble_level_scene_glb, export_level_to_glb, parse_omp_map,
};
use treovl_core::engine::assets::media::facefx_animation::{
    parse_facefx_animation_set, split_animation_set,
};
use treovl_core::engine::assets::shader::{ShaderType, export_shader};
use treovl_core::engine::assets::sniffer::AssetKind;
use treovl_core::engine::assets::spf::{export_spf_to_json, import_spf_from_json, parse_spf};
use treovl_core::engine::assets::ui::layout::UiControl;
use treovl_core::engine::container::identity::IdentityMap;
use treovl_core::engine::container::project::{pack_archive, unpack_archive_with_options};
use treovl_core::engine::container::schema::{parse_chunk_elements_as_values, parse_with_schema};
use treovl_core::engine::container::sync::{
    clean_rebuild_project, export_smart_assets, revert_single_asset, sync_assets_to_chunks,
};
use treovl_core::engine::container::validator::{
    build_tag_tree, format_report, tag_tree_dump, validate_container,
};
use treovl_core::engine::format::{extract_slices_from_table, parse_raw_container_table};
use treovl_core::engine::project::library::AssetLibrary;
use treovl_core::engine::project::scan::scan_project_assets;
use treovl_core::engine::service;
use treovl_core::utils::diff::{apply_patch, create_diff};

#[derive(Parser)]
#[command(
    name = "TREOVL",
    version = "1.0.0",
    about = "Triumph Engine Overlord Toolkit (TREOVL) ÃƒÂ¢Ã¢â€šÂ¬Ã¢â‚¬Â Modern Reverse Engineering & Modding Toolkit",
    long_about = None
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,
}

mod cli_args;
pub use cli_args::Commands;

fn cli_inspect_voice(voice: &std::path::Path) -> Result<()> {
    use treovl_core::engine::assets::vpk::parse_voice_package;
    let data = fs::read(voice)?;
    let package = parse_voice_package(&data)?;
    println!("--- VOICE PACKAGE ---");
    println!("File:        {}", voice.display());
    println!("Package:     {}", package.package_name);
    println!("Bank id:     {}", package.voice_bank_id);
    println!("Base CLB:    {}", package.base_voice_clb);
    println!("Cues:        {}", package.voice_cues.len());
    for cue in package.voice_cues.iter().take(12) {
        println!("  {:>5} | {}", cue.cue_id, cue.sample_id);
    }
    use treovl_core::engine::assets::vpk::extract_voice_samples;
    let samples = extract_voice_samples(&data);
    println!("Samples:     {}", samples.len());
    for sample in samples.iter().take(8) {
        println!(
            "  slot {:>3} | {} -> {}",
            sample
                .slot
                .map(|s| s.to_string())
                .unwrap_or_else(|| "-".into()),
            sample.cue_name,
            sample.wav_name
        );
    }
    use treovl_core::engine::assets::vpk::{map_cues_to_samples, parse_voice_sample_records};
    if let Ok(records) = parse_voice_sample_records(&data) {
        println!("Cue to sample mapping (inferred):");
        for mapping in map_cues_to_samples(&package, &records) {
            println!(
                "  cue {:>3} | {} -> slot {:>3} | {} -> {}",
                mapping.cue_id, mapping.sample_id, mapping.slot, mapping.cue_name, mapping.wav_name
            );
        }
    }
    Ok(())
}

fn cli_extract_voice(voice: &std::path::Path, out_dir: &std::path::Path) -> Result<()> {
    use treovl_core::engine::assets::vpk::extract_voice_samples;
    let data = fs::read(voice)?;
    let samples = extract_voice_samples(&data);
    fs::create_dir_all(out_dir)?;
    for sample in &samples {
        let path = out_dir.join(sample.file_name());
        fs::write(path, &sample.wav)?;
    }
    println!(
        "[+] Extracted {} WAV samples into {:?}",
        samples.len(),
        out_dir
    );
    if let Some(first) = samples.first() {
        println!(
            "    First: {} Hz, {} channel(s), {} bit",
            first.sample_rate, first.channels, first.bits_per_sample
        );
    }
    Ok(())
}

fn cli_export_localization(resources: &std::path::Path, output: &std::path::Path) -> Result<()> {
    use treovl_core::engine::assets::localization::export_localization_to_json;
    let lib = AssetLibrary::scan(resources)?;
    let json = export_localization_to_json(&lib.localization)?;
    fs::write(output, json.as_bytes())?;
    println!(
        "[+] Exported {} localized lines: {:?}",
        lib.localization.len(),
        output
    );
    Ok(())
}

mod handle;
pub use handle::handle_cli;

/// Replace the payload of one field of a typed container. The value must have
/// exactly the same length, so the container table and every other byte stay
/// untouched. Used for scalar fields of unpacked System.psp records.
fn patch_typed_field(data: &[u8], field_id: u32, value: &[u8]) -> Result<Vec<u8>> {
    if data.len() < 5 {
        anyhow::bail!("chunk is too short to be a typed container");
    }
    let table = parse_raw_container_table(data, 4, false)?;
    let mut found = None;
    for (index, entry) in table.entries.iter().enumerate() {
        if entry.id != field_id {
            continue;
        }
        let start = table.data_start + entry.offset;
        let end = table
            .entries
            .get(index + 1)
            .map(|next| table.data_start + next.offset)
            .unwrap_or(data.len());
        found = Some((start, end));
        break;
    }
    let (start, end) = found.with_context(|| format!("field {field_id} not found"))?;
    if end - start != value.len() {
        anyhow::bail!(
            "field {field_id} holds {} bytes, the new value has {}",
            end - start,
            value.len()
        );
    }
    let mut out = data.to_vec();
    out[start..end].copy_from_slice(value);
    Ok(out)
}

fn parse_field_value(value: &str, float: bool) -> Result<Vec<u8>> {
    if float {
        let number: f32 = value
            .parse()
            .with_context(|| format!("invalid f32: {value}"))?;
        Ok(number.to_le_bytes().to_vec())
    } else if let Some(hex) = value.strip_prefix("0x") {
        Ok(hex::decode(hex).with_context(|| format!("invalid hex bytes: {value}"))?)
    } else {
        let number: i32 = value
            .parse()
            .with_context(|| format!("invalid i32: {value}"))?;
        Ok(number.to_le_bytes().to_vec())
    }
}

/// Add or remove a field by rebuilding the container table. Field payloads are
/// preserved, but the table itself is re-encoded (entry order and small/large
/// flags follow the writer's rules), so byte-for-byte equality is not promised.
fn rebuild_typed_field(data: &[u8], field_id: u32, value: Option<&[u8]>) -> Result<Vec<u8>> {
    if data.len() < 5 {
        anyhow::bail!("chunk is too short to be a typed container");
    }
    let table = parse_raw_container_table(data, 4, false)?;
    let mut entries: Vec<(u32, bool, Vec<u8>)> = extract_slices_from_table(data, &table)
        .into_iter()
        .map(|(id, is_large, payload)| (id, is_large, payload.to_vec()))
        .collect();
    match value {
        Some(bytes) => {
            if entries.iter().any(|(id, _, _)| *id == field_id) {
                anyhow::bail!("field {field_id} already exists; use edit-table-field");
            }
            entries.push((field_id, field_id > 255, bytes.to_vec()));
        }
        None => {
            let before = entries.len();
            entries.retain(|(id, _, _)| *id != field_id);
            if entries.len() == before {
                anyhow::bail!("field {field_id} not found");
            }
        }
    }

    // Compute offsets; a small entry whose payload starts past 255 must be
    // written as a large entry, exactly like the game's container writer.
    let mut offsets = Vec::with_capacity(entries.len());
    let mut offset = 0usize;
    for (id, is_large, payload) in &entries {
        let large = *is_large || *id > 255 || offset > 255;
        offsets.push((*id, large, offset, payload));
        offset += payload.len();
    }

    let small_count = offsets.iter().filter(|(_, large, _, _)| !large).count();
    let large_count = offsets.len() - small_count;
    let mut out = Vec::with_capacity(data.len() + value.map_or(0, <[u8]>::len));
    out.extend_from_slice(&data[..4]); // record flag / typed container id
    out.push((small_count as u8 & 0x7F) | if large_count > 0 { 0x80 } else { 0 });
    if large_count > 0 {
        out.extend_from_slice(&(large_count as u32).to_le_bytes());
    }
    for (id, large, off, _) in &offsets {
        if !large {
            out.push(*id as u8);
            out.push(*off as u8);
        }
    }
    for (id, large, off, _) in &offsets {
        if *large {
            out.extend_from_slice(&id.to_le_bytes());
            out.extend_from_slice(&(*off as u32).to_le_bytes());
        }
    }
    for (_, _, _, payload) in &offsets {
        out.extend_from_slice(payload);
    }
    Ok(out)
}

#[allow(clippy::ptr_arg)] // callers replace the whole body list (add/remove body)
fn cutscene_edit_omp(
    map: &std::path::Path,
    output: &std::path::Path,
    edit: impl FnOnce(&mut Vec<Vec<u8>>) -> anyhow::Result<()>,
) -> anyhow::Result<()> {
    use treovl_core::engine::assets::world::map as m;
    let data = fs::read(map)?;
    let original120 = m::extract_master_item(&data, 120)?;
    let mut bodies = m::raw_bodies_in_item120(&original120);
    edit(&mut bodies)?;
    let item120 = m::rebuild_item120_preserving(&original120, &bodies);
    let patched = m::pack_omp_with_item120(&data, &item120)?;
    fs::write(output, &patched)?;
    Ok(())
}

#[allow(clippy::ptr_arg)] // edit in place inside the owned list
fn edit_track(
    bodies: &mut Vec<Vec<u8>>,
    body: usize,
    track: usize,
    edit_track_fn: impl FnOnce(&[u8]) -> anyhow::Result<Vec<u8>>,
) -> anyhow::Result<()> {
    use treovl_core::engine::assets::world::map as m;
    let body_ref = bodies
        .get_mut(body)
        .ok_or_else(|| anyhow::anyhow!("no body at index {body}"))?;
    let body_bytes = body_ref.clone();
    let mut tracks = m::raw_tracks_in_body(&body_bytes);
    let track_ref = tracks
        .get_mut(track)
        .ok_or_else(|| anyhow::anyhow!("no track at index {track}"))?;
    *track_ref = edit_track_fn(track_ref)?;
    *body_ref = m::rebuild_body_tracks(&body_bytes, &tracks)?;
    Ok(())
}
#[cfg(test)]
mod tests;
