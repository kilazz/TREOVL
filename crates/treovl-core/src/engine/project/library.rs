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

    /// Index every object template of the whole installation by its global id.
    ///
    /// A template record has flag byte 2 == 70 (`0x0046xxxx` type ids) and a
    /// u32 global id in field 22: `(creator pack id << 22) | index`. This is
    /// the same index TowerHeart builds from all packs; it resolves markers
    /// whose creator pack differs from the OMP dependency slot.
    pub fn build_global_template_index(&self) -> HashMap<u32, PathBuf> {
        self.build_object_template_catalog(&[]).global_meshes
    }

    /// Everything an OMP marker can reach through its field-11 template id,
    /// built in a single pass over the library:
    ///
    /// * `meshes`, `labels`, `kinds`, `asset_paths`: the template asset keyed
    ///   by `(dependency index, object index)` (both the OMP dependency index
    ///   and the table position are accepted);
    /// * `global_meshes`: the same mesh keyed by the template global id;
    /// * `records`: the template fields (model links, scales, states) by
    ///   global id.
    ///
    /// One pass reads every asset file once instead of once per index.
    pub fn build_object_template_catalog(
        &self,
        dependencies: &[OmpDependency],
    ) -> ObjectTemplateCatalog {
        let projects: HashMap<String, Vec<u32>> = dependencies
            .iter()
            .enumerate()
            .filter_map(|(pos, dep)| {
                Path::new(&dep.rpk_filename).file_stem().map(|stem| {
                    (
                        stem.to_string_lossy().into_owned(),
                        vec![dep.index, pos as u32],
                    )
                })
            })
            .collect();
        let mut catalog = ObjectTemplateCatalog::default();
        // Some field-11 references point straight at a MESH entry instead of
        // going through an OBJ asset (e.g. dep 61 object 40 = MESH\40). Seed
        // those first; OBJ-derived identities below take precedence.
        for asset in &self.assets {
            if asset.kind != LibraryKind::Mesh {
                continue;
            }
            let Some(deps) = projects.get(&asset.project) else {
                continue;
            };
            let Some((_, mesh_id)) = asset.key.rsplit_once("MESH\\") else {
                continue;
            };
            let Ok(mesh_id) = mesh_id.parse::<u32>() else {
                continue;
            };
            for dep in deps {
                catalog
                    .meshes
                    .entry((*dep, mesh_id))
                    .or_insert_with(|| asset.chunk_path.clone());
            }
        }
        for asset in &self.assets {
            let Some(bytes) = self.read_asset(asset) else {
                continue;
            };
            if let Ok((type_id, fields)) = parse_typed_container(&bytes) {
                match type_id {
                    // environment preset: the global id names it
                    0x0400_0083 => {
                        if let Some(id) = fields
                            .iter()
                            .find(|(id, _)| *id == 22)
                            .and_then(|(_, data)| data.get(0..4))
                            .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
                            .filter(|id| *id != 0 && *id != u32::MAX)
                        {
                            catalog
                                .environment_presets
                                .entry(id)
                                .or_insert_with(|| asset.chunk_path.clone());
                        }
                    }
                    // environment influencer: template id 22, preset id in
                    // the link 50 -> { 19 -> id }
                    0x0046_2103 => {
                        let template_id = fields
                            .iter()
                            .find(|(id, _)| *id == 22)
                            .and_then(|(_, data)| data.get(0..4))
                            .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
                            .unwrap_or(0);
                        let environment_id = fields
                            .iter()
                            .find(|(id, _)| *id == 50)
                            .and_then(|(_, data)| {
                                let list = treovl_base::format::list::parse_list(data, 0)?;
                                let entry = list.find(19)?;
                                let value = entry.data(data);
                                value
                                    .get(0..4)
                                    .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
                            })
                            .filter(|id| *id != u32::MAX && *id != 0)
                            .unwrap_or(0);
                        if template_id != 0 {
                            catalog
                                .environment_influencers
                                .insert(template_id, environment_id);
                        }
                    }
                    _ if (type_id >> 16) & 0xFF == 0x46 => {
                        if let Some(record) = parse_template_record(type_id, &fields)
                            && record.global_id != 0
                        {
                            catalog.records.entry(record.global_id).or_insert(record);
                        }
                    }
                    _ => {}
                }
            }
            if asset.key.contains("OBJ\\")
                && let Some(object) = asset
                    .key
                    .rsplit_once("OBJ\\")
                    .and_then(|(_, object)| object.parse::<u32>().ok())
            {
                // A compound OBJ names many mesh parts: keep every one of
                // them, the level loader draws each part.
                let mut parts: Vec<PathBuf> = Vec::new();
                let mut first_label: Option<(String, String, PathBuf)> = None;
                for key in mesh_identity_keys(&bytes) {
                    let Some(resolved) = self.resolve_identity(&key) else {
                        continue;
                    };
                    if resolved.kind == LibraryKind::Mesh && !parts.contains(&resolved.chunk_path) {
                        parts.push(resolved.chunk_path.clone());
                    }
                    if first_label.is_none() {
                        first_label = Some((
                            resolved.display_name.clone(),
                            format!("{:?}", resolved.kind),
                            resolved.chunk_path.clone(),
                        ));
                    }
                }
                let identity_key = normalize_asset_tag(&asset.key);
                if let Some(first) = parts.first() {
                    catalog
                        .obj_models
                        .entry(identity_key.clone())
                        .or_insert_with(|| first.clone());
                }
                catalog
                    .obj_model_parts
                    .insert(identity_key.clone(), parts.clone());
                // Materials the model binds (the MESH records name none).
                let materials: Vec<String> = identity_refs(&bytes)
                    .into_iter()
                    .filter(|reference| reference.contains("]MAT\\"))
                    .collect();
                catalog.obj_materials.insert(identity_key, materials);
                if let Some((label, kind_name, path)) = first_label
                    && let Some(deps) = projects.get(&asset.project)
                {
                    for dep in deps {
                        if !parts.is_empty() && !catalog.meshes.contains_key(&(*dep, object)) {
                            catalog.meshes.insert((*dep, object), path.clone());
                        }
                        catalog.labels.insert((*dep, object), label.clone());
                        catalog.kinds.insert((*dep, object), kind_name.clone());
                        catalog.asset_paths.insert((*dep, object), path.clone());
                    }
                }
            }
        }
        // A mesh part may itself be an OBJ wrapper: expand until stable so a
        // nested model lists its real meshes.
        for _ in 0..4 {
            let mut changed = false;
            let keys: Vec<String> = catalog.obj_model_parts.keys().cloned().collect();
            for key in keys {
                let parts = catalog
                    .obj_model_parts
                    .get(&key)
                    .cloned()
                    .unwrap_or_default();
                let mut expanded: Vec<PathBuf> = Vec::new();
                for part in &parts {
                    let nested = self
                        .asset_for_path(part)
                        .map(|asset| normalize_asset_tag(&asset.key))
                        .and_then(|nested_key| catalog.obj_model_parts.get(&nested_key))
                        .cloned()
                        .filter(|nested| !nested.is_empty());
                    match nested {
                        Some(nested) => {
                            expanded.extend(nested);
                            changed = true;
                        }
                        None => expanded.push(part.clone()),
                    }
                }
                expanded.dedup();
                catalog.obj_model_parts.insert(key, expanded);
            }
            if !changed {
                break;
            }
        }

        /// Every drawable mesh part of one model link of the installation.
        fn model_parts(
            library: &AssetLibrary,
            catalog: &ObjectTemplateCatalog,
            chunk: &str,
        ) -> Vec<PathBuf> {
            let key = normalize_asset_tag(chunk);
            if let Some(parts) = catalog.obj_model_parts.get(&key) {
                return parts.clone();
            }
            match library.resolve_identity(chunk) {
                Some(asset) if asset.kind == LibraryKind::Mesh => {
                    vec![asset.chunk_path.clone()]
                }
                _ => Vec::new(),
            }
        }

        // Global-id fallback: the marker's field-11 value already is the
        // template id. The template's own model link resolves through the
        // identity map (an OBJ wrapper through all of its inner meshes), and
        // the result is also filed under the dependency id and table position
        // the creator pack matches.
        let template_parts: Vec<(u32, Vec<PathBuf>)> = catalog
            .records
            .iter()
            .map(|(global_id, record)| {
                let mut parts: Vec<PathBuf> = Vec::new();
                for chunk in &record.model_refs {
                    for part in model_parts(self, &catalog, chunk) {
                        if !parts.contains(&part) {
                            parts.push(part);
                        }
                    }
                }
                (*global_id, parts)
            })
            .collect();
        for (global_id, parts) in template_parts {
            let Some(mesh) = parts.first() else {
                continue;
            };
            catalog
                .global_meshes
                .entry(global_id)
                .or_insert_with(|| mesh.clone());
            catalog.global_model_parts.insert(global_id, parts.clone());
            for (pos, dep) in dependencies.iter().enumerate() {
                let creator = global_id >> 22;
                if creator != dep.index && creator != pos as u32 {
                    continue;
                }
                let object = global_id & 0x003F_FFFF;
                catalog
                    .meshes
                    .entry((dep.index, object))
                    .or_insert_with(|| mesh.clone());
                catalog
                    .meshes
                    .entry((pos as u32, object))
                    .or_insert_with(|| mesh.clone());
            }
        }
        // Every model link a template can show (default and per state), so a
        // state switch finds its mesh without re-resolving the library.
        let refs: Vec<String> = catalog
            .records
            .values()
            .flat_map(|record| {
                record
                    .model_refs
                    .iter()
                    .chain(record.states.iter().map(|(chunk, _)| chunk))
                    .cloned()
            })
            .collect();
        let resolved: Vec<(String, Vec<PathBuf>)> = refs
            .into_iter()
            .filter(|chunk| !chunk.is_empty())
            .map(|chunk| {
                (
                    normalize_asset_tag(&chunk),
                    model_parts(self, &catalog, &chunk),
                )
            })
            .collect();
        for (key, parts) in resolved {
            if parts.is_empty() || catalog.resolved_models.contains_key(&key) {
                continue;
            }
            catalog
                .resolved_models
                .insert(key.clone(), parts[0].clone());
            catalog.resolved_model_parts.insert(key, parts);
        }
        catalog
    }

    /// Parse every object template record of the installation and index it by
    /// global id. Unlike [`Self::build_global_template_index`], this keeps the
    /// template fields (name, chunk, model refs, distances, scales and state
    /// count) instead of only the resolved mesh path.
    pub fn build_template_records(&self) -> HashMap<u32, TemplateRecord> {
        self.build_object_template_catalog(&[]).records
    }

    /// Follow OMP marker template references to real mesh chunks.
    ///
    /// A marker stores a template global id in field 11. The template record
    /// names its model chunk, which resolves through the identity map; the
    /// result is also filed under `(dependency index, object index)` for the
    /// older spelling. This is data-driven: no per-map hardcoding.
    pub fn build_object_template_index(
        &self,
        dependencies: &[OmpDependency],
    ) -> HashMap<(u32, u32), PathBuf> {
        self.build_object_template_catalog(dependencies).meshes
    }

    /// Names of template assets (mesh, VFX, light, parameter, ...) reachable
    /// from an OMP marker. Used to label locators that cannot be drawn as a
    /// mesh.
    pub fn build_object_template_labels(
        &self,
        dependencies: &[OmpDependency],
    ) -> HashMap<(u32, u32), String> {
        self.build_object_template_catalog(dependencies).labels
    }

    /// Chunk paths of template assets of any kind, keyed by marker reference.
    pub fn build_object_template_asset_paths(
        &self,
        dependencies: &[OmpDependency],
    ) -> HashMap<(u32, u32), PathBuf> {
        self.build_object_template_catalog(dependencies).asset_paths
    }

    /// Kind name of the template asset reachable from an OMP marker.
    /// Used by the GUI to pick a gizmo shape for VFX/light/parameter markers.
    pub fn build_object_template_kinds(
        &self,
        dependencies: &[OmpDependency],
    ) -> HashMap<(u32, u32), String> {
        self.build_object_template_catalog(dependencies).kinds
    }

    /// Assets of one class, in scan order.
    pub fn of_kind(&self, kind: LibraryKind) -> impl Iterator<Item = &LibraryAsset> {
        self.assets.iter().filter(move |a| a.kind == kind)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mesh_identity_keys_stop_at_the_stored_length() {
        let first = b"[CAT]MESH\\391";
        // Padded so that its length's low byte is the ASCII digit '0': the old
        // text scan glued that byte to the previous id ("MESH\3910").
        let mut second = b"[CAT]MESH\\3924".to_vec();
        second.resize(0x30, b' ');
        let mut data = Vec::new();
        data.extend_from_slice(&(first.len() as u32).to_le_bytes());
        data.extend_from_slice(first);
        data.extend_from_slice(&(second.len() as u32).to_le_bytes());
        data.extend_from_slice(&second);
        assert_eq!(
            mesh_identity_keys(&data),
            vec![
                "[CAT]MESH\\391".to_string(),
                String::from_utf8(second).unwrap()
            ]
        );
    }

    #[test]
    fn kind_names_map_to_browser_classes() {
        assert_eq!(
            LibraryKind::from_kind_name("Static Mesh"),
            LibraryKind::Mesh
        );
        assert_eq!(
            LibraryKind::from_kind_name("Animation Clip"),
            LibraryKind::Animation
        );
        assert_eq!(
            LibraryKind::from_kind_name("Particle System / VFX"),
            LibraryKind::Vfx
        );
        assert_eq!(LibraryKind::from_kind_name("unknown"), LibraryKind::Other);
    }

    #[test]
    #[ignore = "scans the whole game library; run with --ignored and TREOVL_TEST_GAME"]
    fn shipped_characters_are_indexed() {
        let root = treovl_base::data::test_game_root();
        if !AssetLibrary::extract_root(&root).is_dir() {
            return;
        }
        let Ok(lib) = AssetLibrary::scan(&root) else {
            return;
        };
        assert!(
            lib.characters.len() > 100,
            "only {} characters",
            lib.characters.len()
        );
        assert!(lib.characters.iter().any(|c| !c.mesh_parts.is_empty()));
    }

    #[test]
    #[ignore = "scans the whole game library; run with --ignored and TREOVL_TEST_GAME"]
    fn global_template_index_resolves_markers_without_dependency_slots() {
        let root = treovl_base::data::test_game_root();
        let level = root.join("Maps/domain_01/Sub 01 - Slave Camp/SlaveCamp.omp");
        if !AssetLibrary::extract_root(&root).is_dir() || !level.is_file() {
            return;
        }
        let scan_started = std::time::Instant::now();
        let (Ok(bytes), Ok(lib)) = (std::fs::read(&level), AssetLibrary::scan(&root)) else {
            return;
        };
        let scan_secs = scan_started.elapsed().as_secs_f32();
        let deps = crate::engine::assets::world::map::parse_omp_dependencies(&bytes);
        let index_started = std::time::Instant::now();
        let index = lib.build_object_template_index(&deps);
        let index_secs = index_started.elapsed().as_secs_f32();
        let global_started = std::time::Instant::now();
        let global = lib.build_global_template_index();
        let global_secs = global_started.elapsed().as_secs_f32();
        let instances =
            crate::engine::assets::world::map::extract_map_instances(&bytes).unwrap_or_default();
        let with_ref = instances
            .iter()
            .filter(|inst| inst.template_ref.is_some())
            .count();
        let resolved = instances
            .iter()
            .filter(|inst| inst.template_ref.and_then(|key| index.get(&key)).is_some())
            .count();
        println!(
            "SLAVE_CAMP template_ref={} resolved={} index={} global={} scan={:.1}s index={:.1}s global={:.1}s",
            with_ref,
            resolved,
            index.len(),
            global.len(),
            scan_secs,
            index_secs,
            global_secs
        );
        assert!(global.len() > 100, "only {} global templates", global.len());
        assert!(
            resolved > 0,
            "no marker resolved through the template index"
        );
    }

    #[test]
    #[ignore = "scans the whole game library; run with --ignored and TREOVL_TEST_GAME"]
    fn actor_markers_resolve_to_characters() {
        let root = treovl_base::data::test_game_root();
        let level = root.join("Maps/PlayerMap.omp");
        if !AssetLibrary::extract_root(&root).is_dir() || !level.is_file() {
            return;
        }
        let (Ok(bytes), Ok(lib)) = (std::fs::read(&level), AssetLibrary::scan(&root)) else {
            return;
        };
        let Ok(instances) = crate::engine::assets::world::map::extract_map_instances(&bytes) else {
            return;
        };
        let markers: Vec<_> = instances
            .iter()
            .filter(|inst| {
                let category = inst.category.to_ascii_lowercase();
                category.contains("actor")
                    || category.contains("enemy")
                    || category.contains("dwarf")
                    || category.contains("player")
            })
            .collect();
        let resolved = markers
            .iter()
            .filter(|inst| {
                lib.resolve_character(&inst.name, &inst.category, inst.group_name.as_deref())
                    .is_some()
            })
            .count();
        assert!(!markers.is_empty());
        assert!(resolved > 0, "no actor markers resolved");
        let mut loaded_parts = 0usize;
        for inst in markers.iter().take(20) {
            let Some(character) =
                lib.resolve_character(&inst.name, &inst.category, inst.group_name.as_deref())
            else {
                continue;
            };
            let project_dir = std::path::Path::new(&character.source_file)
                .parent()
                .and_then(Path::parent)
                .and_then(Path::parent);
            for binding in &character.mesh_parts {
                let Some(asset) = lib.resolve(&binding.part_name, None) else {
                    continue;
                };
                let Some(bytes) = lib.read_asset(asset) else {
                    continue;
                };
                if crate::engine::project::load_mesh_with_smart_texture(
                    &bytes,
                    &binding.part_name,
                    project_dir,
                )
                .is_some()
                {
                    loaded_parts += 1;
                }
            }
        }
        assert!(loaded_parts > 0, "no character mesh parts loaded");
        println!(
            "resolved {resolved}/{} actor markers, {loaded_parts} mesh parts loadable",
            markers.len()
        );
    }

    #[test]
    #[ignore = "scans the whole game library; run with --ignored and TREOVL_TEST_GAME"]
    fn shipped_level_meshes_resolve_through_library() {
        let root = treovl_base::data::test_game_root();
        let level = root.join("Maps/PlayerMap.omp");
        if !AssetLibrary::extract_root(&root).is_dir() || !level.is_file() {
            return;
        }
        let (Ok(bytes), Ok(lib)) = (std::fs::read(&level), AssetLibrary::scan(&root)) else {
            return;
        };
        let Ok(instances) = crate::engine::assets::world::map::extract_map_instances(&bytes) else {
            return;
        };
        let resolved = instances
            .iter()
            .filter(|inst| lib.resolve(&inst.mesh_ref, inst.mesh_ref_ids).is_some())
            .count();
        assert!(instances.len() > 100);
        assert!(
            resolved > 0,
            "library resolved no meshes out of {}",
            instances.len()
        );
        println!("library resolved {resolved}/{} instances", instances.len());
        for inst in instances
            .iter()
            .filter(|inst| lib.resolve(&inst.mesh_ref, inst.mesh_ref_ids).is_none())
            .take(5)
        {
            println!(
                "  unresolved: {} [{}] ids={:?}",
                inst.name, inst.mesh_ref, inst.mesh_ref_ids
            );
        }
    }

    #[test]
    fn resolves_by_name_and_chunk_id() {
        let mut lib = AssetLibrary::default();
        lib.insert(LibraryAsset {
            identity: "meshes/foo".into(),
            display_name: "Foo_Bar".into(),
            kind: LibraryKind::Mesh,
            project: "Test".into(),
            chunk: "chunk_0005_id0xA.bin".into(),
            chunk_path: PathBuf::from("chunk_0005_id0xA.bin"),
            leaf_path: String::new(),
            key: String::new(),
            category: String::new(),
            source: String::new(),
            chunk_index: Some(5),
            chunk_id: Some(10),
            backing: AssetBacking::File,
        });
        assert_eq!(
            lib.resolve("foo bar", None).map(|a| a.project.as_str()),
            Some("Test")
        );
        assert_eq!(
            lib.resolve("missing", Some([99, 10, 0]))
                .map(|a| a.project.as_str()),
            Some("Test")
        );
    }
}

