//! Completeness check of an unpacked `Extract` tree against the game's packs.
//!
//! The asset library can read either source, but an unpacked folder may
//! silently miss records (a skipped archive, an interrupted unpack, a record
//! the writer dropped). This module compares, pack by pack, the leaf records of
//! the archives with the chunk files on disk, using the layout the unpacker
//! writes: `data/0/<entry path>/chunk_NNNN_id0x<ID>.bin`.

use std::collections::BTreeSet;
use std::path::Path;

use anyhow::Result;

use super::library::AssetLibrary;
use crate::engine::format::PackArchive;

/// How many example entries a report keeps.
const SAMPLES: usize = 100;

/// One differing record: a pack record without a file, or a file without a
/// pack record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtractDiffEntry {
    /// Pack (project) the record belongs to.
    pub pack: String,
    /// Container path inside the pack, `26/531`.
    pub path: String,
    /// Entry id in the parent container.
    pub id: u32,
}

impl std::fmt::Display for ExtractDiffEntry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}/id0x{:X}", self.pack, self.path, self.id)
    }
}

/// Result of comparing `Extract` with the shipped packs.
#[derive(Debug, Clone, Default)]
pub struct ExtractReport {
    /// Packs that have an `Extract` project folder and were compared.
    pub packs_checked: usize,
    /// Packs with no `Extract` project at all.
    pub packs_absent: Vec<String>,
    /// Leaf records over all compared packs.
    pub pack_records: usize,
    /// Chunk files over all compared projects.
    pub extract_files: usize,
    /// Records of a pack with no file in `Extract`.
    pub missing: usize,
    /// Files in `Extract` whose pack record does not exist.
    pub extra: usize,
    pub missing_samples: Vec<ExtractDiffEntry>,
    pub extra_samples: Vec<ExtractDiffEntry>,
}

impl ExtractReport {
    /// True when every pack record has its file and nothing extra is there.
    pub fn is_complete(&self) -> bool {
        self.missing == 0 && self.extra == 0 && self.packs_absent.is_empty()
    }
}

/// Compares `<game>/Extract` with the pack archives of the installation.
pub fn verify_extract(game_root: &Path) -> Result<ExtractReport> {
    let extract = game_root.join("Extract");
    let mut report = ExtractReport::default();
    for pack_path in AssetLibrary::pack_files(game_root) {
        let pack = pack_path
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_default();
        let project = extract.join(&pack);
        if !project.is_dir() {
            report.packs_absent.push(pack);
            continue;
        }
        let Ok(archive) = PackArchive::open(&pack_path) else {
            continue;
        };
        report.packs_checked += 1;
        let mut files: BTreeSet<(String, u32)> = BTreeSet::new();
        let data = project.join("data");
        collect_chunk_files(&data, &data, &mut files);
        let records: BTreeSet<(String, u32)> = archive
            .records()
            .iter()
            .map(|record| (record.path_text(), record.id()))
            .collect();
        report.pack_records += records.len();
        report.extract_files += files.len();
        for (path, id) in records.difference(&files) {
            report.missing += 1;
            if report.missing_samples.len() < SAMPLES {
                report.missing_samples.push(ExtractDiffEntry {
                    pack: pack.clone(),
                    path: path.clone(),
                    id: *id,
                });
            }
        }
        for (path, id) in files.difference(&records) {
            report.extra += 1;
            if report.extra_samples.len() < SAMPLES {
                report.extra_samples.push(ExtractDiffEntry {
                    pack: pack.clone(),
                    path: path.clone(),
                    id: *id,
                });
            }
        }
    }
    Ok(report)
}

/// Collects `(container path, entry id)` of every chunk file under `dir`.
/// The leading root entry `0` of the stored path is dropped, matching
/// [`PackArchive`] record paths.
fn collect_chunk_files(base: &Path, dir: &Path, out: &mut BTreeSet<(String, u32)>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_chunk_files(base, &path, out);
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.ends_with(".bin") {
            continue;
        }
        let Some((_, id_text)) = name.rsplit_once("id0x") else {
            continue;
        };
        let Ok(id) = u32::from_str_radix(id_text.trim_end_matches(".bin"), 16) else {
            continue;
        };
        let relative = path
            .parent()
            .and_then(|parent| parent.strip_prefix(base).ok())
            .map(|parent| parent.to_string_lossy().replace('\\', "/"))
            .unwrap_or_default();
        let relative = relative
            .strip_prefix("0/")
            .or_else(|| (relative == "0").then_some(""))
            .unwrap_or(&relative)
            .to_string();
        out.insert((relative, id));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chunk_keys_match_the_pack_layout() {
        let root =
            std::env::temp_dir().join(format!("treovl_extract_check_{}", std::process::id()));
        let dir = root.join("data/0/26/531");
        let _ = std::fs::create_dir_all(&dir);
        std::fs::write(dir.join("chunk_0548_id0x213.bin"), b"x").expect("write");
        std::fs::write(dir.join("notes.txt"), b"x").expect("write");
        let mut keys = BTreeSet::new();
        collect_chunk_files(&root.join("data"), &root.join("data"), &mut keys);
        assert_eq!(keys, BTreeSet::from([("26/531".to_string(), 0x213)]));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn report_completeness() {
        let mut report = ExtractReport::default();
        assert!(report.is_complete());
        report.missing = 1;
        assert!(!report.is_complete());
    }
}
