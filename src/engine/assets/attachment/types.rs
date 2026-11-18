use serde::{Deserialize, Serialize};

use crate::engine::assets::socket::ItemSocketConfigJson;
use crate::engine::assets::{build_chunk_from_elements_with_endian, parse_chunk_elements};
use crate::engine::format::{Endian, read_length_prefixed_string};
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ItemAttachmentJson {
    pub _engine_metadata: AttachmentEngineMetadataJson,
    pub item_name: String,
    pub internal_model_slot: String,
    pub mesh_package: String,
    pub submesh_name: String,
    pub sound_bank: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub drop_sound: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub impact_sound: Option<String>,
    pub hold_offset: [f32; 3],
    pub flags: ItemFlagsJson,
    pub socket: ItemSocketConfigJson,
    pub physics: ItemPhysicsConfigJson,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub equipment_config: Option<ItemEquipmentConfigJson>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub weapon_config: Option<ItemWeaponConfigJson>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub breakable_config: Option<ItemBreakableConfigJson>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct AttachmentEngineMetadataJson {
    pub resource_tag: String,
    pub type_id_hex: String,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub type_id: Option<u32>,
    #[serde(default)]
    pub is_direct_container: bool,
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub unmapped_properties: Vec<RawAttachmentProp>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ItemFlagsJson {
    pub is_pickable: bool,
    pub cast_shadows: bool,
    pub drop_physics: bool,
    #[serde(default = "default_unmapped_flags")]
    pub raw_mask_hex: String,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub raw_mask: Option<crate::engine::assets::raw_decode::DecodedHexValue>,
}

fn default_unmapped_flags() -> String {
    "0x21400000".to_string()
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ItemPhysicsConfigJson {
    pub category_id: u32,
    pub world_collision: bool,
    pub is_buoyant: bool,
    pub damage_on_throw: bool,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct ItemEquipmentConfigJson {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub power_rating: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub equipment_category: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub armor_value: Option<u32>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct ItemWeaponConfigJson {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_two_handed: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub damage_multiplier: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub weapon_flags: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub speed_modifier: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attack_range: Option<f32>,
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub impact_actions: Vec<ItemTriggerActionJson>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct ItemBreakableConfigJson {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base_health: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub physics_material_id: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spawn_particles: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub auto_fuse: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub break_sound: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fuse_sound: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub impact_sound_alt: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub debris_config_hex: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub debris_config: Option<crate::engine::assets::raw_decode::DecodedRaw>,
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub fuse_actions: Vec<ItemTriggerActionJson>,
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub break_actions: Vec<ItemTriggerActionJson>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ItemTriggerActionJson {
    pub action_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target_resource: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub type_id_hex: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub delay_sec: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_active: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub raw_hex: Option<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct RawAttachmentProp {
    pub id: u32,
    pub hex: String,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub decoded: Option<crate::engine::assets::raw_decode::DecodedRaw>,
}

pub(super) fn parse_embedded_string(chunk: &[u8]) -> Option<String> {
    if let Ok((_, elements)) = parse_chunk_elements(chunk) {
        for (id, data) in elements {
            if id == 20 {
                if data.is_empty() {
                    return Some("".to_string());
                }
                if let Some(s) = read_length_prefixed_string(&data) {
                    return Some(s);
                }
            }
        }
    }
    None
}

pub(super) fn build_embedded_string(s: &str, endian: Endian) -> Vec<u8> {
    if s.is_empty() {
        vec![1, 20, 0, 0]
    } else {
        let sub = vec![(20, endian.write_length_prefixed_string(s))];
        build_chunk_from_elements_with_endian(false, &sub, endian)
    }
}
