//! Per-engine-class field schemas, loaded from a decision-table JSON file.
//!
//! The tables were recovered from decompiled engine code and real files. They
//! live in `assets/field_schema.json`; lookups here are plain data queries with
//! no hardcoded match arms. Every meaning still carries its confidence level.

use std::sync::LazyLock;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Confidence {
    Observed,
    Inferred,
    Unknown,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct FieldMeaning {
    pub name: &'static str,
    pub confidence: Confidence,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectileTemplate {
    Pushable,
    Switch,
    Generic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MaterialTemplate {
    DiffuseOnly,
    WeaponFull,
    Helmet,
    Banner,
    Generic,
}

#[derive(Deserialize)]
struct MeaningRule {
    class: String,
    template: String,
    id: u32,
    name: String,
    confidence: String,
}

#[derive(Deserialize)]
struct GroupRule {
    class: String,
    template: String,
    id: u32,
    group: String,
}

#[derive(Deserialize)]
struct TagRule {
    class: String,
    field: String,
    tag: u32,
}

#[derive(Deserialize)]
struct ExpectedRule {
    class: String,
    template: String,
    ids: Vec<u32>,
}

#[derive(Deserialize)]
struct TemplateRule {
    type_id: u32,
    template: String,
}

#[derive(Deserialize)]
struct Overlord1Data {
    combat_fields: Vec<(String, usize)>,
    actor_flag_offsets: Vec<(String, usize)>,
    material_serializer_tags: Vec<(String, usize, u32, String)>,
    actor_serializer_tags: Vec<(usize, u32)>,
    combat_byte_fields: Vec<(String, usize)>,
    material_fields: Vec<(String, usize)>,
}

#[derive(Deserialize)]
struct TowerHeartEntry {
    class: String,
    id: u32,
    name: String,
}

#[derive(Deserialize)]
struct TowerHeartData {
    entries: Vec<TowerHeartEntry>,
}

#[derive(Deserialize)]
struct SchemaData {
    projectile_templates: Vec<TemplateRule>,
    material_templates: Vec<TemplateRule>,
    meanings: Vec<MeaningRule>,
    groups: Vec<GroupRule>,
    flags: Vec<MeaningRule>,
    tag_for_field: Vec<TagRule>,
    expected_blocks: Vec<ExpectedRule>,
    overlord1: Overlord1Data,
}

static SCHEMA: LazyLock<&'static SchemaData> = LazyLock::new(|| {
    let embedded = include_str!("../../../assets/field_schema.json");
    let text = treovl_base::data::load_data("field_schema.json", embedded);
    let parsed = serde_json::from_str(&text).or_else(|_| serde_json::from_str(embedded));
    // The fallback is compiled in; a malformed TREOVL_DATA_DIR override is ignored.
    Box::leak(Box::new(
        parsed.expect("embedded field_schema.json must be valid"),
    ))
});

/// Imported from TowerHeart (MIT) — named fields of Overlord I record classes.
/// Kept separate from `field_schema.json` so the two research sources stay
/// distinguishable and can be updated independently.
static TOWERHEART_FIELDS: LazyLock<&'static TowerHeartData> = LazyLock::new(|| {
    let embedded = include_str!("../../../assets/towerheart_fields.json");
    let text = treovl_base::data::load_data("towerheart_fields.json", embedded);
    let parsed = serde_json::from_str(&text).or_else(|_| serde_json::from_str(embedded));
    Box::leak(Box::new(
        parsed.expect("embedded towerheart_fields.json must be valid"),
    ))
});

fn confidence(value: &str) -> Confidence {
    match value {
        "observed" => Confidence::Observed,
        "inferred" => Confidence::Inferred,
        _ => Confidence::Unknown,
    }
}

fn projectile_template_name(type_id: Option<u32>) -> &'static str {
    type_id
        .and_then(|id| {
            SCHEMA
                .projectile_templates
                .iter()
                .find(|rule| rule.type_id == id)
        })
        .map(|rule| rule.template.as_str())
        .unwrap_or("generic")
}

fn material_template_name_from_id(type_id: Option<u32>) -> &'static str {
    type_id
        .and_then(|id| {
            SCHEMA
                .material_templates
                .iter()
                .find(|rule| rule.type_id == id)
        })
        .map(|rule| rule.template.as_str())
        .unwrap_or("generic")
}

pub fn projectile_template(type_id: Option<u32>) -> ProjectileTemplate {
    match projectile_template_name(type_id) {
        "pushable" => ProjectileTemplate::Pushable,
        "switch" => ProjectileTemplate::Switch,
        _ => ProjectileTemplate::Generic,
    }
}

