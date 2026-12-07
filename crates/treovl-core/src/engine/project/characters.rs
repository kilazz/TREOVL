//! Character identity index.
//!
//! A single PRP can contain several actors. This module builds the mapping
//! that the GUI needs to decide which meshes, rigs, animations and FaceFX
//! clips belong together. The authoritative keys are the object JSON's
//! `entity_name` / `group_tag` (tag20-style paths) and `mesh_bindings`, not
//! loose filename similarity.

use std::fs;
use std::path::Path;

use serde_json::Value;

use super::normalize_asset_tag;
use crate::engine::assets::character::actor::CharacterActorJson;

/// One mesh part bound to a character by the object JSON.
#[derive(Clone, Debug)]
pub struct CharacterMeshRef {
    /// `mesh_part_name`, e.g. `Master_Minion_Cloth1`.
    pub part_name: String,
    /// Canonical material/mesh tag20 path, e.g. `[MINION_MASTER]MESH\7`.
    pub mesh_path: String,
    pub material_name: String,
    pub material_path: String,
}

/// One discovered actor/character.
#[derive(Clone, Debug)]
pub struct CharacterInfo {
    /// Stable normalized identity, from `group_tag` or `entity_name`.
    pub id: String,
    pub name: String,
    pub group_tag: String,
    pub mesh_parts: Vec<CharacterMeshRef>,
    pub rig_name: String,
    pub rig_bone_count: usize,
    /// Animation clip names from `animation_states` / matched by name.
    pub animation_names: Vec<String>,
    /// FaceFX actors/clips associated with this character.
    pub facefx_names: Vec<String>,
    pub source_file: String,
}

impl CharacterInfo {
    /// Does this name/path plausibly belong to this character?
    pub fn matches(&self, name: &str) -> bool {
        let needle = normalize_asset_tag(name);
        if needle.is_empty() {
            return false;
        }
        if normalize_asset_tag(&self.name).contains(&needle)
            || normalize_asset_tag(&self.group_tag).contains(&needle)
        {
            return true;
        }
        self.mesh_parts
            .iter()
            .any(|p| normalize_asset_tag(&p.part_name) == needle)
            || self
                .animation_names
                .iter()
                .any(|a| normalize_asset_tag(a) == needle)
            || self
                .facefx_names
                .iter()
                .any(|f| normalize_asset_tag(f).contains(&needle))
    }
}

#[derive(Clone, Debug, Default)]
pub struct CharacterIndex {
    pub characters: Vec<CharacterInfo>,
}

impl CharacterIndex {
    /// Index of the character owning this asset name, if any.
    pub fn owner_of(&self, name: &str) -> Option<usize> {
        self.characters.iter().position(|c| c.matches(name))
    }

    /// Mesh parts of a character, in authoring order.
    pub fn parts_for(&self, index: usize) -> &[CharacterMeshRef] {
        self.characters
            .get(index)
            .map(|c| c.mesh_parts.as_slice())
            .unwrap_or_default()
    }
}