#[cfg(test)]
mod resolution_audit {
    use super::*;

    #[test]
    #[ignore = "scans the whole game library"]
    fn omp_resolution_audit() {
        let root = treovl_base::data::test_game_root();
        let lib = AssetLibrary::scan_unpacked(&root.join("Extract")).unwrap();
        let omp = std::fs::read(root.join("Maps/Tower/Tower_Spawnpit.omp")).unwrap();
        let insts = crate::engine::assets::world::map::extract_map_instances(&omp).unwrap();
        let mut checked = 0usize;
        for inst in insts.iter().filter(|i| !i.mesh_ref.is_empty()) {
            let name_hit = lib
                .by_name
                .get(&normalize_asset_tag(&inst.mesh_ref))
                .map(|i| lib.assets[*i].chunk_path.clone());
            let id_hit = lib
                .resolve(&inst.mesh_ref, inst.mesh_ref_ids)
                .map(|a| a.chunk_path.clone());
            if name_hit.is_some() || id_hit.is_some() {
                println!(
                    "RES_AUDIT ref={} ids={:?} by_name={:?} by_resolve={:?}",
                    inst.mesh_ref, inst.mesh_ref_ids, name_hit, id_hit
                );
                checked += 1;
            }
            if checked >= 12 {
                break;
            }
        }
    }
}
