use serde::{Deserialize, Serialize};

use crate::engine::math::Vector3;
pub const OMP_MAGIC: &[u8; 4] = b"OMP\0";

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct OmpHeaderJson {
    pub magic: String,
    pub header_size: u32,
    pub map_width: u32,
    pub map_height: u32,
    pub root_chunk_id: u32,
    pub type_id_hex: String,
    pub raw_header_hex: String,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct OmpDependency {
    pub index: u32,
    pub display_name: String,
    pub rpk_filename: String,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct OmpSpawner {
    pub id: u32,
    pub name: String,
    pub category: String,
    pub position: [f32; 3],
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rotation_raw: Option<[f32; 4]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub radius: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group_id: Option<u32>,
    /// Raw resource id triple from field 60 when it is not a name string.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mesh_ref_ids: Option<[u32; 3]>,
    /// Name of the spawner group (when the OMP declares one).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group_name: Option<String>,
    /// Template reference encoded in field 11: (dependency index, object index).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub template_ref: Option<(u32, u32)>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tag22: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tag23: Option<u32>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct MapWaypoint {
    pub name: String,
    pub position: Vector3,
}

/// A placed object instance in a level, ready for instanced rendering.
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct MapInstance {
    pub id: u32,
    pub name: String,
    pub category: String,
    /// Name used to resolve the mesh asset in the workspace.
    pub mesh_ref: String,
    pub position: [f32; 3],
    /// Quaternion (x, y, z, w).
    pub rotation: [f32; 4],
    pub radius: Option<f32>,
    /// Raw resource id triple stored in field 60 for placed entities.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mesh_ref_ids: Option<[u32; 3]>,
    /// Name of the spawner group, used to pick an actor character.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group_name: Option<String>,
    /// Field 11 template reference: (dependency index, object index).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub template_ref: Option<(u32, u32)>,
    /// Raw fields 22/23. The engine registers 0x16/0x17/0x18 as three links
    /// of the same type (default -1), so these are link IDs, not a pool table.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tag22: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tag23: Option<u32>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct MapEntity {
    pub name: String,
    pub index: u32,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct MapInfo {
    pub map_name: String,
    pub entity_count: usize,
    pub player_spawn: Option<Vector3>,
    pub entities: Vec<MapEntity>,
    pub waypoints: Vec<MapWaypoint>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct CutsceneTrackJson {
    pub track_type: String,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub script_code: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub animation: Option<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct CutsceneEventJson {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub tracks: Vec<CutsceneTrackJson>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct CutsceneSequenceJson {
    pub id: String,
    pub events: Vec<CutsceneEventJson>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct QuestConditionJson {
    pub context: String,
    pub lua_condition: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub event_tag: Option<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct OmpLevelManifest {
    pub map_name: String,
    pub player_spawn: Option<[f32; 3]>,
    pub spawner_count: usize,
    pub waypoint_count: usize,
    pub dependency_count: usize,
    pub cutscene_count: usize,
    pub extracted_script_count: usize,
}

/// Environment settings stored in the small master-table elements.
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct OmpEnvironment {
    /// Element 26: terrain texture set name, e.g. `Terrain.Textures.Dwarf`.
    pub terrain_textures: Option<String>,
    /// Element 27: day lighting preset, e.g. `Default.Day`.
    pub day_preset: Option<String>,
    /// Element 28: night lighting preset.
    pub night_preset: Option<String>,
    /// Element 31: weather/global preset (`DEFAULT` on the shipped map).
    pub global_preset: Option<String>,
    /// Element 32: structured dependency records (index, display name, RPK).
    pub dependency_table: Vec<OmpDependency>,
}

pub struct ParsedOmpPackage {
    pub header: OmpHeaderJson,
    pub manifest: OmpLevelManifest,
    pub dependencies: Vec<OmpDependency>,
    pub spawners: Vec<OmpSpawner>,
    pub waypoints: Vec<MapWaypoint>,
    pub cutscenes: Vec<CutsceneSequenceJson>,
    pub quests: Vec<QuestConditionJson>,
    pub environment: OmpEnvironment,
    pub raw_payload: Vec<u8>,
}
