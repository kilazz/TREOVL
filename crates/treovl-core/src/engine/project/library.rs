//! Whole-game asset library.
//!
//! A single PRP project only knows its own chunks. OMP instances, however,
//! reference assets from many archives. This module builds a flat, typed index
//! over every unpacked project under `Resources`, plus the root-level fonts,
//! voice packs, quest archives, maps and `System.psp`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::LazyLock;

use anyhow::Result;
use parking_lot::Mutex;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use walkdir::WalkDir;

#[derive(Deserialize)]
struct CharacterHintRule {
    /// Optional marker-name/group substring (already normalized).
    name: Option<String>,
    /// Optional spawner-category substring (already normalized).
    category: Option<String>,
    character: String,
}

#[derive(Deserialize)]
struct CharacterHintData {
    rules: Vec<CharacterHintRule>,
}

static CHARACTER_HINTS: LazyLock<&'static CharacterHintData> = LazyLock::new(|| {
    let embedded = include_str!("../../../assets/character_hints.json");
    let text = treovl_base::data::load_data("character_hints.json", embedded);
    let parsed = serde_json::from_str(&text).or_else(|_| serde_json::from_str(embedded));
    Box::leak(Box::new(
        parsed.expect("embedded character_hints.json must be valid"),
    ))
});

use crate::engine::assets::localization::{LocalizationEntry, parse_localization_workbook};
use crate::engine::assets::parse_typed_container;
use crate::engine::assets::spf::{SpfQuest, parse_spf};
use crate::engine::assets::vpk::{
    VoiceCueMapping, VoicePackageJson, map_cues_to_samples, parse_voice_package,
    parse_voice_sample_records,
};
use crate::engine::assets::world::map::{OmpDependency, TemplateRecord, parse_template_record};
use crate::engine::container::identity::IdentityMap;
use crate::engine::project::characters::CharacterInfo;

use super::normalize_asset_tag;
mod templates;

/// Broad asset class used by the library browser.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LibraryKind {
    Mesh,
    Material,
    Animation,
    Texture,
    Shader,
    Script,
    Vfx,
    Font,
    Voice,
    Localization,
    Quest,
    Level,
    System,
    Other,
}

impl LibraryKind {
    /// Map the free-form `kind` string written into `named_map.json`.
    pub fn from_kind_name(name: &str) -> Self {
        let n = name.to_ascii_lowercase();
        if n.contains("mesh") || n.contains("model") || n.contains("geometry") {
            Self::Mesh
        } else if n.contains("anim") || n.contains("skeleton") || n.contains("bone") {
            Self::Animation
        } else if n.contains("texture") || n.contains("image") || n.contains("dds") {
            Self::Texture
        } else if n.contains("material") {
            Self::Material
        } else if n.contains("shader") || n.contains("pixel") || n.contains("vertex") {
            Self::Shader
        } else if n.contains("script") || n.contains("lua") || n.contains("logic") {
            Self::Script
        } else if n.contains("vfx") || n.contains("particle") || n.contains("effect") {
            Self::Vfx
        } else {
            Self::Other
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Mesh => "Mesh",
            Self::Material => "Material",
            Self::Animation => "Animation",
            Self::Texture => "Texture",
            Self::Shader => "Shader",
            Self::Script => "Script",
            Self::Vfx => "VFX",
            Self::Font => "Font",
            Self::Voice => "Voice",
            Self::Localization => "L10n",
            Self::Quest => "Quest",
            Self::Level => "Level",
            Self::System => "System",
            Self::Other => "Other",
        }
    }

    fn priority(self) -> u8 {
        match self {
            Self::Mesh => 5,
            Self::Material | Self::Animation | Self::Texture | Self::Shader | Self::Vfx => 4,
            Self::Script | Self::Font | Self::Quest | Self::Level | Self::Localization => 3,
            Self::Voice | Self::System => 2,
            Self::Other => 1,
        }
    }
}

/// Where an asset's bytes live.
#[derive(Debug, Clone, Default)]
pub enum AssetBacking {
    /// An unpacked chunk file at `LibraryAsset::chunk_path`.
    #[default]
    File,
    /// A leaf record of a pack archive, read on demand.
    Pack {
        archive_path: PathBuf,
        record: treovl_base::format::PackRecord,
    },
}