pub fn template_name(template: ProjectileTemplate) -> &'static str {
    match template {
        ProjectileTemplate::Pushable => "pushable",
        ProjectileTemplate::Switch => "switch",
        ProjectileTemplate::Generic => "generic",
    }
}

fn meaning_from_rule(rule: &'static MeaningRule) -> FieldMeaning {
    FieldMeaning {
        name: rule.name.as_str(),
        confidence: confidence(&rule.confidence),
    }
}

fn meaning_rule(
    rules: &'static [MeaningRule],
    class: &str,
    template: &str,
    id: u32,
) -> Option<&'static MeaningRule> {
    rules
        .iter()
        .find(|rule| rule.class == class && rule.template == template && rule.id == id)
        .or_else(|| {
            rules
                .iter()
                .find(|rule| rule.class.is_empty() && rule.template == template && rule.id == id)
        })
}

/// Map a TREOVL class/type pair onto the class names used by the imported
/// TowerHeart schema. Only mappings that are unambiguous are used.
fn towerheart_class_hint(engine_class: &str, type_id: Option<u32>) -> Option<&'static str> {
    if !engine_class.is_empty() {
        return match engine_class {
            "Object" | "TREObject" => Some("model"),
            "Material" | "TREMaterial" => Some("material"),
            "Event" => Some("cutscene"),
            _ => None,
        };
    }
    match type_id.unwrap_or(0) {
        0x00410025 | 0x0041004B => Some("model"),
        0x00410600..=0x004106FF => Some("material"),
        _ => None,
    }
}

/// Look up a field name in the imported TowerHeart record-class tables.
/// Confidence is downgraded to `Inferred`: these names come from another
/// researcher's notes, even though they are backed by whole-game statistics.
pub fn towerheart_meaning(class: &str, id: u32) -> Option<FieldMeaning> {
    TOWERHEART_FIELDS
        .entries
        .iter()
        .find(|entry| entry.class == class && entry.id == id)
        .map(|entry| FieldMeaning {
            name: entry.name.as_str(),
            confidence: Confidence::Inferred,
        })
}

pub fn field_meaning(
    engine_class: Option<&str>,
    type_id: Option<u32>,
    id: u32,
) -> Option<FieldMeaning> {
    let class = engine_class.unwrap_or_default();
    let template = projectile_template_name(type_id);
    meaning_rule(&SCHEMA.meanings, class, template, id)
        .map(meaning_from_rule)
        .or_else(|| {
            towerheart_class_hint(class, type_id)
                .and_then(|hint| towerheart_meaning(hint, id))
        })
}

pub fn material_template(type_id: Option<u32>) -> MaterialTemplate {
    match material_template_name_from_id(type_id) {
        "diffuse_only" => MaterialTemplate::DiffuseOnly,
        "weapon_full" => MaterialTemplate::WeaponFull,
        "helmet" => MaterialTemplate::Helmet,
        "banner" => MaterialTemplate::Banner,
        _ => MaterialTemplate::Generic,
    }
}

pub fn material_template_name(template: MaterialTemplate) -> &'static str {
    match template {
        MaterialTemplate::DiffuseOnly => "diffuse_only",
        MaterialTemplate::WeaponFull => "weapon_full",
        MaterialTemplate::Helmet => "helmet",
        MaterialTemplate::Banner => "banner",
        MaterialTemplate::Generic => "generic",
    }
}

pub fn material_texture_slots(template: MaterialTemplate) -> &'static [&'static str] {
    match template {
        MaterialTemplate::DiffuseOnly => &["diffuse"],
        MaterialTemplate::WeaponFull => &["diffuse", "normal", "refmap", "mask", "spec"],
        MaterialTemplate::Helmet => &["diffuse", "normal", "refmap", "mask"],
        MaterialTemplate::Banner => &["diffuse", "normal", "mask", "speccol"],
        MaterialTemplate::Generic => &[],
    }
}

pub fn tag_for_field(engine_class: Option<&str>, field: &str) -> Option<u32> {
    let class = engine_class.unwrap_or_default();
    SCHEMA
        .tag_for_field
        .iter()
        .find(|rule| rule.class == class && rule.field == field)
        .or_else(|| {
            SCHEMA
                .tag_for_field
                .iter()
                .find(|rule| rule.class.is_empty() && rule.field == field)
        })
        .map(|rule| rule.tag)
}

