//! Export of the character actor container into the JSON model.
//!
//! The chunk id to field mapping is split by subject: identity, attributes, timings,
//! state, equipment, behaviour and the embedded payloads. Each group only knows about
//! the ids it owns.

mod attributes;
mod behavior;
mod breakable;
mod embedded;
mod equipment;
mod identity;
mod state;
mod timings;

use anyhow::{Context, Result, bail};

use super::actor::types::*;
use super::breakable::BreakablePropsConfigJson;
/// The result of decoding a character actor container.
pub struct ExtractedCharacter {
    pub character: CharacterActorJson,
    pub embedded_lua_source: Option<String>,
    pub embedded_lua_bytecode: Vec<u8>,
    pub embedded_facefx: Option<Vec<u8>>,
}
use crate::engine::assets::parse_typed_container;

/// Everything [`export_character`] pulls out of the chunk.
///
/// The fields keep their original defaults, so a chunk that does not mention something
/// still round trips to the same JSON as before.
pub(super) struct CharacterExport {
    pub character_name: String,
    pub resource_tag: Option<String>,
    pub entity_handle: Option<crate::engine::assets::handle::EntityHandleJson>,
    pub is_baby: Option<bool>,
    pub model_binding: Option<CharacterModelBinding>,
    pub collapse_target_model: Option<String>,
    pub facefx_actor: Option<String>,
    pub embedded_facefx_bytes: Option<Vec<u8>>,
    pub lifeforce_color: Option<String>,
    pub embedded_lua_script: Option<String>,
    pub embedded_lua_bytecode: Vec<u8>,
    pub animation_states: Vec<CharacterAnimStateJson>,
    pub ai_behaviors: Vec<String>,
    pub ai_actions: Vec<ActorAiActionJson>,
    pub ai_actions_discarded: Vec<DiscardedAiCandidate>,
    pub socket_offsets: Vec<ActorSocketOffsetJson>,
    pub transformations: Vec<CharacterTransformationJson>,
    pub effect_receptors: Vec<CharacterAttachmentReceptorJson>,
    pub minion_grapple_bones: Vec<String>,
    pub hold_offset: Option<[f32; 3]>,
    pub drop_sound: Option<String>,
    pub attributes: CharacterAttributesJson,
    pub flags: CharacterFlagsJson,
    pub raw_flags_hex_val: Option<String>,
    pub timings: CharacterCombatTimingsJson,
    pub knockback: Option<CharacterKnockbackJson>,
    pub state_and_rewards: CharacterStateAndRewardsJson,
    pub morph_params: CharacterMorphParamsJson,
    pub ragdoll_config: Option<ActorRagdollConfigJson>,
    pub collision_filter: Option<ActorCollisionFilterJson>,
    pub equipment: Option<CharacterEquipmentJson>,
    pub equipment_loadout: Option<FullEquipmentLoadoutJson>,
    pub armor_tier_customizations: Vec<ArmorTierMeshBindingJson>,
    pub armor_tint_palette: Vec<String>,
    pub unmapped_raw_blocks: Vec<RawCharacterBlock>,
    pub brk_health: f32,
    pub brk_material_id: u32,
    pub brk_debris_count: usize,
    pub brk_sound_cue: u32,
    pub brk_trigger_collapse: bool,
    pub brk_spawn_particles: bool,
    pub brk_can_be_carried: bool,
    pub brk_center_offset: [f32; 3],
}

