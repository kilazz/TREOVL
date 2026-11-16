use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct VfxGraphJson {
    pub _engine_metadata: VfxEngineMetadataJson,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vfx_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trigger_flags: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub emitters: Vec<VfxEmitterJson>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct VfxEngineMetadataJson {
    pub type_id: String,
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub unmapped_components: Vec<VfxComponentBlockJson>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct VfxEmitterJson {
    pub id: u32,
    pub type_id: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub emitter_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tag: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub delay_seconds: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lifetime: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spawn_rate: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub speed: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color_rgba: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub properties: Vec<VfxPropertyBlockJson>,
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub sub_emitters: Vec<VfxEmitterJson>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct VfxPropertyBlockJson {
    pub id: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    pub ptype: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub string_val: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub float_val: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub int_val: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub uint_val: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target_emitter_id: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vector3_val: Option<[f32; 3]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vector4_val: Option<[f32; 4]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hex_val: Option<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct VfxComponentBlockJson {
    pub id: u32,
    pub role: String,
    pub hex: String,
}
