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
        Some(0x0046304A | 0x0046461D | 0x00461043) => ProjectileTemplate::Pushable,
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
        (_, ProjectileTemplate::Pushable, 32) => {
            Some(FieldMeaning::new("collision_type", Confidence::Inferred))
        }
        (_, ProjectileTemplate::Pushable, 33) => {
            Some(FieldMeaning::new("impact_force", Confidence::Inferred))
        }
        (_, ProjectileTemplate::Pushable, 36) => {
            Some(FieldMeaning::new("damage_scale", Confidence::Inferred))
        }
        (_, ProjectileTemplate::Pushable, 37) => {
            Some(FieldMeaning::new("penetration_count", Confidence::Inferred))
        }
        (_, ProjectileTemplate::Pushable, 38) => {
            Some(FieldMeaning::new("flight_speed", Confidence::Inferred))
        }
        (_, ProjectileTemplate::Pushable, 39) => {
            Some(FieldMeaning::new("despawn_mode", Confidence::Inferred))
        }
        (_, ProjectileTemplate::Pushable, 42) => Some(FieldMeaning::new(
            "flight_duration_sec",
            Confidence::Inferred,
        )),
        (_, ProjectileTemplate::Pushable, 43) => {
            Some(FieldMeaning::new("hitbox_radius", Confidence::Inferred))
        }
        (_, ProjectileTemplate::Pushable, 46) => {
            Some(FieldMeaning::new("gravity_scale", Confidence::Inferred))
        }
        (_, ProjectileTemplate::Pushable, 47) => {
            Some(FieldMeaning::new("max_range", Confidence::Inferred))
        }
        (_, ProjectileTemplate::Pushable, 48) => {
            Some(FieldMeaning::new("pierces_targets", Confidence::Inferred))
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
        (_, ProjectileTemplate::Pushable, 30) => {
            Some(FieldMeaning::new("object_path", Confidence::Inferred))
        }
        (_, ProjectileTemplate::Pushable, 31) => {
            Some(FieldMeaning::new("model_name", Confidence::Inferred))
        }
        (_, ProjectileTemplate::Pushable, 100) => {
            Some(FieldMeaning::new("move_animation", Confidence::Observed))
        }
        (_, ProjectileTemplate::Pushable, 201) => {
            Some(FieldMeaning::new("sound_cue_id", Confidence::Inferred))
        }
        (_, ProjectileTemplate::Pushable, 202) => Some(FieldMeaning::new(
            "trigger_on_contact",
            Confidence::Inferred,
        )),
        (_, ProjectileTemplate::Pushable, 203) => {
            Some(FieldMeaning::new("spawn_particles", Confidence::Inferred))
        }
        ("TREProjectile", _, 250) => {
            Some(FieldMeaning::new("damage_per_sec", Confidence::Inferred))
        }
        ("TREProjectile", _, 251) => {
            Some(FieldMeaning::new("tick_interval_sec", Confidence::Inferred))
        }
        ("TREProjectile", _, 253) => Some(FieldMeaning::new("inner_radius", Confidence::Inferred)),
        ("TREProjectile", _, 254) => Some(FieldMeaning::new("outer_radius", Confidence::Inferred)),
        (_, ProjectileTemplate::Pushable, 102) => {
            Some(FieldMeaning::new("direction_vector", Confidence::Inferred))
        }
        (_, ProjectileTemplate::Pushable, 103..=115) => {
            Some(FieldMeaning::new("trailing_flags", Confidence::Inferred))
        }
        ("TREProjectile", ProjectileTemplate::Generic, 21) => {
            Some(FieldMeaning::new("projectile_name", Confidence::Observed))
        }
        ("TREProjectile", ProjectileTemplate::Generic, 80..=115) => {
            Some(FieldMeaning::new("numeric_tuning", Confidence::Inferred))
        }
        ("TREProjectile", ProjectileTemplate::Generic, 22) => {
            Some(FieldMeaning::new("raw_flags", Confidence::Observed))
        }
        ("TREProjectile", ProjectileTemplate::Generic, 30 | 31) => {
            Some(FieldMeaning::new("model_binding", Confidence::Inferred))
        }
        ("TREProjectile", ProjectileTemplate::Generic, 23) => {
            Some(FieldMeaning::new("is_enabled", Confidence::Observed))
        }
        ("TREProjectile", ProjectileTemplate::Generic, 28) => {
            Some(FieldMeaning::new("firing_mode", Confidence::Observed))
        }
        ("TREProjectile", ProjectileTemplate::Generic, 29) => {
            Some(FieldMeaning::new("socket_config", Confidence::Observed))
        }
        ("TREProjectile", ProjectileTemplate::Generic, 33) => {
            Some(FieldMeaning::new("impact_force", Confidence::Inferred))
        }
        ("TREProjectile", ProjectileTemplate::Generic, 41 | 52) => {
            Some(FieldMeaning::new("trigger_actions", Confidence::Inferred))
        }
        ("TREProjectile", ProjectileTemplate::Generic, 42) => Some(FieldMeaning::new(
            "flight_duration_sec",
            Confidence::Inferred,
        )),
        ("TREProjectile", ProjectileTemplate::Generic, 44) => {
            Some(FieldMeaning::new("impact_vfx", Confidence::Inferred))
        }
        ("TREProjectile", ProjectileTemplate::Generic, 45) => {
            Some(FieldMeaning::new("secondary_vfx", Confidence::Inferred))
        }
        ("TREProjectile", ProjectileTemplate::Generic, 46) => {
            Some(FieldMeaning::new("gravity_scale", Confidence::Inferred))
        }
        ("TREProjectile", ProjectileTemplate::Generic, 47) => {
            Some(FieldMeaning::new("max_range", Confidence::Inferred))
        }
        ("TREProjectile", ProjectileTemplate::Generic, 48) => {
            Some(FieldMeaning::new("pierces_targets", Confidence::Inferred))
        }
        ("TREProjectile", ProjectileTemplate::Generic, 49) => {
            Some(FieldMeaning::new("homing_enabled", Confidence::Inferred))
        }
        ("TREProjectile", ProjectileTemplate::Generic, 54) => Some(FieldMeaning::new(
            "aoe_explosion_radius",
            Confidence::Inferred,
        )),
        ("TREProjectile", ProjectileTemplate::Generic, 56) => {
            Some(FieldMeaning::new("destroy_on_impact", Confidence::Inferred))
        }
        ("TREProjectile", ProjectileTemplate::Generic, 32..=49) => {
            Some(FieldMeaning::new("physics_param", Confidence::Inferred))
        }
        ("TREActor" | "TREPlayerActor" | "TRECaptiveObject", _, 21) => {
            Some(FieldMeaning::new("character_name", Confidence::Observed))
        }
        ("TREActor" | "TREPlayerActor" | "TRECaptiveObject", _, 22) => {
            Some(FieldMeaning::new("entity_handle", Confidence::Observed))
        }
        ("TREActor" | "TREPlayerActor" | "TRECaptiveObject", _, 23) => {
            Some(FieldMeaning::new("is_enabled", Confidence::Observed))
        }
        ("TREActor" | "TREPlayerActor" | "TRECaptiveObject", _, 30 | 31) => {
            Some(FieldMeaning::new("model_binding", Confidence::Inferred))
        }
        ("TREActor" | "TREPlayerActor" | "TRECaptiveObject", _, 44) => {
            Some(FieldMeaning::new("impact_vfx", Confidence::Inferred))
        }
        ("TREActor" | "TREPlayerActor" | "TRECaptiveObject", _, 45) => {
            Some(FieldMeaning::new("secondary_vfx", Confidence::Inferred))
        }
        ("TREActor" | "TREPlayerActor" | "TRECaptiveObject", _, 50 | 70) => {
            Some(FieldMeaning::new("animation_states", Confidence::Inferred))
        }
        ("TREActor" | "TREPlayerActor" | "TRECaptiveObject", _, 86 | 128) => {
            Some(FieldMeaning::new("socket_offsets", Confidence::Inferred))
        }
        ("TREActor" | "TREPlayerActor" | "TRECaptiveObject", _, 88) => {
            Some(FieldMeaning::new("ai_actions", Confidence::Inferred))
        }
        ("TREActor" | "TREPlayerActor" | "TRECaptiveObject", _, 95) => Some(FieldMeaning::new(
            "behavior_state_flags",
            Confidence::Observed,
        )),
        ("TREActor" | "TREPlayerActor" | "TRECaptiveObject", _, 100) => {
            Some(FieldMeaning::new("threat_level", Confidence::Inferred))
        }
        ("TREActor" | "TREPlayerActor" | "TRECaptiveObject", _, 101) => {
            Some(FieldMeaning::new("is_elite_or_boss", Confidence::Inferred))
        }
        ("TREActor" | "TREPlayerActor" | "TRECaptiveObject", _, 112) => {
            Some(FieldMeaning::new("ai_behaviors", Confidence::Inferred))
        }
        ("TREActor" | "TREPlayerActor" | "TRECaptiveObject", _, 114) => {
            Some(FieldMeaning::new("alert_distance", Confidence::Inferred))
        }
        ("TREActor" | "TREPlayerActor" | "TRECaptiveObject", _, 117) => {
            Some(FieldMeaning::new("effect_receptors", Confidence::Inferred))
        }
        ("TREActor" | "TREPlayerActor" | "TRECaptiveObject", _, 146) => {
            Some(FieldMeaning::new("transformations", Confidence::Inferred))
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
        Some(0x00410608 | 0x00410025 | 0x00000001) => MaterialTemplate::DiffuseOnly,
        Some(0x00410624 | 0x00410604 | 0x00410602) => MaterialTemplate::WeaponFull,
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

/// Reverse lookup used by the generic v2 importer to apply `semantic_view`
/// edits by field name.
pub fn tag_for_field(engine_class: Option<&str>, field: &str) -> Option<u32> {
    let class = engine_class.unwrap_or_default();
    match (class, field) {
        ("TREProjectile", "resource_tag") => Some(20),
        ("TREProjectile", "projectile_name") | ("TREProjectile", "switch_name") => Some(21),
        ("TREProjectile", "raw_flags") => Some(22),
        ("TREProjectile", "object_path") => Some(30),
        ("TREProjectile", "model_name") => Some(31),
        ("TREProjectile", "impact_force") => Some(33),
        ("TREProjectile", "collision_type") => Some(32),
        ("TREProjectile", "damage_scale") => Some(36),
        ("TREProjectile", "penetration_count") => Some(37),
        ("TREProjectile", "flight_speed") => Some(38),
        ("TREProjectile", "flight_duration_sec") => Some(42),
        ("TREProjectile", "hitbox_radius") => Some(43),
        ("TREProjectile", "gravity_scale") => Some(46),
        ("TREProjectile", "max_range") => Some(47),
        ("TREProjectile", "pierces_targets") => Some(48),
        ("TREProjectile", "damage_per_sec") => Some(250),
        ("TREProjectile", "tick_interval_sec") => Some(251),
        ("TREProjectile", "inner_radius") => Some(253),
        ("TREProjectile", "outer_radius") => Some(254),
        ("TREActor" | "TREPlayerActor" | "TRECaptiveObject", "character_name") => Some(21),
        ("TREActor" | "TREPlayerActor" | "TRECaptiveObject", "resource_tag") => Some(20),
        ("TREActor" | "TREPlayerActor" | "TRECaptiveObject", "entity_handle") => Some(22),
        ("TREActor" | "TREPlayerActor" | "TRECaptiveObject", "is_enabled") => Some(23),
        ("TREActor" | "TREPlayerActor" | "TRECaptiveObject", "threat_level") => Some(100),
        ("TREActor" | "TREPlayerActor" | "TRECaptiveObject", "is_elite_or_boss") => Some(101),
        _ => None,
    }
}

pub fn group_for(
    engine_class: Option<&str>,
    type_id: Option<u32>,
    id: u32,
) -> Option<&'static str> {
    let class = engine_class.unwrap_or_default();
    match (class, projectile_template(type_id), id) {
        (_, ProjectileTemplate::Pushable, 20) => Some("identity"),
        (_, ProjectileTemplate::Pushable, 21) => Some("identity"),
        (_, ProjectileTemplate::Pushable, 22) => Some("identity"),
        (_, ProjectileTemplate::Switch, 25) => Some("identity"),
        (_, ProjectileTemplate::Switch, 34) => Some("identity"),
        (_, ProjectileTemplate::Pushable, 30 | 31) => Some("model_binding"),
        (_, ProjectileTemplate::Pushable, 33 | 201 | 202 | 203) => Some("hazard_config"),
        (_, ProjectileTemplate::Pushable, 74..=93) => Some("physics"),
        (_, ProjectileTemplate::Pushable, 100) => Some("animation"),
        (_, ProjectileTemplate::Pushable, 102) => Some("physics"),
        ("TREProjectile", _, 250..=254) => Some("hazard_config"),
        ("TREProjectile", ProjectileTemplate::Generic, 20 | 21 | 22 | 25) => Some("identity"),
        ("TREProjectile", ProjectileTemplate::Generic, 30 | 31) => Some("model_binding"),
        ("TREProjectile", ProjectileTemplate::Generic, 32..=49) => Some("physics"),
        ("TREActor" | "TREPlayerActor" | "TRECaptiveObject", _, 20..=23) => Some("identity"),
        ("TREActor" | "TREPlayerActor" | "TRECaptiveObject", _, 30 | 31) => Some("model_binding"),
        ("TREActor" | "TREPlayerActor" | "TRECaptiveObject", _, 44 | 45 | 95 | 100 | 101 | 114) => {
            Some("combat_attributes")
        }
        ("TREActor" | "TREPlayerActor" | "TRECaptiveObject", _, 50 | 70 | 88 | 112 | 146) => {
            Some("behavior")
        }
        ("TREActor" | "TREPlayerActor" | "TRECaptiveObject", _, 86 | 117 | 128) => {
            Some("attachments")
        }
        _ => None,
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

// ---------------------------------------------------------------------------
// Overlord 1 attribute schema (Ghidra §21)
// ---------------------------------------------------------------------------

/// Combat-attribute field names and their 32-bit word index in the attribute
/// struct, observed in Overlord.exe.unpacked.exe (`FUN_006590d0`,
/// `FUN_005d45a0`). The builder has three modes: 2 = enumerate
/// (name + tooltip + flags `0x400201`), 0 = read, 1 = write.
///
/// These are **structural facts** (name ↔ offset), not guesses about unrelated
/// engine fields. 49 scalar fields are listed; boolean/object fields in the
/// same builder have no direct scalar offset and are omitted. Game-side
/// semantics of the remaining tags are still unknown.
pub const OVERLORD1_COMBAT_FIELDS: &[(&str, usize)] = &[
    ("Strike Range(m)", 0x3d),
    ("Touch Range(m)", 0x3c),
    ("Default Weapon Range(m)", 0x3e),
    ("Scale Min", 0x3f),
    ("Scale Max", 0x40),
    ("Move Node Radius (nodes >=0)", 0xde),
    ("Walk Speed", 0xcb),
    ("Run Speed", 0xcc),
    ("Sprint Speed", 0xcd),
    ("Step Speed", 0xce),
    ("Base Damage", 0x84),
    ("ManaRR (pcnt/sec)", 0x85),
    ("Walk-up Speed %Penalty", 0xda),
    ("Walk-Down Speed %Bonus", 0xdb),
    ("Look Angle Up", 0xe9),
    ("Look Angle Down", 0xea),
    ("Look Angle Yaw", 0xeb),
    ("Torso Angle Yaw", 0xec),
    ("Torso Angle Pitch", 0xed),
    ("Contact Radius", 0xd2),
    ("Contact RadiusOnHit", 0xd3),
    ("Reaction Speed [0..10]", 0xe8),
    ("Turn Speed (rad/sec)", 0xcf),
    ("Turn Acceleration (rad/sec2)", 0xd0),
    ("Move Acceleration (m/sec2)", 0xc9),
    ("Move Stop Angle(rad)", 0xca),
    ("Dead Fade Moment (sec/-1=default)", 0xdc),
    ("Dead Fade Duration (sec/-1=default)", 0xdd),
    ("Brightness Multiplier", 0x19c),
    ("Gender", 0xd5),
    ("Attachable Mode", 0x163),
    ("Attachable Direction (Horizontal Plane)", 0x164),
    ("Attachable Angle (radians)", 0x165),
    ("Attachable From Above Min. Height", 0x254),
    ("Attachable From Above Max. Height", 0x255),
    ("Knock-Back Attach Block Duration (>= 0.0) (s)", 0x267),
    ("Attached Slip Chance (%)", 0x197),
    ("Forward Direction Determining Method", 0x198),
    ("Forward Direction Vector", 0x199),
    ("Driveback [0 .. 1]", 0x19d),
    ("Driveback max angle", 0x19e),
    ("Burn Threshold (0-1)", 0xd9),
    ("Gib Delay [>=0.0 or -1.0]", 0xd6),
    ("Gib Threshold [0-1]", 0xd7),
    ("Gib FadeTime [s]", 0xd8),
    ("FaceFX File", 0x19f),
    ("FaceExpressions", 0x1a6),
    ("Lookat angle change speed (rad/s)", 0x1e5),
    ("Normal Death Effect", 0x252),
];

/// Overlord 1 actor/Boss boolean editor flags and their **byte offsets** in the
/// owning C++ object. Recovered 2026-11-21 from the accessor descriptors in
/// `Overlord.exe.unpacked.exe` (see `docs/research/editor_properties_o1.json`).
///
/// These are structural facts, not semantics: the u32 mask bit for each flag is
/// **not** known here. Only four bits are currently modelled in `ActorFlagsJson`;
/// the rest of this table is ground truth for a future mapping pass. `Is Big Bad
/// Boss!` also uses byte `0x08`, but in a different editor class.
pub const OVERLORD1_ACTOR_FLAG_OFFSETS: &[(&str, usize)] = &[
    ("Confusion", 0x08),
    ("Betrayal", 0x09),
    ("Slow", 0x0A),
    ("Submission", 0x0B),
    ("Legion of Terror", 0x0C),
    ("Legion of Honor", 0x0D),
    ("CanTarget", 0x4C),
];

/// Overlord 1 material editor field → TLV tag, recovered from serializer
/// functions that call `FUN_0044CAD0` (2026-11-21). Each entry is
/// `(serializer address, byte offset, TLV tag, editor field name)`. Offsets are
/// class-specific. The full 122-link dump lives in
/// `docs/research/offset_to_tag_o1.json`.
pub const OVERLORD1_MATERIAL_SERIALIZER_TAGS: &[(&str, usize, u32, &str)] = &[
    ("FUN_00486500", 0x54, 30, "Diffuse Texture"),
    ("FUN_00486500", 0x8C, 31, "Resource"),
    ("FUN_00486500", 0x90, 40, "Blend Mode"),
    ("FUN_00486500", 0x94, 41, "Blend Value"),
    ("FUN_00488290", 0x54, 30, "Diffuse Texture"),
    ("FUN_00488290", 0x8C, 31, "Resource"),
    ("FUN_00488290", 0x90, 40, "Blend Mode"),
    ("FUN_00488290", 0x94, 41, "Blend Value"),
    ("FUN_00488290", 0x98, 42, "Reflection Map"),
    ("FUN_00488290", 0xD0, 43, "Reflection Mask"),
    ("FUN_0048D650", 0x54, 30, "Diffuse Texture"),
    ("FUN_0048D650", 0x8C, 31, "Resource"),
    ("FUN_0048D650", 0x170, 40, "Blend Mode"),
    ("FUN_0048D650", 0x174, 41, "Blend Value"),
];

/// Overlord 1 actor field byte offsets → TLV tags, recovered from the actor
/// serializer `FUN_0065BCC0` (same vtable as the combat accessor
/// `FUN_006590D0`). These tags (153..167) are present in real character JSONs.
pub const OVERLORD1_ACTOR_SERIALIZER_TAGS: &[(usize, u32)] = &[
    (0x798, 0x99),
    (0x664, 0x9A),
    (0x948, 0x9B),
    (0x94C, 0x9C),
    (0x950, 0x9D),
    (0x954, 0x9E),
    (0x95C, 0x9F),
    (0x994, 0xA0),
    (0x7C4, 0xA1),
    (0x958, 0xA2),
    (0x99C, 0xA5),
    (0x684, 0xA6),
    (0x9A0, 0xA7),
];

/// Looks up an actor TLV tag by field byte offset.
pub fn overlord1_actor_tag(byte_offset: usize) -> Option<u32> {
    OVERLORD1_ACTOR_SERIALIZER_TAGS
        .iter()
        .find(|(offset, _)| *offset == byte_offset)
        .map(|(_, tag)| *tag)
}

/// Looks up a material TLV tag by serializer address and field byte offset.
pub fn overlord1_material_tag(serializer: &str, byte_offset: usize) -> Option<u32> {
    OVERLORD1_MATERIAL_SERIALIZER_TAGS
        .iter()
        .find(|(s, off, _, _)| *s == serializer && *off == byte_offset)
        .map(|(_, _, tag, _)| *tag)
}

/// Resolves an actor/Boss editor flag to its byte offset.
pub fn overlord1_actor_flag_offset(name: &str) -> Option<usize> {
    OVERLORD1_ACTOR_FLAG_OFFSETS
        .iter()
        .find(|(field, _)| *field == name)
        .map(|(_, offset)| *offset)
}

/// Additional combat/AI resource fields with byte offsets, recovered by the same
/// descriptor pass. These belong to different C++ classes than
/// [`OVERLORD1_COMBAT_FIELDS`] (which uses 32-bit word indices), so the two tables
/// must not be merged.
pub const OVERLORD1_COMBAT_BYTE_FIELDS: &[(&str, usize)] = &[
    ("Damage Pcnt [0..1]", 0x08),
    ("Maximum Hit Points", 0x0C),
    ("DefenseBonus (0-1)", 0x10),
    ("HitpointsBonus (0-1)", 0x14),
    ("Attack Start Time (%)", 0x3C),
    ("dMaxRange (+-)", 0x48),
    ("StopRange (m)", 0x4C),
    ("Attack Immune Targets", 0x5C),
    ("dMaxRange (+-)", 0x68),
    ("Attack Immune Targets", 0x74),
];

/// Resolves a combat/AI resource field to its byte offset (first match wins).
pub fn overlord1_combat_byte_offset(name: &str) -> Option<usize> {
    OVERLORD1_COMBAT_BYTE_FIELDS
        .iter()
        .find(|(field, _)| *field == name)
        .map(|(_, offset)| *offset)
}

/// Resolves an Overlord 1 editor field name to its struct word index.
pub fn overlord1_combat_field_index(name: &str) -> Option<usize> {
    OVERLORD1_COMBAT_FIELDS
        .iter()
        .find(|(field, _)| *field == name)
        .map(|(_, index)| *index)
}

/// Overlord 1 material field names → **byte** offsets in the material struct,
/// observed in the three editor builders `FUN_0048f990` (DiffuseOnly),
/// `FUN_00487fe0` (WeaponFull) and `FUN_00486330` (Banner/Helmet variant).
///
/// Unlike [`OVERLORD1_COMBAT_FIELDS`] these are byte offsets, not word indices.
/// `Reflection Map` and `Pulse Curve Power` both use `0x98` in different
/// material classes, so an offset alone is not a unique class-independent key.
pub const OVERLORD1_MATERIAL_FIELDS: &[(&str, usize)] = &[
    ("Diffuse Texture", 0x54),
    ("Blend Mode", 0x90),
    ("Blend Value", 0x94),
    ("Pulse Curve Power (1.0-32.0)", 0x98),
    ("Reflection Mask", 0xd0),
    ("Reflection Map", 0x98),
];

/// Resolves an Overlord 1 material editor field name to its byte offset.
pub fn overlord1_material_field_offset(name: &str) -> Option<usize> {
    OVERLORD1_MATERIAL_FIELDS
        .iter()
        .find(|(field, _)| *field == name)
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
        assert_eq!(
            overlord1_material_field_offset("Specular Power (1.0-64.0)"),
            None
        );
    }
}
