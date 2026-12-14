//! Mod-folder recipes: capture a byte patch and replay it on another install.
//!
//! A recipe is deliberately simple: the relative file path, the original size
//! and its first/last 16 bytes, plus byte-range patches. Applying it never
//! writes into the game root — the result goes to a separate output folder.

use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Patch {
    pub offset: usize,
    pub hex: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Recipe {
    pub version: u32,
    pub file: String,
    pub size: usize,
    pub head: String,
    pub tail: String,
    pub patches: Vec<Patch>,
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02X}")).collect()
}

fn edges(bytes: &[u8]) -> (String, String) {
    let n = bytes.len().min(16);
    (hex(&bytes[..n]), hex(&bytes[bytes.len() - n..]))
}

/// Build a recipe from the original bytes and the edited bytes. Equal bytes
/// are not stored; adjacent differences are merged into one patch.
pub fn capture(original: &[u8], edited: &[u8], file: &str) -> Result<Recipe> {
    if original.len() != edited.len() {
        bail!("recipes only support same-size edits; use structural commands separately");
    }
    let (head, tail) = edges(original);
    let mut patches = Vec::new();
    let mut start: Option<usize> = None;
    for (index, (before, after)) in original.iter().zip(edited).enumerate() {
        if before != after {
            if start.is_none() {
                start = Some(index);
            }
        } else if let Some(from) = start.take() {
            patches.push(Patch {
                offset: from,
                hex: hex(&edited[from..index]),
            });
        }
    }
    if let Some(from) = start {
        patches.push(Patch {
            offset: from,
            hex: hex(&edited[from..]),
        });
    }
    Ok(Recipe {
        version: 1,
        file: file.replace('\\', "/"),
        size: original.len(),
        head,
        tail,
        patches,
    })
}

/// Replay a recipe against the original file. The baseline is checked before
/// any patch is applied.
pub fn apply(original: &[u8], recipe: &Recipe) -> Result<Vec<u8>> {
    if recipe.version != 1 {
        bail!("unsupported recipe version {}", recipe.version);
    }
    if original.len() != recipe.size {
        bail!(
            "file size {} does not match recipe size {}",
            original.len(),
            recipe.size
        );
    }
    let (head, tail) = edges(original);
    if head != recipe.head || tail != recipe.tail {
        bail!("file head/tail does not match the recipe baseline");
    }
    let mut out = original.to_vec();
    for patch in &recipe.patches {
        let bytes = hex_decode(&patch.hex)?;
        let end = patch
            .offset
            .checked_add(bytes.len())
            .ok_or_else(|| anyhow::anyhow!("patch offset overflows: {}", patch.offset))?;
        if end > out.len() {
            bail!("patch at {} runs past the file", patch.offset);
        }
        out[patch.offset..end].copy_from_slice(&bytes);
    }
    Ok(out)
}

fn hex_decode(text: &str) -> Result<Vec<u8>> {
    if !text.len().is_multiple_of(2) {
        bail!("odd-length hex patch");
    }
    (0..text.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(&text[at..at + 2], 16).map_err(Into::into))
        .collect()
}

pub fn overlaps(path: &Path, root: &Path) -> bool {
    let a = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    let b = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    a.starts_with(&b) || b.starts_with(&a)
}

pub fn write_recipe(mod_folder: &Path, edited: &[u8], recipe: &Recipe) -> Result<()> {
    if overlaps(mod_folder, &std::env::current_dir().unwrap_or_default()) {
        bail!("mod folder must not overlap the current directory");
    }
    let target = mod_folder.join(&recipe.file);
    std::fs::create_dir_all(
        target
            .parent()
            .ok_or_else(|| anyhow::anyhow!("bad recipe path"))?,
    )?;
    std::fs::write(&target, edited)?;
    let text = serde_json::to_string_pretty(recipe)?;
    std::fs::write(format!("{}.recipe.json", target.display()), text)?;
    Ok(())
}

pub fn read_recipe(path: &Path) -> Result<Recipe> {
    let text = std::fs::read_to_string(path)?;
    Ok(serde_json::from_str(&text)?)
}

pub fn source_path(game_root: &Path, file: &str) -> PathBuf {
    let relative = Path::new(file);
    if relative.is_absolute() || relative.components().any(|c| c.as_os_str() == "..") {
        return PathBuf::new();
    }
    game_root.join(relative)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capture_and_apply_roundtrip() {
        let original = vec![0u8, 1, 2, 3, 4, 5, 6, 7];
        let mut edited = original.clone();
        edited[2] = 0xAB;
        edited[3] = 0xCD;
        let recipe = capture(&original, &edited, "Resources/test.prp").unwrap();
        assert_eq!(recipe.patches.len(), 1);
        assert_eq!(apply(&original, &recipe).unwrap(), edited);
    }

    #[test]
    fn refuses_a_changed_baseline() {
        let original = vec![1u8, 2, 3, 4, 5, 6, 7, 8];
        let edited = vec![9u8, 2, 3, 4, 5, 6, 7, 8];
        let recipe = capture(&original, &edited, "Maps/test.omp").unwrap();
        let mut other = original.clone();
        other[7] = 0;
        assert!(apply(&other, &recipe).is_err());
    }

    #[test]
    fn rejects_an_overflowing_patch_offset() {
        let original = vec![1u8, 2, 3, 4];
        let (head, tail) = edges(&original);
        let recipe = Recipe {
            version: 1,
            file: "test.bin".into(),
            size: original.len(),
            head,
            tail,
            patches: vec![Patch {
                offset: usize::MAX,
                hex: "AA".into(),
            }],
        };
        assert!(apply(&original, &recipe).is_err());
    }

    #[test]
    fn rejects_paths_outside_the_game_root() {
        assert!(
            source_path(Path::new("C:/game"), "../evil")
                .as_os_str()
                .is_empty()
        );
    }
}
