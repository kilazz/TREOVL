use serde::{Deserialize, Serialize};

use super::super::breakable::BreakablePropsConfigJson;
use crate::engine::assets::handle::EntityHandleJson;
pub use crate::engine::format::parse_f32_safe;
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct CharacterActorJson {
    pub _engine_metadata: CharacterEngineMetadataJson,
    pub character_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resource_tag: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entity_handle: Option<EntityHandleJson>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_baby: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model_binding: Option<CharacterModelBinding>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub breakable_config: Option<BreakablePropsConfigJson>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub collapse_target_model: Option<String>,
    pub actor_flags: Option<CharacterFlagsJson>,
    pub combat_attributes: Option<CharacterAttributesJson>,
    pub timing_parameters: Option<CharacterCombatTimingsJson>,
    pub knockback_parameters: Option<CharacterKnockbackJson>,
    pub state_and_rewards: Option<CharacterStateAndRewardsJson>,
    pub morph_parameters: Option<CharacterMorphParamsJson>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hold_offset: Option<[f32; 3]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub drop_sound: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ragdoll_config: Option<ActorRagdollConfigJson>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub collision_filter: Option<ActorCollisionFilterJson>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub equipment: Option<CharacterEquipmentJson>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub equipment_loadout: Option<FullEquipmentLoadoutJson>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub facefx_actor: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub embedded_facefx_file: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lifeforce_color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lua_script_file: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub embedded_lua_script: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub animation_states: Vec<CharacterAnimStateJson>,
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub ai_behaviors: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub ai_actions: Vec<ActorAiActionJson>,
    /// Candidates that were rejected by the ai-action heuristics. Kept so no
    /// information from the binary is silently lost.
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub ai_actions_discarded: Vec<DiscardedAiCandidate>,
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub socket_offsets: Vec<ActorSocketOffsetJson>,
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub transformations: Vec<CharacterTransformationJson>,
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub effect_receptors: Vec<CharacterAttachmentReceptorJson>,
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub minion_grapple_bones: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub armor_tier_customizations: Vec<ArmorTierMeshBindingJson>,
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub armor_tint_palette: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub raw_customization_set_hex: Option<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct CharacterEngineMetadataJson {
    pub type_id_hex: String,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub type_id: Option<u32>,
    pub engine_class: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub raw_flags_hex: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub raw_flags: Option<crate::engine::assets::raw_decode::DecodedHexValue>,
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub unmapped_raw_blocks: Vec<RawCharacterBlock>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct CharacterFlagsJson {
    pub casts_dynamic_shadows: bool,
    pub can_be_targeted: bool,
    pub ragdoll_on_death: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_civilian: Option<bool>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct CharacterAttributesJson {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub faction_id: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub archetype_id: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub physics_material_id: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub threat_level: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_elite_or_boss: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_enabled: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_active_on_spawn: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub can_be_interrupted: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub can_swim: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enable_foot_ik: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub forward_aim_vector: Option<[f32; 3]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub move_speed_scale: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub turn_speed_scale: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub perception_radius: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub collision_radius: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub engagement_distance: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alert_distance: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub interaction_distance: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub interaction_height: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mass: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base_health: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub step_height: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stopping_distance: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub can_be_mounted: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hit_reaction_force: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target_awareness_range: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub jump_force: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub aggro_range: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub damage_multiplier: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub explosion_damage: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vision_cone_degrees: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_attackers_count: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub aggro_decay_rate: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_chase_distance: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub behavior_state_flags: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub melee_attack_range: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ranged_attack_range: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ranged_cooldown_sec: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wander_radius: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub aura_radii: Option<[f32; 4]>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct CharacterEquipmentJson {
    pub item_name: String,
    pub mount_socket: String,
    pub primary_slot: u32,
    pub support_slot: u32,
    pub equipped_slot: u32,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct FullEquipmentLoadoutJson {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active_item: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub slots: Vec<EquipmentSlotJson>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct EquipmentSlotJson {
    pub slot_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub primary_item: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub secondary_item: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tertiary_item: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fallback_item: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model_binding: Option<CharacterModelBinding>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ArmorTierMeshBindingJson {
    pub tier_name: String,
    pub object_path: String,
    pub part_name: String,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct CharacterCombatTimingsJson {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stumble_recovery_time_sec: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attack_windup_time_sec: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attack_cooldown_time_sec: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub block_window_time_sec: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub invulnerability_time_sec: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hit_recovery_cooldown_sec: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stumble_cooldown_sec: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub secondary_cooldown_sec: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub physics_damping: Option<f32>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct ActorRagdollConfigJson {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ragdoll_mode: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blend_time_sec: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ragdoll_flags: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub impact_reaction_mode: Option<u32>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct ActorCollisionFilterJson {
    pub layer_mask_a: u8,
    pub layer_mask_b: u8,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct CharacterKnockbackJson {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub knockback_distance: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub knockback_arc_height: Option<f32>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct CharacterStateAndRewardsJson {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stance_id: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub experience_reward: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub loot_drop_multiplier: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rotation_angle_limit_deg: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rotation_direction: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_stunned: Option<bool>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct CharacterMorphParamsJson {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub morph_duration_sec: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blend_scale: Option<f32>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct CharacterModelBinding {
    pub object_path: String,
    pub model_name: String,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct CharacterTransformationJson {
    pub name: String,
    pub target_root: String,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct CharacterAttachmentReceptorJson {
    pub event_type: String,
    pub target_bone: String,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct CharacterAnimStateJson {
    pub state_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub anim_clip: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub sound_cues: Vec<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ActorAiActionJson {
    pub action_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub range_or_speed: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub secondary_value: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub raw_hex: Option<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct DiscardedAiCandidate {
    pub kind: String,
    pub value: String,
    pub reason: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub offset: Option<usize>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ActorSocketOffsetJson {
    pub socket_name: String,
    pub translation: [f32; 3],
    pub rotation_quat: [f32; 4],
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct RawCharacterBlock {
    pub id: u32,
    pub hex: String,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub decoded: Option<crate::engine::assets::raw_decode::DecodedRaw>,
}
