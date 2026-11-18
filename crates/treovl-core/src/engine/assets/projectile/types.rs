use serde::{Deserialize, Serialize};

use crate::engine::assets::character::CharacterModelBinding;
use crate::engine::assets::handle::EntityHandleJson;
use crate::engine::assets::socket::ItemSocketConfigJson;

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ProjectileJson {
    pub _engine_metadata: ProjectileMetadataJson,
    pub projectile_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resource_tag: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entity_handle: Option<EntityHandleJson>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_enabled: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub firing_mode: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub socket_config: Option<ItemSocketConfigJson>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model_binding: Option<CharacterModelBinding>,
    /// Secondary model/physics binding stored in element 42 (walknode physics).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub physics_binding: Option<CharacterModelBinding>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hold_offset: Option<[f32; 3]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub physics: Option<ProjectilePhysicsJson>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hazard_config: Option<HazardZoneConfigJson>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub impact_vfx: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub secondary_vfx: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub destroy_on_impact: Option<bool>,
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub trigger_events: Vec<ProjectileTriggerEventJson>,
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub trigger_actions: Vec<ProjectileTriggerActionJson>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sub_spell_link: Option<SubSpellLinkJson>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct ProjectileMetadataJson {
    pub type_id_hex: String,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub type_id: Option<u32>,
    pub engine_class: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub raw_flags_hex: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub raw_flags: Option<crate::engine::assets::raw_decode::DecodedHexValue>,
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub unmapped_raw_blocks: Vec<RawProjectileBlock>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub terminator_hex: Option<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct HazardZoneConfigJson {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub damage_per_sec: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tick_interval_sec: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inner_radius: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub outer_radius: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub impact_force: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_active: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sound_cue_id: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trigger_on_contact: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spawn_particles: Option<bool>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ProjectileTriggerEventJson {
    pub event_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub type_id_hex: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub radius: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target_bone: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub raw_hex: Option<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ProjectileTriggerActionJson {
    pub action_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub type_id_hex: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub delay_sec: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target_socket: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_active: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub raw_hex: Option<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct SubSpellLinkJson {
    pub type_id_hex: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spell_id: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub payload_hex: Option<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct ProjectilePhysicsJson {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub collision_type: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub flight_speed: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_range: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hitbox_radius: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub flight_duration_sec: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub penetration_count: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub despawn_mode: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub aoe_explosion_radius: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub damage_scale: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pierces_targets: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub homing_enabled: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gravity_scale: Option<f32>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct RawProjectileBlock {
    pub id: u32,
    pub hex: String,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub decoded: Option<crate::engine::assets::raw_decode::DecodedRaw>,
}
