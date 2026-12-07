//! Identity layer: canonical developer-like names and edit-path migration.
//!
//! Called automatically at the end of `unpack_archive_with_options`, so GUI and
//! CLI produce the same workspace. `baseline.prp` and `data/` are never touched.
use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

use super::baseline::baseline_chunks;
use super::sync::{AssetSyncCache, AssetSyncEntry, read_state, write_state};
use crate::engine::assets::embedded_name_hint;
use crate::engine::assets::parse_typed_container;
use crate::engine::assets::sniffer::{AssetKind, sniff_asset};
use crate::engine::format::read_length_prefixed_string;

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct IdentityMap {
    pub version: u32,
    pub entries: BTreeMap<String, serde_json::Value>,
}

impl IdentityMap {
    pub fn build(project_dir: &Path) -> Result<Self> {
        let chunks = baseline_chunks(project_dir);
        let mut name_by_path: HashMap<String, String> = HashMap::new();
        for (_, bytes, lp) in &chunks {
            if let Some(n) = embedded_name_hint(bytes) {
                name_by_path.insert(lp.clone(), n);
            }
        }
        let mut sibling: HashMap<String, String> = HashMap::new();
        for (lp, n) in &name_by_path {
            let mut p: Vec<&str> = lp.split('/').collect();
            p.pop();
            sibling.entry(p.join("/")).or_insert_with(|| n.clone());
        }

        let mut entries: BTreeMap<String, serde_json::Value> = BTreeMap::new();
        let mut used: HashMap<String, usize> = HashMap::new();
        let mut stats: BTreeMap<String, usize> = BTreeMap::new();

        for (name, bytes, lp) in &chunks {
            let hint = embedded_name_hint(bytes);
            let addr = parse_addr(bytes);
            let sniffed = sniff_asset(bytes, name.trim_end_matches(".bin"));
            let ext = ext_for(sniffed.kind);

            let (canonical, source): (String, &str) = if let Some(ref a) = addr {
                if !a.file_hint.is_empty() {
                    let p = a.file_hint.replace('\\', "/");
                    (format!("{}/{}", clean_cat(&a.category), p), "tag62")
                } else {
                    let label = sanitize(hint.as_deref().unwrap_or("resource"));
                    let p = if a.index.is_empty() {
                        format!(
                            "{}/{}_{}.{}",
                            clean_cat(&a.category),
                            sanitize(&a.group),
                            label,
                            ext
                        )
                    } else {
                        format!(
                            "{}/{}/{}_{}.{}",
                            clean_cat(&a.category),
                            sanitize(&a.group),
                            sanitize(&a.index),
                            label,
                            ext
                        )
                    };
                    (p, "tag20")
                }
            } else if let Some(sib) = sibling.get(&parent_of(lp)) {
                let leaf_id = lp.rsplit('/').next().unwrap_or("0");
                (
                    format!("_fields/{}/field_{}.{}", sanitize(sib), leaf_id, ext),
                    "sibling",
                )
            } else {
                (
                    format!("_structural/{}.{}", name.trim_end_matches(".bin"), ext),
                    "structural",
                )
            };

            let count = used.entry(canonical.clone()).or_default();
            *count += 1;
            let final_path = if *count == 1 {
                canonical.clone()
            } else {
                canonical.replacen(&format!(".{}", ext), &format!("__{}.{}", *count, ext), 1)
            };

            entries.insert(
                final_path.clone(),
                serde_json::json!({
                    "chunk": name,
                    "leaf_path": lp,
                    "key": addr.as_ref().map(|a| a.key.clone()).unwrap_or_default(),
                    "category": addr.as_ref().map(|a| a.category.clone()).unwrap_or_default(),
                    "source": source,
                    "name": hint.unwrap_or_default(),
                    "kind": sniffed.kind_name,
                }),
            );
            *stats.entry(source.to_string()).or_default() += 1;
        }
        let _ = stats;
        Ok(IdentityMap {
            version: 1,
            entries,
        })
    }

    /// Load the identity map written by `unpack`. An empty map is returned for
    /// legacy workspaces that predate `named_map.json`.
    pub fn load(project_dir: &Path) -> Result<Self> {
        let path = project_dir.join("named_map.json");
        if !path.exists() {
            return Ok(Self::default());
        }
        Ok(serde_json::from_slice(&std::fs::read(path)?)?)
    }

