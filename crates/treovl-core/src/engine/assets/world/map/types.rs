use serde::{Deserialize, Serialize};

use crate::engine::math::Vector3;
pub const OMP_MAGIC: &[u8; 4] = b"OMP\0";

/// Entity records in an OMP share one type-id namespace (`0x0046xxxx`).
pub const ENTITY_TYPE_PREFIX: u32 = 0x00460000;
pub const ENTITY_TYPE_PREFIX_MASK: u32 = 0xFFFF0000;
pub const ENTITY_TYPE_LIST: u32 = 0x00460009;
pub const ENTITY_TYPE_ZONE_MARKER: u32 = 0x00460015;
pub const ENTITY_TYPE_PLAYER_SPAWN_GROUP: u32 = 0x0046001F;
pub const ENTITY_TYPE_ENEMY_GROUP: u32 = 0x00460013;
pub const ENTITY_TYPE_SPAWNER_NODE: u32 = 0x0046500E;
pub const ENTITY_TYPE_TOWER_BLOCK: u32 = 0x00465012;
pub const ENTITY_TYPE_TRIGGER_ZONE: u32 = 0x0046501B;
pub const ENTITY_TYPE_ACTOR_NODE: u32 = 0x00464016;
pub const ENTITY_TYPE_DWARF_ACTOR: u32 = 0x00464026;
pub const ENTITY_TYPE_ENEMY_ACTOR: u32 = 0x0046401A;
pub const ENTITY_TYPE_PROP_OBJECTS: [u32; 5] =
    [0x0046200A, 0x0046200C, 0x00462010, 0x0046201A, 0x00462036];
pub const ENTITY_TYPE_PLACEMENT_OBJECTS: [u32; 4] =
    [0x00464620, 0x00464626, 0x00464638, 0x0046465E];
pub const ENTITY_TYPE_MECHANISMS: [u32; 4] = [0x00463010, 0x00463015, 0x00465004, 0x0046300A];
pub const ENTITY_TYPE_LIGHT_MARKERS: [u32; 4] = [0x00462104, 0x00462107, 0x00462102, 0x0046210A];

/// Field ids used by the placed-entity records.
pub const FIELD_TEMPLATE_REF: u32 = 11;
pub const FIELD_POSITION: u32 = 20;
pub const FIELD_ROTATION: u32 = 21;
pub const FIELD_TAG22: u32 = 22;
pub const FIELD_TAG23: u32 = 23;
pub const FIELD_NAME_31: u32 = 31;
pub const FIELD_NAME_32: u32 = 32;
pub const FIELD_GROUP_42: u32 = 42;
pub const FIELD_GROUP_61: u32 = 61;
pub const FIELD_NAME_60: u32 = 60;
pub const FIELD_NAME_62: u32 = 62;

/// Second class byte of an entity record: the family (TowerHeart
/// `EntityFamily`). 70 is the generic object family, 80 a structure piece.
pub const ENTITY_FAMILY_STRUCTURE: u8 = 80;

/// A point light stored in field 3080 of an entity (or field 70 of a light
/// template). Colour is packed `0x00BBGGRR` like every colour of the game.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct MapPointLight {
    /// Field 3020: 0 none, 1 flicker, 2 fade.
    pub effect: u8,
    /// Field 3021.
    pub effect_speed: f32,
    /// Field 3022.
    pub effect_value: f32,
    /// Field 3023: quadratic falloff when true.
    pub quadratic: bool,
    /// Field 3024.
    pub color: u32,
    /// Field 3025: offset from the entity position.
    pub offset: [f32; 3],
    /// Field 3027.
    pub radius: f32,
}

impl Default for MapPointLight {
    fn default() -> Self {
        Self {
            effect: 0,
            effect_speed: 1.0,
            effect_value: 0.5,
            quadratic: true,
            color: 0xFF_FFFF,
            offset: [0.0; 3],
            radius: 10.0,
        }
    }
}

impl MapPointLight {
    pub fn red(&self) -> f32 {
        (self.color & 0xFF) as f32 / 255.0
    }

    pub fn green(&self) -> f32 {
        ((self.color >> 8) & 0xFF) as f32 / 255.0
    }

    pub fn blue(&self) -> f32 {
        ((self.color >> 16) & 0xFF) as f32 / 255.0
    }

    pub fn position(&self, base: [f32; 3]) -> [f32; 3] {
        [
            base[0] + self.offset[0],
            base[1] + self.offset[1],
            base[2] + self.offset[2],
        ]
    }
}

