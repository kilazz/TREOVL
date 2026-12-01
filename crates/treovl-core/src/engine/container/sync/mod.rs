pub mod cache;
pub mod processors;

pub use cache::{
    AssetSyncCache, AssetSyncEntry, calculate_crc32, mark_leaf_custom, read_state, write_state,
};
pub use processors::{AssetProcessor, ProjectWorkspace};

use crate::engine::container::baseline;

use anyhow::{Context, Result, anyhow, bail};
use rayon::prelude::*;
use std::fs;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::engine::assets::codec::reencode_asset_to_chunk;
use crate::engine::assets::sniffer::{AssetKind, sniff_asset};
use crate::engine::container::schema::{parse_chunk_elements_as_values, parse_with_schema};
use crate::engine::container::validator::{build_tag_tree, tag_tree_dump};
use crate::engine::format::Endian;
use processors::{RawProcessor, get_standard_processors};

pub type ProgressCallback<'a> = &'a (dyn Fn(f32, &str) + Send + Sync);

pub fn export_smart_assets(project_dir: &Path) -> Result<usize> {
    export_smart_assets_with_progress(project_dir, None)
}

pub fn export_smart_assets_with_progress(
    project_dir: &Path,
    progress: Option<ProgressCallback>,
) -> Result<usize> {
    export_smart_assets_with_options(project_dir, progress, false)
}

/// Exports editable assets from the pristine baseline. `diagnostics` controls
/// the optional tag-tree/schema dumps, which are pure derived data.
pub fn export_smart_assets_with_options(
    project_dir: &Path,
    progress: Option<ProgressCallback>,
    diagnostics: bool,
) -> Result<usize> {
    let workspace = ProjectWorkspace::new(project_dir);

    if !workspace.base_dir.exists() || !workspace.chunks_dir.exists() {
        bail!(
            "Project directory or chunks folder does not exist: {:?}",
            workspace.base_dir
        );
    }

    fs::create_dir_all(&workspace.assets_dir)?;

    let processors = get_standard_processors();
    let raw_processor = RawProcessor;

    let source_chunks = baseline::baseline_chunks(project_dir);

    let total_entries = source_chunks.len();
    let processed_counter = AtomicUsize::new(0);
    let derived_dir = project_dir.join(".treovl").join("derived");

    // A second tracked file for animations: the GLB is the Blender-facing
    // representation, the JSON the precise one. Both map to the same chunk.
    let extra_records: Mutex<Vec<(String, AssetSyncEntry)>> = Mutex::new(Vec::new());
    let mut sync_records: Vec<(String, AssetSyncEntry)> = source_chunks
        .par_iter()
        .filter_map(|(filename, data, leaf_path)| {
            let stem = Path::new(filename).file_stem()?.to_string_lossy();
            let sniffed = sniff_asset(data, &stem);

            let res = (|| {
                for processor in &processors {
                    match processor.process(data, &stem, &sniffed, &workspace) {
                        Ok(Some(entry)) => return Some(entry),
                        Ok(None) => continue,
                        Err(e) => {
                            eprintln!(
                                "[!] Processor error on {} ({}): {:#}",
                                stem, sniffed.kind_name, e
                            );
                            continue;
                        }
                    }
                }
                match raw_processor.process(data, &stem, &sniffed, &workspace) {
                    Ok(Some(entry)) => Some(entry),
                    _ => None,
                }
            })();

            // A chunk that now has a smart asset must not keep the stale raw
            // copy written by an older unpack. This is what leaves chunks
            // looking "unparsed" after the parser gains support for them.
            if let Some((rel_path, _)) = res.as_ref()
                && !rel_path.starts_with("edit/raw_data/")
            {
                let stale = workspace
                    .assets_dir
                    .join("raw_chunks")
                    .join(format!("{stem}.bin"));
                if stale.is_file() {
                    let _ = fs::remove_file(stale);
                }
            }

            // Link the exported asset to its exact position in the archive
            // tree instead of relying on the traversal-ordered filename.
            let mut res = res;
            if let Some((_, entry)) = res.as_mut() {
                entry.leaf_path = leaf_path.clone();
                entry.chunk_rel_path = baseline::leaf_rel_path(leaf_path, filename);
            }

            if sniffed.kind == AssetKind::Animation
                && let Some((_, entry)) = res.as_ref()
                && let Ok(entries) = fs::read_dir(workspace.assets_dir.join("animations"))
            {
                for glb in entries.flatten() {
                    let name = glb.file_name().to_string_lossy().to_string();
                    if name.ends_with(".glb") && name.contains(stem.as_ref()) {
                        let bytes = fs::read(glb.path()).unwrap_or_default();
                        let mut glb_entry = entry.clone();
                        glb_entry.source_crc32 = calculate_crc32(&bytes);
                        extra_records
                            .lock()
                            .unwrap_or_else(|poisoned| poisoned.into_inner())
                            .push((format!("edit/animations/{name}"), glb_entry));
                        break;
                    }
                }
            }

            // Pure derived diagnostics. They are never read back by pack, so
            // they live under `.treovl/derived/` and are opt-in.
            if diagnostics {
                let tag_tree_dir = derived_dir.join("tag_trees");
                if fs::create_dir_all(&tag_tree_dir).is_ok()
                    && let Some(tree) = build_tag_tree(data)
                {
                    let _ = fs::write(
                        tag_tree_dir.join(format!("{}.tag_tree", stem)),
                        tag_tree_dump(&tree, None),
                    );
                }
                let schema_dir = derived_dir.join("schema");
                if fs::create_dir_all(&schema_dir).is_ok() {
                    let type_id = if data.len() >= 4 {
                        u32::from_le_bytes(data[0..4].try_into().unwrap_or_default())
                    } else {
                        0
                    };
                    let parsed = parse_with_schema(type_id, data)
                        .or_else(|| parse_chunk_elements_as_values(data));
                    if let Some(tree) = parsed
                        && let Ok(json) = serde_json::to_string_pretty(&tree)
                    {
                        let _ = fs::write(schema_dir.join(format!("{}.json", stem)), json);
                    }
                }
            }

            let current_count = processed_counter.fetch_add(1, Ordering::Relaxed) + 1;
            if let Some(cb) = progress
                && total_entries > 0
                && current_count.is_multiple_of(10)
            {
                let frac = 0.60 + 0.35 * (current_count as f32 / total_entries as f32);
                cb(
                    frac,
                    &format!("Exporting asset {} of {}...", current_count, total_entries),
                );
            }

            res
        })
        .collect();
    sync_records.extend(
        extra_records
            .into_inner()
            .unwrap_or_else(|poisoned| poisoned.into_inner()),
    );

    let mut cache = AssetSyncCache::default();
    for (rel_path, record) in sync_records {
        cache.entries.insert(rel_path, record);
    }

    write_state(project_dir, &cache)?;

    // Resource graph is built on demand by the GUI/CLI via named_map.json;
    // it no longer writes a derived dependency_graph.json during export.

    Ok(cache.entries.len())
}

