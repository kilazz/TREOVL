use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

use super::builder::build_node;
use super::footer::{
    FOOTER_SIZE, MAGIC_FOOTER_1, MAGIC_FOOTER_2, calculate_triumph_crc32, check_footer,
};
use super::header::{GameVersion, HEADER_SIZE, PrpHeader};
use super::node::{PrpNode, parse_node};
use super::sync::{export_smart_assets_with_options, sync_assets_to_chunks_with_progress};
use crate::engine::assets::map::OmpHeaderJson;
use crate::engine::format::Endian;

pub type ProgressCallback<'a> = &'a (dyn Fn(f32, &str) + Send + Sync);

#[derive(Serialize, Deserialize, Debug)]
pub struct ProjectManifest {
    pub header: PrpHeader,
    pub has_footer: bool,
    pub footer_hash2: u32,
    #[serde(default)]
    pub endian: Endian,
    /// Detected from the PRP header version (6.70 = Overlord I, 6.1700 = II).
    /// Older manifests without this field default to `Unknown`.
    #[serde(default)]
    pub game: GameVersion,
    pub root: PrpNode,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub omp_header: Option<OmpHeaderJson>,
}

pub fn unpack_archive(archive_path: &Path, output_dir: &Path) -> Result<(usize, String)> {
    unpack_archive_with_progress(archive_path, output_dir, None)
}

/// Project folder an archive unpacks into when the caller names none:
/// `<game>/Extract/<stem>` inside a game installation (the layout the asset
/// library scans), else `<archive dir>/<stem>`.
pub fn default_project_dir(archive_path: &Path) -> std::path::PathBuf {
    let stem = archive_path
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_else(|| "project".into());
    for ancestor in archive_path.ancestors().skip(1) {
        if ancestor.join("Resources").is_dir() || ancestor.join("Extract").is_dir() {
            return ancestor.join("Extract").join(stem);
        }
    }
    archive_path
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join(stem)
}

/// Destination root of a mass unpack when none is named: picking the game
/// root or its `Resources` folder unpacks into `<game>/Extract`.
pub fn default_mass_unpack_dir(source: &Path) -> std::path::PathBuf {
    if source
        .file_name()
        .is_some_and(|name| name.eq_ignore_ascii_case("Resources"))
    {
        return source.parent().unwrap_or(source).join("Extract");
    }
    source.join("Extract")
}

pub fn unpack_archive_with_progress(
    archive_path: &Path,
    output_dir: &Path,
    progress: Option<ProgressCallback>,
) -> Result<(usize, String)> {
    unpack_archive_with_options(archive_path, output_dir, progress, false)
}