/// One indexed asset. `chunk_path` is the file to read for this asset, or a
/// stable virtual path for a record inside a pack (see [`AssetBacking`]).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibraryAsset {
    pub identity: String,
    pub display_name: String,
    pub kind: LibraryKind,
    /// Unpacked archive folder (`Character Dwarf`, `Env Dwarf`, ...).
    pub project: String,
    /// Chunk file name inside the project's `data/` directory.
    pub chunk: String,
    pub chunk_path: PathBuf,
    pub leaf_path: String,
    pub key: String,
    pub category: String,
    pub source: String,
    pub chunk_index: Option<u32>,
    pub chunk_id: Option<u32>,
    /// File or pack record holding the bytes.
    #[serde(skip, default)]
    pub backing: AssetBacking,
}

impl LibraryAsset {
    /// Virtual chunk path of a record inside a pack: unique, and resolvable
    /// back to the asset through [`AssetLibrary::asset_for_path`].
    pub fn pack_chunk_path(
        archive_path: &Path,
        record: &treovl_base::format::PackRecord,
    ) -> PathBuf {
        archive_path.join(record.path_text())
    }
}

/// Every template-derived index of an installation, built in one pass over
/// the asset library. See [`AssetLibrary::build_object_template_catalog`].
#[derive(Debug, Clone, Default)]
pub struct ObjectTemplateCatalog {
    /// `(dependency index or table position, object index)` -> mesh chunk.
    pub meshes: HashMap<(u32, u32), PathBuf>,
    /// Template global id -> resolved mesh chunk of its model link.
    pub global_meshes: HashMap<u32, PathBuf>,
    /// Template global id -> every drawable mesh part of its model.
    pub global_model_parts: HashMap<u32, Vec<PathBuf>>,
    /// `(dependency, object)` -> display name of the template asset.
    pub labels: HashMap<(u32, u32), String>,
    /// `(dependency, object)` -> asset kind name.
    pub kinds: HashMap<(u32, u32), String>,
    /// `(dependency, object)` -> chunk path of the template asset.
    pub asset_paths: HashMap<(u32, u32), PathBuf>,
    /// OBJ wrapper identity (normalized key) -> drawable mesh chunk.
    pub obj_models: HashMap<String, PathBuf>,
    /// OBJ wrapper identity (normalized key) -> every drawable mesh part of
    /// the compound model, in file order.
    pub obj_model_parts: HashMap<String, Vec<PathBuf>>,
    /// OBJ wrapper identity (normalized key) -> material references it binds.
    pub obj_materials: HashMap<String, Vec<String>>,
    /// Normalized model reference -> drawable mesh chunk of the installation.
    pub resolved_models: HashMap<String, PathBuf>,
    /// Normalized model reference -> every drawable mesh part.
    pub resolved_model_parts: HashMap<String, Vec<PathBuf>>,
    /// Template global id -> parsed template fields.
    pub records: HashMap<u32, TemplateRecord>,
    /// Environment influencer template id -> environment preset global id.
    pub environment_influencers: HashMap<u32, u32>,
    /// Environment preset global id -> chunk path.
    pub environment_presets: HashMap<u32, PathBuf>,
}

impl ObjectTemplateCatalog {
    /// Drawable mesh of one model link (default or state), when the
    /// installation carries it. An OBJ wrapper resolves to its inner mesh.
    pub fn mesh_of_model(&self, chunk: &str) -> Option<&PathBuf> {
        self.resolved_models.get(&normalize_asset_tag(chunk))
    }

    /// Every drawable mesh part of one model link: a compound OBJ expands to
    /// all its parts, a plain mesh to itself.
    pub fn mesh_parts_of_model(&self, chunk: &str) -> &[PathBuf] {
        self.resolved_model_parts
            .get(&normalize_asset_tag(chunk))
            .map(Vec::as_slice)
            .unwrap_or_default()
    }
}