/// One object group (a map layer) with its entities, in file order.
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct OmpEntityGroup {
    pub index: u32,
    pub name: String,
    pub entities: Vec<OmpSpawner>,
}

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
    /// Entity id (field 10), or the running index of a record without one.
    pub id: u32,
    pub name: String,
    /// Object group (layer) the entity belongs to.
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
    /// Name of the object group (layer) of the entity.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group_name: Option<String>,
    /// Template reference derived from field 11: (global id high bits, index).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub template_ref: Option<(u32, u32)>,
    /// Field 11: the global template id `(creator pack << 22) | index`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub template_id: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tag22: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tag23: Option<u32>,
    /// The four class bytes of the record (first = class, second = family).
    #[serde(default)]
    pub flag: [u8; 4],
    /// Field 60 when it is a length-prefixed string.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
    /// Field 41: the placement seed that picks a scale in the template range.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seed: Option<u8>,
    /// Field 61 of a structure piece: quarter turns about y.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quarter_turns: Option<i32>,
    /// Field 70: id of another entity (a spawn point links its group).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub link_id: Option<u32>,
    /// Field 3080: the point light block.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub light: Option<MapPointLight>,
    /// Fields 63/64 of an environment zone: inner and outer radius.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub zone_range: Option<[f32; 2]>,
}

impl OmpSpawner {
    pub fn family(&self) -> u8 {
        self.flag[1]
    }

    pub fn entity_class(&self) -> u8 {
        self.flag[0]
    }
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
    /// Whether the record carries field 21 (only then can it be patched).
    #[serde(default)]
    pub rotation_present: bool,
    pub radius: Option<f32>,
    /// Raw resource id triple stored in field 60 for placed entities.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mesh_ref_ids: Option<[u32; 3]>,
    /// Name of the object group (layer) of the entity.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group_name: Option<String>,
    /// Object group index in file order.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group_index: Option<u32>,
    /// Field 11 template reference: (global id high bits, object index).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub template_ref: Option<(u32, u32)>,
    /// Field 11: the global template id `(creator pack << 22) | index`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub template_id: Option<u32>,
    /// Raw fields 22/23: navigation coordinates of the entity.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tag22: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tag23: Option<u32>,
    /// The four class bytes of the record (first = class, second = family).
    #[serde(default)]
    pub flag: [u8; 4],
    /// Field 60 when it is a length-prefixed string.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
    /// Field 41: the placement seed that picks a scale in the template range.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seed: Option<u8>,
    /// Field 61 of a structure piece: quarter turns about y.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quarter_turns: Option<i32>,
    /// Field 70: id of another entity (a spawn point links its group).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub link_id: Option<u32>,
    /// Field 3080: the point light block.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub light: Option<MapPointLight>,
    /// Fields 63/64 of an environment zone: inner and outer radius.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub zone_range: Option<[f32; 2]>,
    /// Uniform scale from the template range and the placement seed.
    #[serde(default = "unit_scale")]
    pub scale: f32,
}

fn unit_scale() -> f32 {
    1.0
}

impl MapInstance {
    /// Second class byte: the family (TowerHeart `EntityFamily`).
    pub fn family(&self) -> u8 {
        self.flag[1]
    }

    /// First class byte.
    pub fn entity_class(&self) -> u8 {
        self.flag[0]
    }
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub script_code: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub animation: Option<String>,
    /// What the event plays or names, when it is not `animation`: a line text
    /// key, a sound record, a spawn point, a centre entity or a video file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject: Option<String>,
    /// Seconds from the start of the scene, when the event carries a time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time: Option<f32>,
    /// Camera event: id of a camera of main list item 102.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub camera_id: Option<u32>,
    /// Field 22 of the event record, when present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<i32>,
    /// Fades and shakes: their length in seconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration: Option<f32>,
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

/// One camera shot of a map: main list items 22 (position), 23 (forward) and
/// 24 (up), the view the map maker picked in the editor.
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct MapCameraShot {
    pub position: [f32; 3],
    pub forward: [f32; 3],
    pub up: [f32; 3],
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
    /// Element 27: lighting preset the editor had selected.
    pub day_preset: Option<String>,
    /// Global id of the element 27 preset.
    pub day_preset_id: Option<u32>,
    /// Element 28: the preset the map itself starts with (the authoritative
    /// one; TowerHeart `kActiveEnvironmentRef`).
    pub night_preset: Option<String>,
    /// Global id of the element 28 preset.
    pub night_preset_id: Option<u32>,
    /// Element 31: weather/global preset (`DEFAULT` on the shipped map).
    pub global_preset: Option<String>,
    /// Global id of the element 31 preset.
    pub global_preset_id: Option<u32>,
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
    /// Main items 22..24: the map's own camera shot.
    pub camera_shot: Option<MapCameraShot>,
}