/// `diagnostics` writes the optional tag-tree/schema dumps. They are pure
/// derived data and are off by default.
pub fn unpack_archive_with_options(
    archive_path: &Path,
    output_dir: &Path,
    progress: Option<ProgressCallback>,
    diagnostics: bool,
) -> Result<(usize, String)> {
    if let Some(cb) = progress {
        cb(0.05, "Reading package into memory...");
    }

    let data = fs::read(archive_path)
        .with_context(|| format!("Failed to read archive into memory: {:?}", archive_path))?;

    // Seamless routing: Overlord Map Packages (.omp) are unpacked into a dedicated Level Project
    if data.starts_with(b"OMP") {
        if let Some(cb) = progress {
            cb(0.20, "Unpacking Overlord Map Package (.omp)...");
        }
        return crate::engine::assets::map::unpack_omp_to_project_with_progress(
            archive_path,
            output_dir,
            progress,
        );
    }

    if let Some(cb) = progress {
        cb(0.15, "Parsing PRP/RPK headers and footers...");
    }

    let header = PrpHeader::read(&data)?;
    let footer_opt = check_footer(&data);
    let has_footer = footer_opt.is_some();
    let footer_hash2 = footer_opt.as_ref().map(|f| f.hash2).unwrap_or(0x7C809B8B);
    let endian = footer_opt
        .as_ref()
        .map(|f| f.endian)
        .unwrap_or(header.endian);

    let game = header.game();
    let mut log = format!(
        "Magic: '{}' | Version: {}.{} | Game: {} | Package: '{}' | Platform: {:?}\n",
        header.magic,
        header.major_version,
        header.minor_version,
        game.as_str(),
        header.pack_name,
        endian
    );

    if let Some(ref footer) = footer_opt {
        let crc_payload = &data[..data.len() - FOOTER_SIZE];
        let calc_crc = calculate_triumph_crc32(crc_payload);
        log.push_str(&format!(
            "Footer OK: Original CRC = 0x{:08X} | Calculated CRC = 0x{:08X}\n",
            footer.original_crc, calc_crc
        ));
    }

    fs::create_dir_all(output_dir.join("data"))?;
    super::baseline::store_baseline(archive_path, output_dir)?;

    let payload_end = if has_footer {
        data.len() - FOOTER_SIZE
    } else {
        data.len()
    };
    let payload = &data[HEADER_SIZE..payload_end];

    if let Some(cb) = progress {
        cb(0.30, "Extracting binary chunks hierarchy...");
    }

    let mut chunk_counter = 0;
    let root_node = parse_node(payload, 0, true, true, &mut chunk_counter, output_dir);

    // Persist the FaceFX master bone list from the source PRP so the static
    // dump generator can use real face-rig rest transforms (including bones
    // absent from the body rig such as Head25 and Lips_Lower_C3).
    let face_bones = crate::engine::assets::media::face_rest::parse_face_rig_bones(&data);
    if !face_bones.is_empty() {
        let face_dir = output_dir.join("edit").join("facefx");
        let _ = fs::create_dir_all(&face_dir);
        let stem = archive_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("face");
        let path = face_dir.join(format!("{stem}.facebones.json"));
        let _ = fs::write(path, serde_json::to_string_pretty(&face_bones)?);
    }

    // The manifest is written only after smart-asset export, because the
    // reliable game discriminator lives in the exported `.fxe` files.

    if let Some(cb) = progress {
        cb(
            0.60,
            "Exporting smart editable assets (JSON/3D/Textures)...",
        );
    }

    match export_smart_assets_with_options(output_dir, progress, diagnostics) {
        Ok(count) => {
            log.push_str(&format!(
                "[+] Smart workspace created: {} editable assets exported to 'edit/'.\n",
                count
            ));
        }
        Err(err) => {
            log.push_str(&format!(
                "[!] Warning: Smart asset export encountered an issue: {}\n",
                err
            ));
        }
    }

    // Shader archive: when the unpacked file itself is a `.psp` (an RPK with
    // compiled shaders), extract them into `edit/shaders/`. A plain PRP does
    // not pull in a sibling System.psp — that is an explicit separate unpack.
    if archive_path.extension().and_then(|e| e.to_str()) == Some("psp")
        && let Ok(psp_data) = fs::read(archive_path)
    {
        let shaders = crate::engine::assets::shader::extract_shaders_from_archive(&psp_data);
        if !shaders.is_empty() {
            let shader_dir = output_dir.join("edit").join("shaders");
            let _ = fs::create_dir_all(&shader_dir);
            for (i, sh) in shaders.iter().enumerate() {
                let tag = match sh.kind {
                    crate::engine::assets::shader::ShaderType::VertexDXBC => "vs",
                    crate::engine::assets::shader::ShaderType::PixelDXBC => "ps",
                    crate::engine::assets::shader::ShaderType::InternalHLSL => "hlsl",
                };
                let safe: String = sh
                    .name
                    .chars()
                    .map(|c| {
                        if c.is_ascii_alphanumeric() || c == '.' || c == '_' {
                            c
                        } else {
                            '_'
                        }
                    })
                    .collect();
                let path = shader_dir.join(format!("{:04}_{}_{}.bin", i, tag, safe));
                let _ = fs::write(&path, &sh.bytes);
            }
            log.push_str(&format!(
                "[+] Extracted {} compiled shaders to 'edit/shaders/'.\n",
                shaders.len()
            ));
            if crate::engine::assets::shader::find_decompiler().is_some() {
                let (ok, failed) = crate::engine::assets::shader::decompile_shader_dir(&shader_dir);
                log.push_str(&format!(
                    "[+] Decompiled {} shaders to HLSL ({} failed).\n",
                    ok, failed
                ));
            } else {
                log.push_str("[!] HlslDecompiler not found; only .bin shader bytecode written.\n");
            }
        }
    }

    // The PRP header is `6.70` in both games, so it mislabels Overlord II as
    // Overlord I. FaceFX archive versions (1700 vs 1720) are decisive now that
    // the smart assets have been exported; otherwise keep the header fallback.
    let game = match GameVersion::from_extracted_dir(output_dir) {
        GameVersion::Unknown => game,
        detected => {
            if detected != game {
                log = log.replace(
                    &format!("Game: {}", game.as_str()),
                    &format!("Game: {}", detected.as_str()),
                );
                log.push_str(&format!(
                    "[i] Game tag corrected from FaceFX archives: {} -> {}\n",
                    game.as_str(),
                    detected.as_str()
                ));
            }
            detected
        }
    };

    let manifest = ProjectManifest {
        header,
        has_footer,
        footer_hash2,
        endian,
        game,
        root: root_node,
        omp_header: None,
    };
    let manifest_path = output_dir.join("project.json");
    let manifest_file = fs::File::create(&manifest_path)?;
    serde_json::to_writer_pretty(manifest_file, &manifest)?;

    // Identity layer: GUI and CLI both get developer-like names automatically.
    if let Some(cb) = progress {
        cb(0.95, "Building named identity and migrating edit paths...");
    }
    match super::identity::finalize_unpack(output_dir) {
        Ok((renamed, kept)) => log.push_str(&format!(
            "[+] Named identity built; {renamed} edit paths renamed, {kept} kept.\n"
        )),
        Err(e) => log.push_str(&format!("[!] Identity finalize failed: {e}\n")),
    }

    if let Some(cb) = progress {
        cb(1.0, "Extraction complete!");
    }

    Ok((chunk_counter as usize, log))
}