pub fn sync_assets_to_chunks(project_dir: &Path) -> Result<usize> {
    sync_assets_to_chunks_with_progress(project_dir, None)
}

pub fn sync_assets_to_chunks_with_progress(
    project_dir: &Path,
    progress: Option<ProgressCallback>,
) -> Result<usize> {
    let Some(mut cache) = read_state(project_dir)? else {
        return Ok(0);
    };
    let mut synced_count = 0;

    let manifest_endian = project_dir
        .join("project.json")
        .exists()
        .then(|| {
            fs::read_to_string(project_dir.join("project.json"))
                .ok()
                .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
                .and_then(|v| {
                    v.get("endian")
                        .and_then(|e| serde_json::from_value::<Endian>(e.clone()).ok())
                })
        })
        .flatten()
        .unwrap_or(Endian::Little);

    let total = cache.entries.len();
    let mut current: usize = 0;

    for (rel_asset_path, entry) in cache.entries.iter_mut() {
        current += 1;
        if let Some(cb) = progress
            && total > 0
            && current.is_multiple_of(15)
        {
            let frac = 0.10 + 0.35 * (current as f32 / total as f32);
            cb(
                frac,
                &format!("Checking modifications {}/{}...", current, total),
            );
        }

        let chunk_file_name = Path::new(&entry.chunk_rel_path)
            .file_name()
            .context("Invalid chunk relative path")?
            .to_string_lossy()
            .to_string();
        let working_chunk_path = project_dir.join(&entry.chunk_rel_path);
        if let Some(parent) = working_chunk_path.parent() {
            fs::create_dir_all(parent)?;
        }
        let abs_asset_path = project_dir.join(rel_asset_path);

        if !abs_asset_path.exists() {
            if entry.is_modified
                && baseline::restore_chunk_at(project_dir, &entry.chunk_rel_path, &chunk_file_name)
                    .is_ok()
            {
                entry.is_modified = false;
                synced_count += 1;
            }
            continue;
        }

        let asset_bytes = match fs::read(&abs_asset_path) {
            Ok(b) => b,
            Err(_) => continue,
        };

        let current_crc = calculate_crc32(&asset_bytes);

        if current_crc != entry.source_crc32 {
            let baseline_chunk = baseline::read_baseline_chunk(project_dir, &chunk_file_name)
                .ok_or_else(|| anyhow!("no baseline for {chunk_file_name}"))?;

            let updated_chunk = reencode_asset_to_chunk(
                entry.asset_kind,
                &baseline_chunk,
                &asset_bytes,
                manifest_endian,
                Some(project_dir),
                Some(rel_asset_path),
            )?;

            fs::write(&working_chunk_path, updated_chunk)?;
            entry.is_modified = true;
            synced_count += 1;
        } else if entry.is_modified
            && baseline::restore_chunk_at(project_dir, &entry.chunk_rel_path, &chunk_file_name)
                .is_ok()
        {
            entry.is_modified = false;
            synced_count += 1;
        }
    }

    if synced_count > 0 {
        write_state(project_dir, &cache)?;
    }
    Ok(synced_count)
}

