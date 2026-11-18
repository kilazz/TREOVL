//! Per-engine-class field schemas for raw unmapped blocks.
//!
//! The goal is not to guess game semantics silently. Every meaning carries a
//! confidence level so the JSON makes it clear whether a name was observed in
//! a real file or inferred from similar assets.

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Confidence {
    /// The name was derived directly from the decoded value or file contents.
    Observed,
    /// The name was inferred from another asset of the same class.
    Inferred,
    /// The id/bit is known to exist but its meaning is not established.
    Unknown,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct FieldMeaning {
    pub name: &'static str,
    pub confidence: Confidence,
}

impl FieldMeaning {
    const fn new(name: &'static str, confidence: Confidence) -> Self {
        Self { name, confidence }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectileTemplate {
    Pushable,
    Switch,
    Generic,
}

pub fn projectile_template(type_id: Option<u32>) -> ProjectileTemplate {
    match type_id {
        Some(0x0046304A) => ProjectileTemplate::Pushable,
        Some(0x00463013) => ProjectileTemplate::Switch,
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

pub fn field_meaning(
    engine_class: Option<&str>,
    type_id: Option<u32>,
    id: u32,
) -> Option<FieldMeaning> {
    let class = engine_class.unwrap_or_default();
    let template = projectile_template(type_id);
    match (class, template, id) {
        (_, _, 20) => Some(FieldMeaning::new("resource_tag", Confidence::Observed)),
        (_, ProjectileTemplate::Pushable, 25) => {
            Some(FieldMeaning::new("projectile_name", Confidence::Observed))
        }
        (_, ProjectileTemplate::Switch, 25) => {
            Some(FieldMeaning::new("switch_name", Confidence::Observed))
        }
        (_, ProjectileTemplate::Switch, 34) => {
            Some(FieldMeaning::new("switch_value", Confidence::Inferred))
        }
        (_, ProjectileTemplate::Pushable, 74) => {
            Some(FieldMeaning::new("physics_params", Confidence::Inferred))
        }
        (_, ProjectileTemplate::Pushable, 80..=90) => {
            Some(FieldMeaning::new("numeric_tuning", Confidence::Inferred))
        }
        (_, ProjectileTemplate::Pushable, 91..=93) => {
            Some(FieldMeaning::new("dimension_param", Confidence::Inferred))
        }
        (_, ProjectileTemplate::Pushable, 98) => {
            Some(FieldMeaning::new("effect_flags", Confidence::Inferred))
        }
        (_, ProjectileTemplate::Pushable, 100) => {
            Some(FieldMeaning::new("move_animation", Confidence::Observed))
        }
        (_, ProjectileTemplate::Pushable, 102) => {
            Some(FieldMeaning::new("direction_vector", Confidence::Inferred))
        }
        (_, ProjectileTemplate::Pushable, 103..=115) => {
            Some(FieldMeaning::new("trailing_flags", Confidence::Inferred))
        }
        ("TREProjectile", ProjectileTemplate::Generic, 25) => {
            Some(FieldMeaning::new("projectile_name", Confidence::Observed))
        }
        ("TREProjectile", ProjectileTemplate::Generic, 80..=115) => {
            Some(FieldMeaning::new("numeric_tuning", Confidence::Inferred))
        }
        _ => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MaterialTemplate {
    DiffuseOnly,
    WeaponFull,
    Helmet,
    Banner,
    Generic,
}

pub fn material_template(type_id: Option<u32>) -> MaterialTemplate {
    match type_id {
        Some(0x00410608) => MaterialTemplate::DiffuseOnly,
        Some(0x00410624) => MaterialTemplate::WeaponFull,
        Some(0x00410636) => MaterialTemplate::Helmet,
        Some(0x00410626) => MaterialTemplate::Banner,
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

pub fn flag_meaning(
    engine_class: Option<&str>,
    type_id: Option<u32>,
    bit: u32,
) -> Option<FieldMeaning> {
    let class = engine_class.unwrap_or_default();
    let template = projectile_template(type_id);
    match (class, template, bit) {
        ("TREProjectile", _, 0..=5 | 22 | 24) => {
            Some(FieldMeaning::new("unmapped_flag", Confidence::Unknown))
        }
        _ => None,
    }
}

/// Blocks that are expected for a template but may be absent from a truncated
/// or simplified asset. Used only to report inferred gaps, never to fabricate
/// values.
pub fn expected_blocks(engine_class: Option<&str>, type_id: Option<u32>) -> &'static [u32] {
    let class = engine_class.unwrap_or_default();
    match (class, projectile_template(type_id)) {
        (_, ProjectileTemplate::Pushable) => &[
            25, 74, 75, 77, 78, 80, 81, 82, 83, 84, 85, 86, 89, 90, 91, 92, 93, 98, 100, 102, 103,
            104, 108, 109, 110, 111, 112, 115,
        ],
        (_, ProjectileTemplate::Switch) => &[25, 34],
        ("TREProjectile", _) => &[25],
        _ => &[20, 25],
    }
}