pub fn pack_archive(
    project_dir: &Path,
    output_archive: &Path,
    compression_level: u32,
) -> Result<usize> {
    pack_archive_with_progress(project_dir, output_archive, compression_level, None)
}

pub fn pack_archive_with_progress(
    project_dir: &Path,
    output_archive: &Path,
    compression_level: u32,
    progress: Option<ProgressCallback>,
) -> Result<usize> {
    let manifest_path = project_dir.join("project.json");
    if !manifest_path.exists() {
        bail!(
            "Project manifest 'project.json' not found in {:?}",
            project_dir
        );
    }

    let manifest_str = fs::read_to_string(&manifest_path)?;
    let manifest: ProjectManifest = serde_json::from_str(&manifest_str)?;

    // Seamless routing: Recompile OMP maps with prepended OMP header
    if manifest.header.magic == "OMP" || manifest.omp_header.is_some() {
        return crate::engine::assets::map::pack_omp_from_project_with_progress(
            project_dir,
            output_archive,
            compression_level,
            progress,
        );
    }

    if let Some(cb) = progress {
        cb(0.10, "Syncing modified assets into binary chunks...");
    }

    if let Ok(synced) = sync_assets_to_chunks_with_progress(project_dir, progress)
        && synced > 0
    {
        println!(
            "[*] Synced {} modified assets from 'edit/' into 'data/' using baseline.prp.",
            synced
        );
    }

    if let Some(cb) = progress {
        cb(0.50, "Serializing container node tree...");
    }

    let payload = build_node(
        &manifest.root,
        project_dir,
        compression_level,
        manifest.endian,
    )?;

    if let Some(cb) = progress {
        cb(0.85, "Writing archive headers and checksums...");
    }

    let mut final_binary = manifest.header.write(payload.len() as u32)?;
    final_binary.extend(payload);

    if manifest.has_footer {
        let crc = calculate_triumph_crc32(&final_binary);
        let mut footer = Vec::with_capacity(FOOTER_SIZE);
        let _ = manifest.endian.write_u32(&mut footer, MAGIC_FOOTER_1);
        let _ = manifest.endian.write_u32(&mut footer, MAGIC_FOOTER_2);
        let _ = manifest.endian.write_u32(&mut footer, crc);
        let _ = manifest
            .endian
            .write_u32(&mut footer, manifest.footer_hash2);
        final_binary.extend(footer);
    }

    fs::write(output_archive, &final_binary)?;

    if let Some(cb) = progress {
        cb(1.0, "Package successfully built!");
    }

    Ok(final_binary.len())
}

#[cfg(test)]
mod default_dir_tests {
    use super::{default_mass_unpack_dir, default_project_dir};

    #[test]
    fn archives_of_an_installation_unpack_into_extract() {
        let root = std::env::temp_dir().join(format!("treovl_default_dir_{}", std::process::id()));
        let _ = std::fs::create_dir_all(root.join("Resources"));
        let archive = root.join("Resources").join("Props Halfling.prp");
        assert_eq!(
            default_project_dir(&archive),
            root.join("Extract").join("Props Halfling")
        );
        assert_eq!(
            default_mass_unpack_dir(&root.join("Resources")),
            root.join("Extract")
        );
        assert_eq!(default_mass_unpack_dir(&root), root.join("Extract"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn loose_archives_unpack_next_to_themselves() {
        let dir = std::env::temp_dir().join(format!("treovl_loose_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        assert_eq!(
            default_project_dir(&dir.join("Thing.rpk")),
            dir.join("Thing")
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
