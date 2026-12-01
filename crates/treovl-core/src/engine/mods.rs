//! Skeleton of a mod manager.
//!
//! A mod is a directory with a `manifest.json` and an `overlay/` tree that mirrors
//! the project layout (`data/`, `edit/`, ...). Applying a mod copies the overlay
//! on top of a project; reverting removes the files recorded in the manifest.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModManifest {
    pub id: String,
    pub name: String,
    pub version: String,
    pub author: Option<String>,
    pub description: Option<String>,
    /// Relative paths (inside the project) that this mod touches.
    pub touched_files: Vec<String>,
    /// Other mods this one depends on.
    pub dependencies: Vec<String>,
}

/// A load order profile: an ordered list of mod ids.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ModProfile {
    pub mods: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct ModManager {
    pub mods_dir: PathBuf,
}

impl ModManager {
    pub fn new(mods_dir: PathBuf) -> Self {
        Self { mods_dir }
    }

    /// Lists the mods available in `mods_dir`.
    pub fn list_mods(&self) -> Vec<ModManifest> {
        let mut out = Vec::new();
        if let Ok(entries) = fs::read_dir(&self.mods_dir) {
            for entry in entries.flatten() {
                let manifest_path = entry.path().join("manifest.json");
                if manifest_path.exists()
                    && let Ok(content) = fs::read_to_string(&manifest_path)
                    && let Ok(manifest) = serde_json::from_str::<ModManifest>(&content)
                {
                    out.push(manifest);
                }
            }
        }
        out.sort_by(|a, b| a.name.cmp(&b.name));
        out
    }