impl CharacterExport {
    fn new() -> Self {
        Self {
            character_name: String::from("Unnamed_Character"),
            resource_tag: None,
            entity_handle: None,
            is_baby: None,
            model_binding: None,
            collapse_target_model: None,
            facefx_actor: None,
            embedded_facefx_bytes: None,
            lifeforce_color: None,
            embedded_lua_script: None,
            embedded_lua_bytecode: Vec::new(),
            animation_states: Vec::new(),
            ai_behaviors: Vec::new(),
            ai_actions: Vec::new(),
            ai_actions_discarded: Vec::new(),
            socket_offsets: Vec::new(),
            transformations: Vec::new(),
            effect_receptors: Vec::new(),
            minion_grapple_bones: Vec::new(),
            hold_offset: None,
            drop_sound: None,
            attributes: CharacterAttributesJson::default(),
            flags: CharacterFlagsJson::default(),
            raw_flags_hex_val: None,
            timings: CharacterCombatTimingsJson::default(),
            knockback: None,
            state_and_rewards: CharacterStateAndRewardsJson::default(),
            morph_params: CharacterMorphParamsJson::default(),
            ragdoll_config: None,
            collision_filter: None,
            equipment: None,
            equipment_loadout: None,
            armor_tier_customizations: Vec::new(),
            armor_tint_palette: Vec::new(),
            unmapped_raw_blocks: Vec::new(),
            brk_health: 5.0,
            brk_material_id: 2,
            brk_debris_count: 8,
            brk_sound_cue: 112,
            brk_trigger_collapse: true,
            brk_spawn_particles: true,
            brk_can_be_carried: true,
            brk_center_offset: [0.0, 0.0, 0.0],
        }
    }
}

/// Values that stay constant for the whole export.
pub(super) struct ExportContext<'a> {
    pub type_id: u32,
    pub is_breakable: bool,
    pub elements: &'a [(u32, Vec<u8>)],
}