fn str_field(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

/// Builds one character from an object JSON projection.
fn character_from_object(value: &Value, source: &str) -> Option<CharacterInfo> {
    let name = str_field(value, "entity_name");
    if name.is_empty() {
        return None;
    }
    let group_tag = str_field(value, "group_tag");
    let rig_bone_count = value
        .get("bones")
        .and_then(Value::as_array)
        .map(Vec::len)
        .unwrap_or(0);
    let mut mesh_parts = Vec::new();
    if let Some(bindings) = value.get("mesh_bindings").and_then(Value::as_array) {
        for binding in bindings {
            let part_name = str_field(binding, "mesh_part_name");
            if part_name.is_empty() {
                continue;
            }
            mesh_parts.push(CharacterMeshRef {
                part_name,
                mesh_path: str_field(binding, "mesh_path"),
                material_name: str_field(binding, "material_name"),
                material_path: str_field(binding, "material_path"),
            });
        }
    }
    let id_source = if group_tag.is_empty() {
        name.clone()
    } else {
        group_tag.clone()
    };
    Some(CharacterInfo {
        id: normalize_asset_tag(&id_source),
        name,
        group_tag,
        mesh_parts,
        rig_name: String::new(),
        rig_bone_count,
        animation_names: Vec::new(),
        facefx_names: Vec::new(),
        source_file: source.to_string(),
    })
}

/// Builds the index from in-memory JSON projections: object documents, actor
/// documents and the names of FaceFX dumps. Used both by the file scan and by
/// the pack-backed library, so both modes see the same characters.
pub fn character_index_from_objects(
    objects: impl IntoIterator<Item = (String, Value)>,
    actors: impl IntoIterator<Item = CharacterActorJson>,
    facefx_dumps: impl IntoIterator<Item = String>,
) -> CharacterIndex {
    let mut index = CharacterIndex::default();
    for (source, value) in objects {
        if let Some(character) = character_from_object(&value, &source) {
            index.characters.push(character);
        }
    }
    for actor in actors {
        if let Some(face) = actor.facefx_actor.as_deref() {
            let key = normalize_asset_tag(face);
            if let Some(info) = index.characters.iter_mut().find(|c| key.contains(&c.id)) {
                info.facefx_names.push(face.to_owned());
            }
        }
        for state in &actor.animation_states {
            if let Some(clip) = state.anim_clip.as_deref() {
                let key = normalize_asset_tag(clip);
                if let Some(info) = index
                    .characters
                    .iter_mut()
                    .find(|c| key.contains(&c.id) || c.id.contains(&key))
                {
                    info.animation_names.push(clip.to_owned());
                }
            }
        }
    }
    // FaceFX dumps are named `<actor>__<clip>.facefx.json`.
    for name in facefx_dumps {
        let Some((actor, clip)) = name.split_once("__") else {
            continue;
        };
        let actor_key = normalize_asset_tag(actor);
        let clip = clip.strip_suffix(".facefx.json").unwrap_or(clip).to_owned();
        if let Some(info) = index
            .characters
            .iter_mut()
            .find(|c| actor_key.contains(&c.id) || c.id.contains(&actor_key))
        {
            info.facefx_names.push(clip);
        }
    }
    index
}

/// Build the index from the unpacked project directory.
pub fn build_character_index(project_dir: &Path) -> CharacterIndex {
    let mut objects = Vec::new();
    let objects_dir = project_dir.join("edit/objects");
    if let Ok(entries) = fs::read_dir(&objects_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            let Ok(text) = fs::read_to_string(&path) else {
                continue;
            };
            let Ok(value) = serde_json::from_str::<Value>(&text) else {
                continue;
            };
            objects.push((path.to_string_lossy().into_owned(), value));
        }
    }

    // Actor JSONs carry the explicit FaceFX/animation binding when present.
    let mut actors = Vec::new();
    let characters_dir = project_dir.join("edit/characters");
    if let Ok(entries) = fs::read_dir(&characters_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("json")
                || path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.contains(".fxa_chunk_"))
            {
                continue;
            }
            let Ok(text) = fs::read_to_string(&path) else {
                continue;
            };
            let Ok(actor) = serde_json::from_str::<CharacterActorJson>(&text) else {
                continue;
            };
            actors.push(actor);
        }
    }

    let mut facefx_dumps = Vec::new();
    let facefx_dir = project_dir.join("edit/facefx");
    if let Ok(entries) = fs::read_dir(&facefx_dir) {
        for entry in entries.flatten() {
            facefx_dumps.push(entry.file_name().to_string_lossy().into_owned());
        }
    }

    character_index_from_objects(objects, actors, facefx_dumps)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_project_yields_empty_index() {
        let dir = std::env::temp_dir().join(format!("treovl_chars_{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);
        let index = build_character_index(&dir);
        assert!(index.characters.is_empty());
    }
}