    /// Applies a mod by copying its `overlay/` tree onto `project_dir`.
    pub fn apply_mod(&self, project_dir: &Path, mod_id: &str) -> Result<(), String> {
        let mod_dir = self.mods_dir.join(mod_id);
        let manifest_path = mod_dir.join("manifest.json");
        let content =
            fs::read_to_string(&manifest_path).map_err(|e| format!("cannot read manifest: {e}"))?;
        let manifest: ModManifest =
            serde_json::from_str(&content).map_err(|e| format!("bad manifest: {e}"))?;

        let overlay = mod_dir.join("overlay");
        if overlay.exists() {
            copy_dir_recursive(&overlay, project_dir)?;
        }

        // Record the applied mod for later revert.
        let applied = project_dir.join(".applied_mods.json");
        let mut applied_list: Vec<String> = if applied.exists() {
            serde_json::from_str(&fs::read_to_string(&applied).unwrap_or_default())
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        if !applied_list.contains(&manifest.id) {
            applied_list.push(manifest.id);
        }
        let _ = fs::write(
            applied,
            serde_json::to_string_pretty(&applied_list).unwrap_or_default(),
        );

        Ok(())
    }

    /// Packages a mod directory into a zstd-compressed archive.
    pub fn package_mod(&self, mod_dir: &Path, out_path: &Path) -> Result<(), String> {
        let mut blob = Vec::new();
        // manifest
        let manifest_path = mod_dir.join("manifest.json");
        let manifest_bytes = fs::read(&manifest_path).map_err(|e| e.to_string())?;
        write_file_entry(&mut blob, "manifest.json", &manifest_bytes);
        // overlay
        let overlay = mod_dir.join("overlay");
        if overlay.exists() {
            collect_files(&overlay, &overlay, &mut blob)?;
        }
        let compressed = zstd::encode_all(blob.as_slice(), 3).map_err(|e| e.to_string())?;
        if let Some(parent) = out_path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        fs::write(out_path, compressed).map_err(|e| e.to_string())?;
        Ok(())
    }

    /// Installs a zstd-compressed mod archive into `project_dir`.
    pub fn install_mod_package(
        &self,
        project_dir: &Path,
        archive_path: &Path,
    ) -> Result<(), String> {
        let compressed = fs::read(archive_path).map_err(|e| e.to_string())?;
        let blob = zstd::decode_all(compressed.as_slice()).map_err(|e| e.to_string())?;
        let mut cursor = 0usize;
        while cursor < blob.len() {
            let (path, data, next) = read_file_entry(&blob, cursor)?;
            cursor = next;
            let target = project_dir.join(&path);
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            fs::write(target, data).map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    /// Applies a profile by applying its mods in order.
    pub fn apply_profile(&self, project_dir: &Path, profile: &ModProfile) -> Result<(), String> {
        for id in &profile.mods {
            self.apply_mod(project_dir, id)?;
        }
        let profile_path = project_dir.join("mods_profile.json");
        let _ = fs::write(
            profile_path,
            serde_json::to_string_pretty(profile).unwrap_or_default(),
        );
        Ok(())
    }

    /// Loads a profile from disk.
    pub fn load_profile(project_dir: &Path) -> ModProfile {
        let path = project_dir.join("mods_profile.json");
        if let Ok(content) = fs::read_to_string(path) {
            serde_json::from_str(&content).unwrap_or_default()
        } else {
            ModProfile::default()
        }
    }

    /// Reverts a mod by removing the files it touched (best effort).
    pub fn revert_mod(&self, project_dir: &Path, mod_id: &str) -> Result<(), String> {
        let mod_dir = self.mods_dir.join(mod_id);
        let manifest_path = mod_dir.join("manifest.json");
        let content =
            fs::read_to_string(&manifest_path).map_err(|e| format!("cannot read manifest: {e}"))?;
        let manifest: ModManifest =
            serde_json::from_str(&content).map_err(|e| format!("bad manifest: {e}"))?;

        for rel in &manifest.touched_files {
            let target = project_dir.join(rel);
            // Restore the pristine file when available, otherwise remove the
            // file the overlay created.
            let name = std::path::Path::new(rel)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(rel.as_str());
            if let (Some(bytes), Some(parent)) = (
                crate::engine::container::baseline::read_baseline_chunk(project_dir, name),
                target.parent(),
            ) {
                let _ = fs::create_dir_all(parent);
                let _ = fs::write(&target, bytes);
            } else if target.exists() {
                let _ = fs::remove_file(&target);
            }
        }

        let applied = project_dir.join(".applied_mods.json");
        if applied.exists() {
            let mut applied_list: Vec<String> =
                serde_json::from_str(&fs::read_to_string(&applied).unwrap_or_default())
                    .unwrap_or_default();
            applied_list.retain(|id| id != mod_id);
            let _ = fs::write(
                applied,
                serde_json::to_string_pretty(&applied_list).unwrap_or_default(),
            );
        }

        Ok(())
    }
}

fn write_u32(buf: &mut Vec<u8>, v: u32) {
    buf.extend_from_slice(&v.to_le_bytes());
}
fn write_u64(buf: &mut Vec<u8>, v: u64) {
    buf.extend_from_slice(&v.to_le_bytes());
}
fn write_file_entry(buf: &mut Vec<u8>, path: &str, data: &[u8]) {
    write_u32(buf, path.len() as u32);
    buf.extend_from_slice(path.as_bytes());
    write_u64(buf, data.len() as u64);
    buf.extend_from_slice(data);
}
fn collect_files(base: &Path, current: &Path, buf: &mut Vec<u8>) -> Result<(), String> {
    for entry in fs::read_dir(current).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();
        if path.is_dir() {
            collect_files(base, &path, buf)?;
        } else {
            let rel = path.strip_prefix(base).map_err(|e| e.to_string())?;
            let rel_str = rel.to_string_lossy().replace('\\', "/");
            let data = fs::read(&path).map_err(|e| e.to_string())?;
            write_file_entry(buf, &rel_str, &data);
        }
    }
    Ok(())
}
fn read_file_entry(blob: &[u8], cursor: usize) -> Result<(String, Vec<u8>, usize), String> {
    if cursor + 4 > blob.len() {
        return Err("truncated archive".into());
    }
    let path_len = u32::from_le_bytes([
        blob[cursor],
        blob[cursor + 1],
        blob[cursor + 2],
        blob[cursor + 3],
    ]) as usize;
    let mut pos = cursor + 4;
    if pos + path_len > blob.len() {
        return Err("truncated path".into());
    }
    let path = String::from_utf8(blob[pos..pos + path_len].to_vec()).map_err(|e| e.to_string())?;
    pos += path_len;
    if pos + 8 > blob.len() {
        return Err("truncated size".into());
    }
    let data_len = u64::from_le_bytes(
        blob[pos..pos + 8]
            .try_into()
            .map_err(|_| "truncated size".to_string())?,
    ) as usize;
    pos += 8;
    if pos + data_len > blob.len() {
        return Err("truncated data".into());
    }
    let data = blob[pos..pos + data_len].to_vec();
    pos += data_len;
    Ok((path, data, pos))
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<(), String> {
    if !src.exists() {
        return Ok(());
    }
    for entry in fs::read_dir(src).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let src_path = entry.path();
        let dst_path = dst.join(entry.file_name());
        if src_path.is_dir() {
            fs::create_dir_all(&dst_path).map_err(|e| e.to_string())?;
            copy_dir_recursive(&src_path, &dst_path)?;
        } else {
            if let Some(parent) = dst_path.parent() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            fs::copy(&src_path, &dst_path).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    #[test]
    fn list_and_apply_mod() {
        let tmp = TempDir::new().unwrap();
        let mods_dir = tmp.path().join("mods");
        let mod_dir = mods_dir.join("test_mod");
        fs::create_dir_all(mod_dir.join("overlay/data")).unwrap();
        fs::write(
            mod_dir.join("manifest.json"),
            r#"{"id":"test_mod","name":"Test","version":"1.0","touched_files":["data/a.bin"],"dependencies":[]}"#,
        )
        .unwrap();
        fs::write(mod_dir.join("overlay/data/a.bin"), b"hello").unwrap();

        let project_dir = tmp.path().join("project");
        fs::create_dir_all(&project_dir).unwrap();

        let mm = ModManager::new(mods_dir);
        let mods = mm.list_mods();
        assert_eq!(mods.len(), 1);
        assert_eq!(mods[0].id, "test_mod");

        mm.apply_mod(&project_dir, "test_mod").unwrap();
        assert_eq!(fs::read(project_dir.join("data/a.bin")).unwrap(), b"hello");

        mm.revert_mod(&project_dir, "test_mod").unwrap();
        assert!(!project_dir.join("data/a.bin").exists());
    }
}