pub fn group_for(
    engine_class: Option<&str>,
    type_id: Option<u32>,
    id: u32,
) -> Option<&'static str> {
    let class = engine_class.unwrap_or_default();
    let template = projectile_template_name(type_id);
    SCHEMA
        .groups
        .iter()
        .find(|rule| rule.class == class && rule.template == template && rule.id == id)
        .or_else(|| {
            SCHEMA
                .groups
                .iter()
                .find(|rule| rule.class.is_empty() && rule.template == template && rule.id == id)
        })
        .map(|rule| rule.group.as_str())
}

pub fn flag_meaning(
    engine_class: Option<&str>,
    type_id: Option<u32>,
    bit: u32,
) -> Option<FieldMeaning> {
    let class = engine_class.unwrap_or_default();
    let template = projectile_template_name(type_id);
    meaning_rule(&SCHEMA.flags, class, template, bit).map(meaning_from_rule)
}

pub fn expected_blocks(engine_class: Option<&str>, type_id: Option<u32>) -> &'static [u32] {
    let class = engine_class.unwrap_or_default();
    let template = projectile_template_name(type_id);
    SCHEMA
        .expected_blocks
        .iter()
        .find(|rule| rule.class == class && rule.template == template)
        .or_else(|| {
            SCHEMA
                .expected_blocks
                .iter()
                .find(|rule| rule.class.is_empty() && rule.template == template)
        })
        .map(|rule| rule.ids.as_slice())
        .unwrap_or(&[])
}

pub fn overlord1_actor_tag(byte_offset: usize) -> Option<u32> {
    SCHEMA
        .overlord1
        .actor_serializer_tags
        .iter()
        .find(|(offset, _)| *offset == byte_offset)
        .map(|(_, tag)| *tag)
}

pub fn overlord1_material_tag(serializer: &str, byte_offset: usize) -> Option<u32> {
    SCHEMA
        .overlord1
        .material_serializer_tags
        .iter()
        .find(|(s, off, _, _)| s == serializer && *off == byte_offset)
        .map(|(_, _, tag, _)| *tag)
}

pub fn overlord1_actor_flag_offset(name: &str) -> Option<usize> {
    SCHEMA
        .overlord1
        .actor_flag_offsets
        .iter()
        .find(|(field, _)| field == name)
        .map(|(_, offset)| *offset)
}

pub fn overlord1_combat_byte_offset(name: &str) -> Option<usize> {
    SCHEMA
        .overlord1
        .combat_byte_fields
        .iter()
        .find(|(field, _)| field == name)
        .map(|(_, offset)| *offset)
}

pub fn overlord1_combat_field_index(name: &str) -> Option<usize> {
    SCHEMA
        .overlord1
        .combat_fields
        .iter()
        .find(|(field, _)| field == name)
        .map(|(_, index)| *index)
}