/// Typed index built from the whole game installation.
#[derive(Debug, Clone, Default)]
pub struct AssetLibrary {
    pub root: PathBuf,
    pub assets: Vec<LibraryAsset>,
    /// Quest definitions from every discovered `.spf` archive.
    pub quests: Vec<SpfQuest>,
    /// Source archive of each entry in `quests`.
    pub quest_sources: Vec<PathBuf>,
    /// Voice packages: (language, source path, parsed package).
    pub voice_packages: Vec<(String, PathBuf, VoicePackageJson)>,
    /// Inferred cue -> sample mappings, aligned with `voice_packages`.
    pub voice_mappings: Vec<Vec<VoiceCueMapping>>,
    /// Localized lines from all unpacked development workbooks.
    pub localization: Vec<LocalizationEntry>,
    /// Characters discovered across all unpacked projects (parts + rig hints).
    pub characters: Vec<CharacterInfo>,
    by_name: HashMap<String, usize>,
    by_key: HashMap<String, usize>,
    by_chunk: HashMap<u32, usize>,
    /// Exact chunk path -> asset index, for recovering an engine tag from a
    /// chunk file selected by OMP instance id or template reference.
    by_path: HashMap<PathBuf, usize>,
    /// Recently opened pack archives of a pack-backed library.
    pack_cache: Arc<Mutex<PackCache>>,
}

/// Small LRU of open pack archives: a pack is one file of up to ~60 MB and is
/// kept only while assets of it are being read.
#[derive(Debug, Default)]
struct PackCache {
    archives: HashMap<PathBuf, Arc<treovl_base::format::PackArchive>>,
    order: std::collections::VecDeque<PathBuf>,
}

const PACK_CACHE_LIMIT: usize = 8;

fn chunk_numbers(name: &str) -> Option<(u32, u32)> {
    let stem = Path::new(name).file_stem()?.to_string_lossy();
    let rest = stem.strip_prefix("chunk_")?;
    let mut parts = rest.split('_');
    let index = parts.next()?.parse::<u32>().ok()?;
    let hex = parts.next()?.strip_prefix("id0x")?;
    let id = u32::from_str_radix(hex, 16).ok()?;
    Some((index, id))
}

/// Length-prefixed identity strings embedded in a binary chunk
/// (`[CATEGORY]GROUP\INDEX`), in file order, deduplicated.
fn identity_refs(bytes: &[u8]) -> Vec<String> {
    let mut refs: Vec<String> = Vec::new();
    let mut offset = 0usize;
    while offset + 4 <= bytes.len() {
        let len = u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap()) as usize;
        if (3..=256).contains(&len) && offset + 4 + len <= bytes.len() && bytes[offset + 4] == b'['
        {
            let text = &bytes[offset + 4..offset + 4 + len];
            if text.iter().all(|b| (0x20..0x7f).contains(b))
                && let Ok(text) = std::str::from_utf8(text)
                && !refs.iter().any(|seen| seen == text)
            {
                refs.push(text.to_string());
            }
        }
        offset += 1;
    }
    refs
}

/// Extract `[CATEGORY]MESH\N` identity keys embedded in an OBJ template chunk.
fn mesh_identity_keys(bytes: &[u8]) -> Vec<String> {
    let mut keys: Vec<String> = identity_refs(bytes)
        .into_iter()
        .filter(|text| text.contains("]MESH\\"))
        .collect();
    if keys.is_empty() {
        // Legacy tolerant scan for chunks whose strings are not length
        // prefixed the usual way.
        let text = String::from_utf8_lossy(bytes);
        let mut pos = 0;
        while let Some(rel) = text[pos..].find("]MESH\\") {
            let start = pos + rel;
            let Some(begin) = text[..start].rfind('[') else {
                pos = start + 6;
                continue;
            };
            let after = start + 6;
            let digits: String = text[after..]
                .chars()
                .take_while(|c| c.is_ascii_digit())
                .collect();
            if !digits.is_empty() {
                keys.push(format!("{}]MESH\\{}", &text[begin..start], digits));
            }
            pos = after;
        }
    }
    keys
}

impl AssetLibrary {
    /// Folder holding unpacked projects, next to `Resources`.
    pub fn extract_root(game_root: &Path) -> PathBuf {
        game_root.join("Extract")
    }