pub fn revert_single_asset(project_dir: &Path, chunk_path_str: &str) -> Result<()> {
    let chunk_path = Path::new(chunk_path_str);
    let chunk_file_name = chunk_path.file_name().context("Invalid chunk filename")?;
    let name = chunk_file_name.to_string_lossy().to_string();

    let chunk_rel_path = if chunk_path_str.starts_with("data/") {
        chunk_path_str.replace('\\', "/")
    } else {
        let found = baseline::data_path_of(project_dir, &name)
            .ok_or_else(|| anyhow!("{name} is not in the project data tree"))?;
        found
            .strip_prefix(project_dir)
            .unwrap_or(&found)
            .to_string_lossy()
            .replace('\\', "/")
    };
    let data = baseline::read_baseline_chunk(project_dir, &name)
        .ok_or_else(|| anyhow!("no baseline for {name}"))?;
    baseline::restore_chunk_at(project_dir, &chunk_rel_path, &name)?;
    let stem = Path::new(chunk_file_name)
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy();
    let sniffed = sniff_asset(&data, &stem);
    let workspace = ProjectWorkspace::new(project_dir);

    let mut processors = get_standard_processors();
    processors.push(Box::new(RawProcessor));

    for processor in &processors {
        match processor.process(&data, &stem, &sniffed, &workspace) {
            Ok(Some((rel_path, mut sync_entry))) => {
                sync_entry.is_modified = false;
                if let Ok(Some(mut cache)) = read_state(project_dir) {
                    // Keep the structural link from the existing entry; the
                    // processor only knows the flat filename.
                    if let Some(old) = cache.entries.get(&rel_path) {
                        sync_entry.chunk_rel_path = old.chunk_rel_path.clone();
                        sync_entry.leaf_path = old.leaf_path.clone();
                    }
                    cache.entries.insert(rel_path, sync_entry);
                    let _ = write_state(project_dir, &cache);
                }
                break;
            }
            Ok(None) => continue,
            Err(e) => {
                eprintln!(
                    "[!] Revert processor error on {} ({}): {:#}",
                    stem, sniffed.kind_name, e
                );
                continue;
            }
        }
    }

    Ok(())
}

pub fn clean_rebuild_project(project_dir: &Path) -> Result<usize> {
    clean_rebuild_project_with_progress(project_dir, None)
}

pub fn clean_rebuild_project_with_progress(
    project_dir: &Path,
    progress: Option<ProgressCallback>,
) -> Result<usize> {
    if !baseline::has_baseline(project_dir) {
        bail!("No baseline archive found in project!");
    }

    if let Some(cb) = progress {
        cb(0.1, "Restoring chunks from pristine baseline...");
    }

    for (name, bytes, leaf) in baseline::baseline_chunks(project_dir) {
        let target = project_dir.join(baseline::leaf_rel_path(&leaf, &name));
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(target, bytes)?;
    }

    sync_assets_to_chunks_with_progress(project_dir, progress)
}