pub fn overlord1_material_field_offset(name: &str) -> Option<usize> {
    SCHEMA
        .overlord1
        .material_fields
        .iter()
        .find(|(field, _)| field == name)
        .map(|(_, offset)| *offset)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlord1_combat_fields_from_ghidra() {
        assert_eq!(overlord1_combat_field_index("Strike Range(m)"), Some(0x3d));
        assert_eq!(overlord1_combat_field_index("Touch Range(m)"), Some(0x3c));
        assert_eq!(
            overlord1_combat_field_index("Default Weapon Range(m)"),
            Some(0x3e)
        );
        assert_eq!(overlord1_combat_field_index("MaxHealth"), None);
    }

    #[test]
    fn overlord1_actor_serializer_tags() {
        assert_eq!(overlord1_actor_tag(0x798), Some(0x99));
        assert_eq!(overlord1_actor_tag(0x664), Some(0x9A));
        assert_eq!(overlord1_actor_tag(0x9A0), Some(0xA7));
        assert_eq!(overlord1_actor_tag(0x1234), None);
    }

    #[test]
    fn overlord1_material_serializer_tags() {
        assert_eq!(overlord1_material_tag("FUN_00486500", 0x54), Some(30));
        assert_eq!(overlord1_material_tag("FUN_00486500", 0x90), Some(40));
        assert_eq!(overlord1_material_tag("FUN_00488290", 0xD0), Some(43));
        assert_eq!(overlord1_material_tag("FUN_0048D650", 0x170), Some(40));
        assert_eq!(overlord1_material_tag("FUN_0048D650", 0x90), Some(42));
        assert_eq!(overlord1_material_tag("FUN_0048D650", 0x138), Some(49));
        assert_eq!(overlord1_material_tag("FUN_00489E70", 0xCC), Some(45));
        assert_eq!(overlord1_material_tag("FUN_0048E970", 0x90), Some(52));
        assert_eq!(overlord1_material_tag("FUN_0048FC00", 0x98), Some(42));
        assert_eq!(overlord1_material_tag("FUN_0077B490", 0x74), Some(26));
        assert_eq!(overlord1_material_tag("FUN_005214C0", 0x4C), Some(70));
        assert_eq!(overlord1_material_tag("FUN_005214C0", 0x88), Some(41));
        assert_eq!(overlord1_material_tag("FUN_005214C0", 0x32C), Some(64));
        assert_eq!(overlord1_material_tag("FUN_00486500", 0x99), None);
    }

    #[test]
    fn overlord1_actor_flag_offsets_from_descriptors() {
        assert_eq!(overlord1_actor_flag_offset("Confusion"), Some(0x08));
        assert_eq!(overlord1_actor_flag_offset("Betrayal"), Some(0x09));
        assert_eq!(overlord1_actor_flag_offset("Slow"), Some(0x0A));
        assert_eq!(overlord1_actor_flag_offset("Submission"), Some(0x0B));
        assert_eq!(overlord1_actor_flag_offset("Legion of Terror"), Some(0x0C));
        assert_eq!(overlord1_actor_flag_offset("Legion of Honor"), Some(0x0D));
        assert_eq!(overlord1_actor_flag_offset("CanTarget"), Some(0x4C));
        assert_eq!(overlord1_actor_flag_offset("NoSuchFlag"), None);
    }

    #[test]
    fn overlord1_combat_byte_fields_are_distinct_from_word_indices() {
        // 0x48 is a byte offset in an AI resource class, not word index 0x48.
        assert_eq!(overlord1_combat_byte_offset("dMaxRange (+-)"), Some(0x48));
        assert_eq!(
            overlord1_combat_byte_offset("Maximum Hit Points"),
            Some(0x0C)
        );
        assert_eq!(overlord1_combat_byte_offset("Unknown"), None);
    }

    #[test]
    fn overlord1_material_fields_from_ghidra() {
        assert_eq!(
            overlord1_material_field_offset("Diffuse Texture"),
            Some(0x54)
        );
        assert_eq!(overlord1_material_field_offset("Blend Mode"), Some(0x90));
        assert_eq!(
            overlord1_material_field_offset("Reflection Mask"),
            Some(0xd0)
        );
        assert_eq!(overlord1_material_field_offset("NormalMap"), Some(0x90));
        assert_eq!(
            overlord1_material_field_offset("Specular Color"),
            Some(0x138)
        );
        assert_eq!(
            overlord1_material_field_offset("Impact Material Type"),
            Some(0x74)
        );
        assert_eq!(
            overlord1_material_field_offset("Specular Power (1.0-64.0)"),
            None
        );
    }
}

#[cfg(test)]
mod json_schema_tests {
    use super::*;

    #[test]
    fn imported_towerheart_fields_fill_gaps_without_overriding_known_names() {
        // Existing rules still win.
        assert_eq!(
            field_meaning(None, None, 20).map(|m| m.name),
            Some("resource_tag")
        );
        // Imported tables fill the gaps for model/material exports.
        assert_eq!(
            field_meaning(None, Some(0x0041004B), 32).map(|m| m.name),
            Some("scale")
        );
        assert_eq!(
            field_meaning(None, Some(0x00410624), 40).map(|m| m.name),
            Some("blendMode")
        );
        assert_eq!(
            field_meaning(None, Some(0x0041004B), 32).map(|m| m.confidence),
            Some(Confidence::Inferred)
        );
    }

    #[test]
    fn semantic_lookups_match_the_recovered_tables() {
        assert_eq!(
            field_meaning(None, None, 20).map(|m| m.name),
            Some("resource_tag")
        );
        assert_eq!(
            field_meaning(Some("TREProjectile"), Some(0x0046304A), 25).map(|m| m.name),
            Some("projectile_name")
        );
        assert_eq!(
            field_meaning(Some("TREActor"), None, 21).map(|m| m.name),
            Some("character_name")
        );
        assert_eq!(group_for(Some("TREActor"), None, 21), Some("identity"));
        assert_eq!(expected_blocks(Some("TREProjectile"), None), &[25]);
        assert_eq!(
            projectile_template(Some(0x00463013)),
            ProjectileTemplate::Switch
        );
        assert_eq!(
            material_template(Some(0x00410636)),
            MaterialTemplate::Helmet
        );
        assert_eq!(material_texture_slots(MaterialTemplate::Banner).len(), 4);
    }
}