    /// Identity hint for a chunk filename.
    pub fn hint_for(&self, chunk: &str) -> Option<crate::engine::assets::sniffer::IdentityHint> {
        self.entries.values().find_map(|entry| {
            if entry.get("chunk")?.as_str()? != chunk {
                return None;
            }
            let str_field = |key: &str| {
                entry
                    .get(key)
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or_default()
                    .to_owned()
            };
            Some(crate::engine::assets::sniffer::IdentityHint {
                category: str_field("category"),
                key: str_field("key"),
                kind: str_field("kind"),
            })
        })
    }

    pub fn save(&self, project_dir: &Path) -> Result<()> {
        std::fs::write(
            project_dir.join("named_map.json"),
            serde_json::to_string_pretty(self)?,
        )?;
        Ok(())
    }

    /// Rename `edit/<kind>/Name_chunk_NNNN.ext` -> `edit/<kind>/Name.ext` in place.
    /// Case-insensitive collisions keep the chunk suffix.
    pub fn migrate_edit_paths(&self, project_dir: &Path) -> Result<(usize, usize)> {
        let cache: AssetSyncCache = read_state(project_dir)?.unwrap_or_default();
        // chunk filename -> clean label from canonical path's final segment
        let mut label: HashMap<String, String> = HashMap::new();
        for v in self.entries.values() {
            let Some(chunk) = v["chunk"].as_str() else {
                continue;
            };
            let name = v["name"].as_str().unwrap_or("");
            let base = if name.is_empty() {
                Path::new(chunk)
                    .file_stem()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string()
            } else {
                name.to_string()
            };
            label.insert(chunk.to_string(), sanitize(&base));
        }

        // case-folded target counts
        let mut folded: HashMap<String, usize> = HashMap::new();
        for key in cache.entries.keys() {
            let p = project_dir.join(key);
            let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("json");
            let folder = p
                .parent()
                .unwrap_or(project_dir)
                .strip_prefix(project_dir)
                .unwrap_or(Path::new(""))
                .to_string_lossy()
                .to_string();
            let chunk = Path::new(&cache.entries[key].chunk_rel_path)
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();
            if let Some(l) = label.get(&chunk) {
                let t = if folder.is_empty() {
                    format!("{l}.{ext}")
                } else {
                    format!("{folder}/{l}.{ext}")
                };
                *folded.entry(t.to_lowercase()).or_default() += 1;
            }
        }

        let mut new_entries: HashMap<String, AssetSyncEntry> = HashMap::new();
        let mut renamed = 0usize;
        let mut kept = 0usize;
        let mut seen: HashSet<String> = HashSet::new();

        for (old_key, entry) in &cache.entries {
            let old_path = project_dir.join(old_key);
            let ext = old_path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("json");
            let folder = old_path
                .parent()
                .unwrap_or(project_dir)
                .strip_prefix(project_dir)
                .unwrap_or(Path::new(""))
                .to_string_lossy()
                .to_string();
            let chunk = Path::new(&entry.chunk_rel_path)
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();

            let target_rel = if let Some(l) = label.get(&chunk) {
                let plain = format!("{}.{}", l, ext);
                let folded_path = if folder.is_empty() {
                    plain.clone()
                } else {
                    format!("{folder}/{plain}")
                };
                let count = folded
                    .get(&folded_path.to_lowercase())
                    .copied()
                    .unwrap_or(1);
                let file = if count > 1 {
                    let stem = old_path.file_stem().unwrap_or_default().to_string_lossy();
                    let suffix = stem.rsplit_once("_chunk_").map(|(_, s)| s).unwrap_or(&stem);
                    format!("{l}_chunk_{suffix}.{ext}")
                } else {
                    plain
                };
                if folder.is_empty() {
                    file
                } else {
                    format!("{folder}/{file}")
                }
            } else {
                old_key.clone()
            };

            let target_path: PathBuf = project_dir.join(&target_rel);
            if target_path != old_path {
                if old_path.exists() && !target_path.exists() {
                    if let Some(parent) = target_path.parent() {
                        std::fs::create_dir_all(parent)?;
                    }
                    std::fs::rename(&old_path, &target_path)?;
                }
                renamed += 1;
            } else {
                kept += 1;
            }
            if !seen.insert(target_rel.to_lowercase()) {
                bail!("duplicate target after migration: {target_rel}");
            }
            new_entries.insert(target_rel, entry.clone());
        }
        write_state(
            project_dir,
            &AssetSyncCache {
                entries: new_entries,
            },
        )?;
        Ok((renamed, kept))
    }
}

