//! The pristine baseline of a project is the source archive itself.
//!
//! Leaf bytes are recovered from `baseline.prp` (or `baseline.omp`) by the same
//! traversal order that produced the `chunk_NNNN_*` filenames. There is no
//! second copy of every chunk on disk.

use anyhow::Result;
use std::fs;
use std::path::{Path, PathBuf};

use super::footer::{FOOTER_SIZE, check_footer};
use super::header::HEADER_SIZE;
use super::node::collect_leaves;

pub const BASELINE_FILE: &str = "baseline.prp";
pub const BASELINE_OMP_FILE: &str = "baseline.omp";

fn archive_path(project_dir: &Path) -> Option<PathBuf> {
    for name in [BASELINE_FILE, BASELINE_OMP_FILE] {
        let path = project_dir.join(name);
        if path.is_file() {
            return Some(path);
        }
    }
    None
}

fn payload_of(data: &[u8]) -> Vec<u8> {
    if data.starts_with(b"OMP") {
        return crate::engine::assets::world::map::parse_omp_package(data)
            .map(|p| p.raw_payload)
            .unwrap_or_default();
    }
    let end = if check_footer(data).is_some() {
        data.len().saturating_sub(FOOTER_SIZE)
    } else {
        data.len()
    };
    if end > HEADER_SIZE {
        data[HEADER_SIZE..end].to_vec()
    } else {
        Vec::new()
    }
}

/// `chunk_NNNN_id0xXX.bin` -> zero-based leaf index `NNNN - 1`.
fn chunk_index(file_name: &str) -> Option<usize> {
    let n = file_name.strip_prefix("chunk_")?.split('_').next()?;
    n.parse::<usize>().ok()?.checked_sub(1)
}

/// Stores the source archive as the single pristine baseline of a project.
pub fn store_baseline(archive_path: &Path, output_dir: &Path) -> Result<()> {
    let data = fs::read(archive_path)?;
    let name = if data.starts_with(b"OMP") {
        BASELINE_OMP_FILE
    } else {
        BASELINE_FILE
    };
    fs::write(output_dir.join(name), data)?;
    Ok(())
}

/// Reads the pristine bytes of one chunk.
pub fn read_baseline_chunk(project_dir: &Path, chunk_file_name: &str) -> Option<Vec<u8>> {
    let index = chunk_index(chunk_file_name)?;
    let archive = archive_path(project_dir)?;
    let data = fs::read(archive).ok()?;
    let payload = payload_of(&data);
    let leaves = collect_leaves(&payload);
    leaves.get(index).map(|(_, _, bytes)| bytes.to_vec())
}

/// Structural path (`0/26/32`) of a leaf in the archive tree.
pub fn leaf_path_of(project_dir: &Path, chunk_file_name: &str) -> Option<String> {
    let index = chunk_index(chunk_file_name)?;
    let archive = archive_path(project_dir)?;
    let data = fs::read(archive).ok()?;
    let payload = payload_of(&data);
    collect_leaves(&payload)
        .get(index)
        .map(|(_, path, _)| path.clone())
}

/// All baseline chunks as `(filename, bytes, leaf path)`. Used by the exporter.
pub fn baseline_chunks(project_dir: &Path) -> Vec<(String, Vec<u8>, String)> {
    let Some(path) = archive_path(project_dir) else {
        return Vec::new();
    };
    let Ok(data) = fs::read(path) else {
        return Vec::new();
    };
    let payload = payload_of(&data);
    collect_leaves(&payload)
        .into_iter()
        .enumerate()
        .map(|(i, (id, path, bytes))| {
            (
                format!("chunk_{:04}_id0x{:X}.bin", i + 1, id),
                bytes.to_vec(),
                path,
            )
        })
        .collect()
}

/// True when a project has a pristine baseline.
pub fn has_baseline(project_dir: &Path) -> bool {
    archive_path(project_dir).is_some()
}

/// Relative path of a leaf under `data/`, mirroring the archive tree.
pub fn leaf_rel_path(leaf_path: &str, chunk_file_name: &str) -> String {
    format!("data/{leaf_path}/{chunk_file_name}")
}

/// Absolute path of a chunk described by `named_map.json`.
///
/// `named_map.json` stores the chunk filename and its structural leaf path as
/// two separate fields. Every consumer must use this helper instead of
/// joining `data/` with the filename directly, otherwise the chunk is missing.
pub fn chunk_path(project_dir: &Path, chunk_file_name: &str, leaf_path: &str) -> PathBuf {
    if leaf_path.is_empty() {
        project_dir.join("data").join(chunk_file_name)
    } else {
        project_dir.join(leaf_rel_path(leaf_path, chunk_file_name))
    }
}

/// All leaf files under `data/`, recursively. The directory tree mirrors the
/// archive tree, so the old flat `read_dir("data")` scans no longer apply.
pub fn data_chunk_files(project_dir: &Path) -> Vec<PathBuf> {
    let root = project_dir.join("data");
    if !root.is_dir() {
        return Vec::new();
    }
    walkdir::WalkDir::new(root)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file() && e.path().extension().is_some_and(|x| x == "bin"))
        .map(|e| e.into_path())
        .collect()
}

/// Finds the on-disk file of a leaf by its `chunk_NNNN_*` filename.
pub fn data_path_of(project_dir: &Path, chunk_file_name: &str) -> Option<PathBuf> {
    data_chunk_files(project_dir)
        .into_iter()
        .find(|p| p.file_name().and_then(|n| n.to_str()) == Some(chunk_file_name))
}

/// Restores a working chunk from the pristine baseline to its nested path.
pub fn restore_chunk_at(
    project_dir: &Path,
    chunk_rel_path: &str,
    chunk_file_name: &str,
) -> Result<()> {
    let bytes = read_baseline_chunk(project_dir, chunk_file_name)
        .ok_or_else(|| anyhow::anyhow!("no baseline for {chunk_file_name}"))?;
    let target = project_dir.join(chunk_rel_path);
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(target, bytes)?;
    Ok(())
}