pub fn export_character(data: &[u8], _stem: &str) -> Result<ExtractedCharacter> {
    if data.len() < 5 {
        bail!("Data too short for a Character / Actor container");
    }

    let (type_id, elements) =
        parse_typed_container(data).context("Failed to parse Character typed container")?;

    let ctx = ExportContext {
        type_id,
        is_breakable: type_id == 0x00463018,
        elements: &elements,
    };

    let mut out = CharacterExport::new();

    for (id, chunk) in ctx.elements {
        let id = *id;
        match id {
            20 | 21 | 25 | 22 | 23 | 26 | 28 | 162 | 74 | 77 | 100 | 101 | 95 => {
                identity::apply(&mut out, &ctx, id, chunk);
            }
            46 | 61 | 62 | 64 | 65 | 66 | 75 | 78 | 79 | 80 | 81 | 82 | 83 | 84 | 85 | 87 | 89
            | 91 | 114 | 116 | 121 | 125 | 126 | 134 | 135 | 136 | 137 | 138 | 140 | 154 | 155
            | 164 | 305 | 306 | 307 | 308 => {
                attributes::apply(&mut out, &ctx, id, chunk);
            }
            110 | 119 | 127 | 131 | 132 | 133 | 142 | 143 | 144 => {
                timings::apply(&mut out, &ctx, id, chunk);
            }
            120 | 122 | 123 | 129 | 130 | 159 => {
                state::apply(&mut out, &ctx, id, chunk);
            }
            29 | 63 | 31 | 37 | 67 | 300 | 303 | 304 => {
                equipment::apply(&mut out, &ctx, id, chunk);
            }
            50 | 86 | 88 | 112 | 117 | 128 | 146 | 149 => {
                behavior::apply(&mut out, &ctx, id, chunk);
            }
            106 | 115 | 139 | 166 | 200 => {
                embedded::apply(&mut out, &ctx, id, chunk);
            }
            201..=203 => {
                breakable::apply(&mut out, &ctx, id, chunk);
            }
            70 if ctx.is_breakable && !chunk.is_empty() => {
                breakable::apply(&mut out, &ctx, id, chunk);
            }
            70 if ctx.type_id == 0x0046300D => {
                behavior::apply(&mut out, &ctx, id, chunk);
            }
            19 | 1 | 41 | 42 | 45 | 71 | 72 | 90 | 92 | 93 | 94 | 96 | 97 | 98 | 102 | 105
            | 111 | 118 | 124 | 147 | 148 | 152 | 153 | 161 | 167 | 301 => {}
            _ => {
                out.unmapped_raw_blocks.push(RawCharacterBlock {
                    id,
                    hex: hex::encode_upper(chunk),
                    decoded: serde_json::to_value(
                        crate::engine::container::schema::parse_single_value(chunk),
                    )
                    .ok(),
                });
            }
        }
    }

    let engine_class = match ctx.type_id {
        0x00463018 => "TREBreakable".to_string(),
        0x0046305B => "TRECaptiveObject".to_string(),
        0x0046300D => "TRECritter".to_string(),
        0x0046401C => "TREPlayerActor".to_string(),
        0x00464003 => "TREActor".to_string(),
        _ => "TREActorController".to_string(),
    };

    let metadata = CharacterEngineMetadataJson {
        type_id_hex: format!("{:08X}", ctx.type_id),
        type_id: Some(ctx.type_id),
        engine_class,
        raw_flags_hex: out.raw_flags_hex_val.clone(),
        raw_flags: out
            .raw_flags_hex_val
            .as_deref()
            .and_then(crate::engine::assets::raw_decode::decode_hex_flags),
        unmapped_raw_blocks: out.unmapped_raw_blocks,
    };

    let breakable_config = if ctx.is_breakable {
        out.attributes.base_health = Some(out.brk_health);
        Some(BreakablePropsConfigJson {
            base_health: out.brk_health,
            collapse_target_model: out.collapse_target_model.clone().unwrap_or_default(),
            physics_material_id: out.brk_material_id,
            debris_pieces_count: out.brk_debris_count,
            sound_cue_id: out.brk_sound_cue,
            trigger_collapse_on_hit: out.brk_trigger_collapse,
            spawn_debris_particles: out.brk_spawn_particles,
            can_be_carried: out.brk_can_be_carried,
            center_offset: out.brk_center_offset,
        })
    } else {
        None
    };

    let embedded_lua_source = out.embedded_lua_script.clone();

    let character = CharacterActorJson {
        _engine_metadata: metadata,
        character_name: out.character_name,
        resource_tag: out.resource_tag,
        entity_handle: out.entity_handle,
        is_baby: out.is_baby,
        model_binding: out.model_binding,
        breakable_config,
        collapse_target_model: if ctx.is_breakable {
            None
        } else {
            out.collapse_target_model
        },
        actor_flags: Some(out.flags),
        combat_attributes: Some(out.attributes),
        timing_parameters: Some(out.timings),
        knockback_parameters: out.knockback,
        state_and_rewards: Some(out.state_and_rewards),
        morph_parameters: Some(out.morph_params),
        hold_offset: out.hold_offset,
        drop_sound: out.drop_sound,
        ragdoll_config: out.ragdoll_config,
        collision_filter: out.collision_filter,
        equipment: out.equipment,
        equipment_loadout: out.equipment_loadout,
        facefx_actor: out.facefx_actor,
        embedded_facefx_file: None,
        lifeforce_color: out.lifeforce_color,
        lua_script_file: None,
        embedded_lua_script: out.embedded_lua_script,
        animation_states: out.animation_states,
        ai_behaviors: out.ai_behaviors,
        ai_actions: out.ai_actions,
        ai_actions_discarded: out.ai_actions_discarded,
        socket_offsets: out.socket_offsets,
        transformations: out.transformations,
        effect_receptors: out.effect_receptors,
        minion_grapple_bones: out.minion_grapple_bones,
        armor_tier_customizations: out.armor_tier_customizations,
        armor_tint_palette: out.armor_tint_palette,
        raw_customization_set_hex: None,
    };

    Ok(ExtractedCharacter {
        character,
        embedded_lua_source,
        embedded_lua_bytecode: out.embedded_lua_bytecode,
        embedded_facefx: out.embedded_facefx_bytes,
    })
}

pub fn export_character_to_json(data: &[u8], stem: &str) -> Result<String> {
    let extracted = export_character(data, stem)?;
    serde_json::to_string_pretty(&extracted.character).map_err(|e| anyhow::anyhow!(e))
}