fn clean_cat(cat: &str) -> String {
    cat.trim_matches(&['[', ']'][..]).to_string()
}
fn parent_of(lp: &str) -> String {
    let mut p: Vec<&str> = lp.split('/').collect();
    p.pop();
    p.join("/")
}
fn sanitize(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            _ => c,
        })
        .collect::<String>()
        .trim_matches('_')
        .to_string()
}
fn ext_for(kind: AssetKind) -> &'static str {
    match kind {
        AssetKind::Texture => "dds",
        AssetKind::Audio => "wav",
        AssetKind::Material => "json",
        AssetKind::Mesh | AssetKind::Animation => "glb",
        AssetKind::Lua => "lua",
        AssetKind::Generic => "bin",
        AssetKind::UI => "json",
        AssetKind::Object => "json",
        AssetKind::TerrainPalette => "json",
        AssetKind::Collision => "clb",
        AssetKind::Environment => "json",
        AssetKind::M8ldMap => "map",
        AssetKind::UiSprite => "cptx",
        AssetKind::Dta => "dta",
        AssetKind::VoicePackage => "vpk",
        AssetKind::Attachment => "json",
        AssetKind::FaceFx => "json",
        AssetKind::Character => "json",
        AssetKind::Event => "json",
        AssetKind::Xml => "xml",
        AssetKind::Parameter => "json",
        AssetKind::Vfx => "json",
        AssetKind::Font => "ttf",
        AssetKind::Behavior => "json",
        AssetKind::Projectile => "json",
        AssetKind::TypedContainer => "json",
    }
}

/// Identity of one raw record, read from its own fields: the engine key
/// (`[CATEGORY]MESH\5`), its category and a display name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RecordIdentity {
    pub key: String,
    pub category: String,
    pub name: String,
}

/// Reads the identity of one record without writing anything to disk. The
/// same fields the unpack uses to name chunks.
pub fn record_identity(data: &[u8]) -> RecordIdentity {
    match parse_addr(data) {
        Some(addr) => {
            let name = embedded_name_hint(data)
                .or_else(|| {
                    let tail = addr.key.rsplit('\\').next()?.to_string();
                    (!tail.is_empty()).then_some(tail)
                })
                .unwrap_or_default();
            RecordIdentity {
                key: addr.key,
                category: addr.category,
                name,
            }
        }
        None => RecordIdentity {
            name: embedded_name_hint(data).unwrap_or_default(),
            ..Default::default()
        },
    }
}

struct Addr {
    key: String,
    category: String,
    group: String,
    index: String,
    file_hint: String,
}
fn parse_addr(data: &[u8]) -> Option<Addr> {
    let (_, els) = parse_typed_container(data).ok()?;
    let field = |tag: u32| {
        els.iter()
            .find(|(t, _)| *t == tag)
            .and_then(|(_, p)| read_length_prefixed_string(p))
    };
    let key = field(20)?;
    let (category, tail) = if let Some(rest) = key.strip_prefix('[') {
        let end = rest.find(']')?;
        (
            format!("[{}]", &rest[..end]),
            rest[end + 1..].trim_start_matches('\\').to_string(),
        )
    } else {
        ("[MISC]".to_string(), key.clone())
    };
    let parts: Vec<&str> = tail.split('\\').collect();
    Some(Addr {
        key,
        category,
        group: parts.first().map(|s| s.to_string()).unwrap_or_default(),
        index: parts.get(1).map(|s| s.to_string()).unwrap_or_default(),
        file_hint: field(62).unwrap_or_default(),
    })
}

/// Called by unpack: build identity and migrate edit paths automatically.
pub fn finalize_unpack(project_dir: &Path) -> Result<(usize, usize)> {
    let map = IdentityMap::build(project_dir)?;
    map.save(project_dir)?;
    map.migrate_edit_paths(project_dir)
}