    /// Scan a caller-supplied folder of unpacked projects directly.
    pub fn scan_unpacked(root: &Path) -> Result<Self> {
        let mut lib = Self {
            root: root.to_path_buf(),
            ..Self::default()
        };
        let mut project_dirs = Vec::new();

        for entry in WalkDir::new(root)
            .max_depth(5)
            .follow_links(false)
            .into_iter()
            .flatten()
        {
            if !entry.file_type().is_file()
                || entry.file_name().to_string_lossy() != "named_map.json"
            {
                continue;
            }
            let project_dir = entry.path().parent().unwrap_or(root);
            let Ok(identity) = IdentityMap::load(project_dir) else {
                continue;
            };
            project_dirs.push(project_dir.to_path_buf());
            let project = project_dir
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            for (name, value) in &identity.entries {
                let string = |key: &str| -> String {
                    value
                        .get(key)
                        .and_then(|v| v.as_str())
                        .unwrap_or_default()
                        .to_string()
                };
                let chunk = string("chunk");
                if chunk.is_empty() {
                    continue;
                }
                let leaf_path = string("leaf_path");
                // Chunks live under their structural leaf path, not directly
                // in `data/`. IdentityMap stores both pieces separately.
                let chunk_path =
                    crate::engine::container::baseline::chunk_path(project_dir, &chunk, &leaf_path);
                let (chunk_index, chunk_id) = chunk_numbers(&chunk)
                    .map(|(i, d)| (Some(i), Some(d)))
                    .unwrap_or((None, None));
                let display_name = {
                    let n = string("name");
                    if n.is_empty() {
                        Path::new(name)
                            .file_stem()
                            .map(|s| s.to_string_lossy().into_owned())
                            .unwrap_or_else(|| name.clone())
                    } else {
                        n
                    }
                };
                lib.insert(LibraryAsset {
                    identity: name.clone(),
                    display_name,
                    kind: LibraryKind::from_kind_name(&string("kind")),
                    project: project.clone(),
                    chunk,
                    chunk_path,
                    leaf_path,
                    key: string("key"),
                    category: string("category"),
                    source: string("source"),
                    chunk_index,
                    chunk_id,
                    backing: AssetBacking::File,
                });
            }

            // Development localization workbooks live beside the chunks.
            let xml_dir = project_dir.join("edit").join("xml");
            if let Ok(files) = std::fs::read_dir(&xml_dir) {
                for file in files.flatten() {
                    let path = file.path();
                    let file_name = path
                        .file_name()
                        .map(|s| s.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    if !file_name.to_ascii_lowercase().contains("language")
                        || path.extension().and_then(|e| e.to_str()) != Some("xml")
                    {
                        continue;
                    }
                    if let Ok(xml) = std::fs::read_to_string(&path)
                        && let Ok(rows) = parse_localization_workbook(&xml, &file_name)
                    {
                        lib.insert(LibraryAsset {
                            identity: format!("l10n/{file_name}"),
                            display_name: file_name.clone(),
                            kind: LibraryKind::Localization,
                            project: project.clone(),
                            chunk: file_name,
                            chunk_path: path,
                            leaf_path: String::new(),
                            key: String::new(),
                            category: String::new(),
                            source: "workbook".into(),
                            chunk_index: None,
                            chunk_id: None,
                            backing: AssetBacking::File,
                        });
                        lib.localization.extend(rows);
                    }
                }
            }
        }

        // Character projects carry the explicit mesh bindings needed to
        // assemble actors spawned by an OMP. Reading thousands of object JSONs
        // is parallelised because it dominates library scan time.
        lib.characters = project_dirs
            .par_iter()
            .filter(|dir| {
                dir.file_name()
                    .and_then(|s| s.to_str())
                    .is_some_and(|name| {
                        let lower = name.to_ascii_lowercase();
                        lower.starts_with("character") || lower.starts_with("cs ")
                    })
            })
            .flat_map(|dir| super::build_character_index(dir).characters)
            .collect();

        if let Ok(files) = std::fs::read_dir(root.join("Fonts")) {
            for file in files.flatten() {
                let path = file.path();
                if path.extension().and_then(|e| e.to_str()) != Some("clb") {
                    continue;
                }
                let name = path
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_default();
                lib.insert(LibraryAsset {
                    identity: format!("fonts/{name}"),
                    display_name: name,
                    kind: LibraryKind::Font,
                    project: "Fonts".into(),
                    chunk: path
                        .file_name()
                        .map(|s| s.to_string_lossy().into_owned())
                        .unwrap_or_default(),
                    chunk_path: path,
                    leaf_path: String::new(),
                    key: String::new(),
                    category: String::new(),
                    source: "root".into(),
                    chunk_index: None,
                    chunk_id: None,
                    backing: AssetBacking::File,
                });
            }
        }

        lib.index_loose_files(root);
        if let Some(parent) = root.parent() {
            let resources = parent.join("Resources");
            if resources.is_dir() {
                lib.index_loose_files(&resources);
            }
        }

        // Maps live next to Resources (game/Maps/...), not inside it.
        if let Some(parent) = root.parent() {
            for entry in WalkDir::new(parent)
                .max_depth(7)
                .follow_links(false)
                .into_iter()
                .flatten()
            {
                if !entry.file_type().is_file()
                    || entry.path().extension().and_then(|e| e.to_str()) != Some("omp")
                {
                    continue;
                }
                let path = entry.path();
                let stem = path
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_default();
                lib.insert(LibraryAsset {
                    identity: format!("levels/{stem}"),
                    display_name: stem,
                    kind: LibraryKind::Level,
                    project: "Maps".into(),
                    chunk: path
                        .file_name()
                        .map(|s| s.to_string_lossy().into_owned())
                        .unwrap_or_default(),
                    chunk_path: path.to_path_buf(),
                    leaf_path: String::new(),
                    key: String::new(),
                    category: String::new(),
                    source: "map".into(),
                    chunk_index: None,
                    chunk_id: None,
                    backing: AssetBacking::File,
                });
            }
        }

        Ok(lib)
    }

    /// Scan the standard `<game>/Extract` folder, filling projects that were
    /// never unpacked straight from their pack archives.
    pub fn scan(game_root: &Path) -> Result<Self> {
        let extract = Self::extract_root(game_root);
        let mut library = Self::scan_unpacked(&extract)?;
        let mut objects: Vec<(String, serde_json::Value)> = Vec::new();
        for pack_path in Self::pack_files(game_root) {
            let stem = pack_path
                .file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
                .unwrap_or_default();
            // An unpacked project is authoritative for its pack.
            if extract.join(&stem).join("named_map.json").is_file() {
                continue;
            }
            library.index_pack(&pack_path, &mut objects);
        }
        if !objects.is_empty() {
            let extra = super::characters::character_index_from_objects(
                objects,
                std::iter::empty(),
                std::iter::empty(),
            );
            library.characters.extend(extra.characters);
        }
        Ok(library)
    }

    /// Indexes the loose files of one folder and of its `Maps` child: quest
    /// archives, voice packs, system shader packages and map files. Shared by
    /// the unpacked and the pack-backed scan so both see the same side files.
    fn index_loose_files(&mut self, root: &Path) {
        let mut dirs = vec![root.to_path_buf()];
        let maps = root.join("Maps");
        if maps.is_dir() {
            dirs.push(maps);
        }
        for dir in dirs {
            let Ok(files) = std::fs::read_dir(dir) else {
                continue;
            };
            for file in files.flatten() {
                let path = file.path();
                let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
                let (kind, display_name) = match ext {
                    "pvp" | "debug-vpk" => {
                        let stem = path
                            .file_stem()
                            .map(|s| s.to_string_lossy().into_owned())
                            .unwrap_or_default();
                        let language = stem
                            .strip_prefix("MinionVoiceData_")
                            .unwrap_or(&stem)
                            .trim_end_matches(".debug")
                            .to_string();
                        if let Ok(bytes) = std::fs::read(&path)
                            && let Ok(package) = parse_voice_package(&bytes)
                        {
                            let mappings = parse_voice_sample_records(&bytes)
                                .map(|records| map_cues_to_samples(&package, &records))
                                .unwrap_or_default();
                            self.voice_mappings.push(mappings);
                            self.voice_packages
                                .push((language.clone(), path.clone(), package));
                        }
                        (LibraryKind::Voice, language)
                    }
                    "spf" => {
                        if let Ok(bytes) = std::fs::read(&path)
                            && let Ok(archive) = parse_spf(&bytes)
                        {
                            for quest in archive.quests {
                                self.quest_sources.push(path.clone());
                                self.quests.push(quest);
                            }
                        }
                        (LibraryKind::Quest, "Quests".to_string())
                    }
                    "omp" => {
                        let stem = path
                            .file_stem()
                            .map(|s| s.to_string_lossy().into_owned())
                            .unwrap_or_default();
                        (LibraryKind::Level, stem)
                    }
                    "psp" => (LibraryKind::System, "System".to_string()),
                    _ => continue,
                };
                let name = path
                    .file_name()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_default();
                self.insert(LibraryAsset {
                    identity: format!("{}/{}", kind.label().to_ascii_lowercase(), display_name),
                    display_name,
                    kind,
                    project: "Resources".into(),
                    chunk: name,
                    chunk_path: path,
                    leaf_path: String::new(),
                    key: String::new(),
                    category: String::new(),
                    source: "root".into(),
                    chunk_index: None,
                    chunk_id: None,
                    backing: AssetBacking::File,
                });
            }
        }
    }

    /// Index the game's pack archives (`<game>/Resources/*.prp` and the
    /// Expansion packs) without unpacking anything to disk.
    ///
    /// This is the TowerHeart way of reading an installation: records are
    /// named from their own identity fields and bytes are read from the pack
    /// on demand. Smart-asset metadata that only exists in an unpacked
    /// workspace (edit/ JSON, named_map.json) is not available in this mode.
    pub fn scan_packs(game_root: &Path) -> Result<Self> {
        let mut library = Self {
            root: game_root.to_path_buf(),
            ..Self::default()
        };
        let packs = Self::pack_files(game_root);
        // Object chunks are the binary source of the character index.
        let mut objects: Vec<(String, serde_json::Value)> = Vec::new();
        for pack_path in &packs {
            library.index_pack(pack_path, &mut objects);
        }
        // Loose side files (the quest archive, voice packs, System.psp) are
        // not inside any pack.
        library.index_loose_files(&game_root.join("Resources"));
        library.characters = super::characters::character_index_from_objects(
            objects,
            std::iter::empty(),
            std::iter::empty(),
        )
        .characters;
        Ok(library)
    }

    /// Every pack archive of an installation: `Resources/*` plus the
    /// Expansion packs, sorted and deduplicated.
    pub(crate) fn pack_files(game_root: &Path) -> Vec<PathBuf> {
        let mut packs: Vec<PathBuf> = Vec::new();
        let resources = game_root.join("Resources");
        if resources.is_dir()
            && let Ok(entries) = std::fs::read_dir(&resources)
        {
            for entry in entries.flatten() {
                let path = entry.path();
                if matches!(
                    path.extension().and_then(|ext| ext.to_str()),
                    Some("prp") | Some("rpk") | Some("psp")
                ) {
                    packs.push(path);
                }
            }
        }
        // Expansion packs ship under <game>/Expansion/<pack>/Resources.
        let expansion = game_root.join("Expansion");
        if expansion.is_dir() {
            for entry in walkdir::WalkDir::new(&expansion)
                .max_depth(4)
                .into_iter()
                .flatten()
            {
                let path = entry.path();
                if path.is_file()
                    && matches!(
                        path.extension().and_then(|ext| ext.to_str()),
                        Some("prp") | Some("rpk")
                    )
                    && path
                        .parent()
                        .and_then(|parent| parent.file_name())
                        .is_some_and(|name| name == "Resources")
                {
                    packs.push(path.to_path_buf());
                }
            }
        }
        packs.sort();
        packs.dedup();
        packs
    }

    /// Indexes every record of one pack archive; object chunks are also
    /// parsed into `objects` for the character index.
    fn index_pack(&mut self, pack_path: &Path, objects: &mut Vec<(String, serde_json::Value)>) {
        let Ok(archive) = treovl_base::format::PackArchive::open(pack_path) else {
            return;
        };
        let project = pack_path
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_default();
        for record in archive.records() {
            let bytes = archive.read(record);
            let identity = crate::engine::container::identity::record_identity(bytes);
            let sniffed = crate::engine::assets::sniffer::sniff_asset(bytes, &identity.name);
            let kind = LibraryKind::from_kind_name(sniffed.kind_name);
            let display_name = if identity.name.is_empty() {
                identity.category.clone()
            } else {
                identity.name.clone()
            };
            let chunk_path = LibraryAsset::pack_chunk_path(pack_path, record);
            if sniffed.kind == crate::engine::assets::sniffer::AssetKind::Object
                && let Ok(text) =
                    crate::engine::assets::object::export::export_object_to_json(bytes)
                && let Ok(value) = serde_json::from_str(&text)
            {
                objects.push((chunk_path.display().to_string(), value));
            }
            self.insert(LibraryAsset {
                identity: identity.key.clone(),
                display_name,
                kind,
                project: project.clone(),
                chunk: record.path_text(),
                chunk_path,
                leaf_path: record.path_text(),
                key: identity.key,
                category: identity.category,
                source: "pack".into(),
                chunk_index: None,
                chunk_id: Some(record.id()),
                backing: AssetBacking::Pack {
                    archive_path: pack_path.to_path_buf(),
                    record: record.clone(),
                },
            });
        }
    }

    fn insert(&mut self, asset: LibraryAsset) {
        let kind = asset.kind;
        let name_key = normalize_asset_tag(&asset.display_name);
        let leaf_key = normalize_asset_tag(
            Path::new(&asset.identity)
                .file_stem()
                .map(|s| s.to_string_lossy())
                .unwrap_or_default()
                .as_ref(),
        );
        for key in [name_key, leaf_key] {
            if key.is_empty() {
                continue;
            }
            let replace = self
                .by_name
                .get(&key)
                .and_then(|i| self.assets.get(*i))
                .is_some_and(|existing| kind.priority() > existing.kind.priority());
            if !self.by_name.contains_key(&key) || replace {
                self.by_name.insert(key, self.assets.len());
            }
        }
        let identity_key = normalize_asset_tag(&asset.key);
        if !identity_key.is_empty() {
            self.by_key.insert(identity_key, self.assets.len());
        }
        for id in [asset.chunk_index, asset.chunk_id].into_iter().flatten() {
            let replace = self
                .by_chunk
                .get(&id)
                .and_then(|i| self.assets.get(*i))
                .is_some_and(|existing| kind.priority() > existing.kind.priority());
            if !self.by_chunk.contains_key(&id) || replace {
                self.by_chunk.insert(id, self.assets.len());
            }
        }
        self.by_path
            .insert(asset.chunk_path.clone(), self.assets.len());
        self.assets.push(asset);
    }

    /// Find the indexed asset for an exact chunk path. The engine tag stored
    /// in `key` is what material bindings are indexed by.
    /// Look up an asset by raw chunk index/id, for diagnostics of OMP fields
    /// 22/23. Ambiguous across archives; prefer `resolve` for real references.
    pub fn asset_for_chunk_id(&self, id: u32) -> Option<&LibraryAsset> {
        self.by_chunk.get(&id).and_then(|i| self.assets.get(*i))
    }

    pub fn asset_for_path(&self, path: &Path) -> Option<&LibraryAsset> {
        self.by_path.get(path).and_then(|i| self.assets.get(*i))
    }

    /// Opens (or reuses) a pack archive of a pack-backed library.
    fn open_pack(&self, path: &Path) -> Option<Arc<treovl_base::format::PackArchive>> {
        let mut cache = self.pack_cache.lock();
        if let Some(archive) = cache.archives.get(path) {
            return Some(archive.clone());
        }
        let archive = Arc::new(treovl_base::format::PackArchive::open(path).ok()?);
        while cache.order.len() >= PACK_CACHE_LIMIT {
            let Some(oldest) = cache.order.pop_front() else {
                break;
            };
            cache.archives.remove(&oldest);
        }
        cache.order.push_back(path.to_path_buf());
        cache.archives.insert(path.to_path_buf(), archive.clone());
        Some(archive)
    }

    /// Bytes of one asset: from its chunk file or from its pack record.
    pub fn read_asset(&self, asset: &LibraryAsset) -> Option<Vec<u8>> {
        match &asset.backing {
            AssetBacking::File => std::fs::read(&asset.chunk_path).ok(),
            AssetBacking::Pack {
                archive_path,
                record,
            } => {
                let archive = self.open_pack(archive_path)?;
                Some(archive.read(record).to_vec())
            }
        }
    }

    /// Bytes at a chunk path: an indexed asset (file or pack record) or a
    /// plain file outside the library.
    pub fn read_path(&self, path: &Path) -> Option<Vec<u8>> {
        match self.asset_for_path(path) {
            Some(asset) => self.read_asset(asset),
            None => std::fs::read(path).ok(),
        }
    }

    /// Resolve a mesh reference by name or by the chunk ids decoded from OMP.
    pub fn resolve(&self, name: &str, ids: Option<[u32; 3]>) -> Option<&LibraryAsset> {
        // A named reference is authoritative: raw OMP ids are global chunk
        // indices and collide across every unpacked archive.
        let key = normalize_asset_tag(name);
        if let Some(asset) = self.by_name.get(&key).and_then(|i| self.assets.get(*i)) {
            return Some(asset);
        }
        if let Some(ids) = ids {
            for id in ids {
                // Zero is a marker/template slot in OMP id triples and maps to
                // an arbitrary chunk_0000 in the library; never use it alone.
                if id == 0 {
                    continue;
                }
                if let Some(asset) = self.by_chunk.get(&id).and_then(|i| self.assets.get(*i)) {
                    return Some(asset);
                }
            }
        }
        None
    }

    /// Pick the character that should be spawned for an OMP actor marker.
    ///
    /// Spawner instances carry their group name (`Female_01`, `Sheep`,
    /// `Melee01`) and a coarse category rather than a mesh id. Exact character
    /// ids win; otherwise a small category hint table maps the marker to the
    /// closest authored character with mesh parts.
    pub fn resolve_character(
        &self,
        name: &str,
        category: &str,
        group_name: Option<&str>,
    ) -> Option<&CharacterInfo> {
        if let Some(index) = self
            .characters
            .iter()
            .position(|character| character.matches(name))
            && !self.characters[index].mesh_parts.is_empty()
        {
            return Some(&self.characters[index]);
        }
        let name_key = normalize_asset_tag(name);
        let category_key = normalize_asset_tag(category);
        let group_key = group_name.map(normalize_asset_tag).unwrap_or_default();
        let search_key = format!("{name_key}{group_key}");
        let mut hint = "";
        for rule in &CHARACTER_HINTS.rules {
            let by_name = rule
                .name
                .as_deref()
                .is_some_and(|needle| search_key.contains(&normalize_asset_tag(needle)));
            let by_category = rule
                .category
                .as_deref()
                .is_some_and(|needle| category_key.contains(&normalize_asset_tag(needle)));
            if by_name || by_category {
                hint = rule.character.as_str();
                break;
            }
        }
        if hint.is_empty() {
            return None;
        }
        // The shipped base is `Fallen_kinight` (sic); normalize both sides so
        // the hint still finds it. No hardcoded character list in Rust.
        let hint = normalize_asset_tag(hint);
        let eligible = || {
            self.characters
                .iter()
                .filter(|character| !character.mesh_parts.is_empty())
        };
        eligible()
            .find(|character| normalize_asset_tag(&character.name) == hint)
            .or_else(|| {
                eligible().find(|character| normalize_asset_tag(&character.name).contains(&hint))
            })
    }

    /// Resolve an engine identity key such as `[MINION_MASTER]ANIM\1`.
    pub fn resolve_identity(&self, key: &str) -> Option<&LibraryAsset> {
        self.by_key
            .get(&normalize_asset_tag(key))
            .and_then(|index| self.assets.get(*index))
    }

    /// Assets of one class, in scan order.
    pub fn of_kind(&self, kind: LibraryKind) -> impl Iterator<Item = &LibraryAsset> {
        self.assets.iter().filter(move |a| a.kind == kind)
    }
}

#[cfg(test)]
mod tests;
