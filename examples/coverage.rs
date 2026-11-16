//! Audit: exports every chunk of a project, imports it back and reports what the
//! round trip lost.
//!
//! Usage: cargo run --example coverage -- <project_dir>

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use TREOVL::engine::assets::codec::reencode_asset_to_chunk;
use TREOVL::engine::assets::sniffer::sniff_asset;
use TREOVL::engine::format::Endian;

/// The elements of a container: id -> size in bytes.
fn structure(data: &[u8]) -> Option<BTreeMap<u32, usize>> {
    if let Ok((_, elements)) = TREOVL::engine::assets::parse_typed_container(data) {
        return Some(elements.into_iter().map(|(id, d)| (id, d.len())).collect());
    }
    if let Ok((_, elements)) = TREOVL::engine::assets::parse_chunk_elements(data) {
        return Some(elements.into_iter().map(|(id, d)| (id, d.len())).collect());
    }
    None
}

/// Exports a chunk into the asset format the editor uses.
fn export_asset(
    kind: TREOVL::engine::assets::sniffer::AssetKind,
    data: &[u8],
    stem: &str,
    workspace: &Path,
) -> Option<Vec<u8>> {
    use TREOVL::engine::assets::sniffer::AssetKind;
    let json = match kind {
        AssetKind::Character => {
            // The character keeps its Lua and FaceFX data in separate files, exactly
            // like the sync does it.
            let mut extracted =
                TREOVL::engine::assets::character::export_character(data, stem).ok()?;
            if let Some(ref fxe) = extracted.embedded_facefx {
                let dir = workspace.join("assets/facefx");
                std::fs::create_dir_all(&dir).ok()?;
                let name = format!("{stem}_face.fxe");
                std::fs::write(dir.join(&name), fxe).ok()?;
                extracted.character.embedded_facefx_file = Some(format!("assets/facefx/{name}"));
            }
            if let Some(ref lua) = extracted.embedded_lua_source {
                let dir = workspace.join("assets/scripts");
                std::fs::create_dir_all(&dir).ok()?;
                let name = format!("{stem}_logic.lua");
                std::fs::write(dir.join(&name), lua.as_bytes()).ok()?;
                extracted.character.lua_script_file = Some(format!("assets/scripts/{name}"));
            }
            serde_json::to_string_pretty(&extracted.character).ok()?
        }
        AssetKind::Projectile => {
            TREOVL::engine::assets::projectile::export_projectile_to_json(data, stem).ok()?
        }
        AssetKind::Attachment => {
            TREOVL::engine::assets::attachment::export_attachment_to_json(data).ok()?
        }
        AssetKind::Material => {
            TREOVL::engine::assets::material::export_material_to_json(data).ok()?
        }
        AssetKind::Object => TREOVL::engine::assets::object::export_object_to_json(data).ok()?,
        AssetKind::TerrainPalette => {
            TREOVL::engine::assets::terrain_palette::export_terrain_palette_to_json(data).ok()?
        }
        AssetKind::Vfx => TREOVL::engine::assets::vfx::export_vfx_to_json(data).ok()?,
        AssetKind::Event => {
            TREOVL::engine::assets::logic::event::export_event_to_json(data).ok()?
        }
        AssetKind::Collision => {
            TREOVL::engine::assets::collision::export_collision_to_json(data, stem).ok()?
        }
        AssetKind::Font => TREOVL::engine::assets::font::export_font_to_json(data).ok()?,
        AssetKind::FaceFx => {
            TREOVL::engine::assets::media::facefx::export_facefx_to_json(data, stem).ok()?
        }
        AssetKind::Dta => TREOVL::engine::assets::dta::export_dta_to_json(data, stem).ok()?,
        AssetKind::VoicePackage => {
            TREOVL::engine::assets::media::vpk::export_vpk_to_json(data).ok()?
        }
        AssetKind::M8ldMap => {
            TREOVL::engine::assets::logic::m8ld::export_m8ld_to_json(data).ok()?
        }
        AssetKind::UiSprite => TREOVL::engine::assets::ui::cptx::export_cptx_to_json(data).ok()?,
        AssetKind::Environment => {
            TREOVL::engine::assets::environment::export_environment_to_json(data).ok()?
        }
        AssetKind::Parameter => {
            TREOVL::engine::assets::logic::parameter::export_parameter_to_json(data, stem).ok()?
        }
        AssetKind::Xml => return None,
        AssetKind::UI => TREOVL::engine::assets::ui::nodes::export_ui_to_json(data).ok()?,
        _ => return None,
    };
    Some(json.into_bytes())
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let project = Path::new(&args[1]);
    let dir = project.join("chunks");

    // A scratch workspace so that the external files of the character do not have to
    // live in the project itself.
    let workspace: PathBuf = std::env::temp_dir().join("treovl_coverage_audit");
    let _ = std::fs::remove_dir_all(&workspace);
    std::fs::create_dir_all(&workspace).expect("scratch workspace");

    let mut paths: Vec<_> = std::fs::read_dir(&dir)
        .expect("chunks dir")
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "bin"))
        .collect();
    paths.sort();

    let mut checked = 0usize;
    let mut lost_elements = 0usize;
    let mut shrunk_elements = 0usize;
    let mut errors = 0usize;

    for p in paths {
        let Ok(data) = std::fs::read(&p) else {
            continue;
        };
        let stem = p
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        let sniffed = sniff_asset(&data, &stem);

        let Some(asset_bytes) = export_asset(sniffed.kind, &data, &stem, &workspace) else {
            continue;
        };

        let rebuilt = match reencode_asset_to_chunk(
            sniffed.kind,
            &data,
            &asset_bytes,
            Endian::Little,
            Some(&workspace),
            None,
        ) {
            Ok(bytes) => bytes,
            Err(e) => {
                errors += 1;
                println!("  [import failed] {stem}: {e}");
                continue;
            }
        };

        checked += 1;

        let (Some(before), Some(after)) = (structure(&data), structure(&rebuilt)) else {
            continue;
        };

        for (id, size) in &before {
            match after.get(id) {
                None => {
                    lost_elements += 1;
                    println!("  [LOST]     {stem:<24} element {id:<5} {size} bytes -> gone");
                }
                Some(new_size) if new_size < size => {
                    shrunk_elements += 1;
                    println!(
                        "  [SHRUNK]   {stem:<24} element {id:<5} {size} -> {new_size} bytes \
                         (-{})",
                        size - new_size
                    );
                }
                Some(new_size) if new_size > size => {
                    println!("  [GROWN]    {stem:<24} element {id:<5} {size} -> {new_size} bytes");
                }
                _ => {}
            }
        }
        for (id, size) in &after {
            if !before.contains_key(id) {
                println!("  [NEW]      {stem:<24} element {id:<5} {size} bytes");
            }
        }
    }

    println!();
    println!(
        "chunks round tripped: {checked}, lost elements: {lost_elements}, \
         shrunk elements: {shrunk_elements}, import errors: {errors}"
    );
    let _ = std::fs::remove_dir_all(&workspace);
}
