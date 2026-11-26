use anyhow::Result;

use crate::engine::assets::handle::{EntityHandleJson, parse_entity_handle};
use crate::engine::assets::object::ids::{ObjectChunkId, ObjectTypeId};
use crate::engine::assets::object::model::ComponentParser;
use crate::engine::assets::object::model::*;
use crate::engine::assets::object::physics::*;
use crate::engine::assets::object::placement::*;
use crate::engine::assets::parse_chunk_elements;
pub struct ObjectEntityBuilder {
    pub entity: ObjectEntityJson,
    pub bones: Vec<FullObjectBoneJson>,
    pub type_id: ObjectTypeId,
    pub pl_material_id: u32,
    pub pl_is_enabled: bool,
    pub pl_casts_shadows: bool,
    pub pl_can_be_carried: bool,
    pub pl_entity_handle: Option<EntityHandleJson>,
    pub pl_group_count: Option<u32>,
    pub pl_state_count: Option<u32>,
    pub pl_default_state: Option<u32>,
    pub pl_trigger_active: Option<bool>,
    pub pl_stance_id: Option<u8>,
    pub pl_interaction_flags: Option<String>,
    pub pl_secondary_flags: Option<String>,
    pub pl_flags_hex: Option<String>,
    pub pl_unknown_44: Option<u8>,
    pub pl_padding_301: Option<u8>,
}

impl ComponentParser for ObjectEntityBuilder {
    fn parse_chunk(&mut self, id: u32, chunk: &[u8]) -> Result<()> {
        let chunk_id = ObjectChunkId::from(id);

        let is_door = self.type_id == ObjectTypeId::DoorController;
        let is_point_light = self.type_id == ObjectTypeId::PointLight;
        let is_placement_object = matches!(
            self.type_id,
            ObjectTypeId::PlacementObject
                | ObjectTypeId::SoundMarker
                | ObjectTypeId::PushableWheel1
                | ObjectTypeId::PushableWheel2
                | ObjectTypeId::LogicMarker
                | ObjectTypeId::PointLight
                | ObjectTypeId::MinionGate
                | ObjectTypeId::UpgradePortal
                | ObjectTypeId::DoorController
                | ObjectTypeId::LightMarker
                | ObjectTypeId::Mechanism
        );

        match chunk_id {
            ObjectChunkId::GroupTag => {
                self.entity.group_tag = crate::engine::format::read_length_prefixed_string(chunk);
            }
            ObjectChunkId::EntityName => {
                if self.entity.entity_name.is_none() {
                    self.entity.entity_name =
                        crate::engine::format::read_length_prefixed_string(chunk);
                }
            }
            ObjectChunkId::DisplayName => {
                if let Some(s) = crate::engine::format::read_length_prefixed_string(chunk) {
                    self.entity.entity_name = Some(s);
                }
            }
            ObjectChunkId::Flags => {
                if chunk.len() >= 4 {
                    let mask = u32::from_le_bytes(chunk[0..4].try_into().unwrap_or_default());
                    let handle = parse_entity_handle(mask);
                    if handle.is_some() {
                        self.entity.entity_handle = handle.clone();
                        self.pl_entity_handle = handle;
                    }
                    if is_placement_object {
                        self.pl_casts_shadows = (mask & 0x2000_0000) != 0;
                        self.pl_flags_hex = Some(format!("0x{:08X}", mask));
                    }
                }
            }
            ObjectChunkId::Enabled => {
                if is_placement_object && !chunk.is_empty() {
                    self.pl_is_enabled = chunk[0] != 0;
                }
            }
            ObjectChunkId::GroupCount26 => {
                if is_placement_object && chunk.len() >= 4 {
                    self.pl_group_count = Some(u32::from_le_bytes(
                        chunk[0..4].try_into().unwrap_or_default(),
                    ));
                }
            }
            ObjectChunkId::StanceId => {
                if is_placement_object && !chunk.is_empty() {
                    self.pl_stance_id = Some(chunk[0]);
                }
            }
            ObjectChunkId::CanBeCarried => {
                if is_placement_object {
                    self.pl_can_be_carried = chunk.len() >= 4 && chunk[0] != 0;
                }
            }
            ObjectChunkId::StandModel => {
                if is_placement_object {
                    self.entity.stand_model = parse_simple_model_binding(chunk);
                }
            }
            ObjectChunkId::Scale => {
                self.entity.scale = Some(read_scale_vector(chunk)?);
            }
            ObjectChunkId::Bones => {
                if !is_empty_container(chunk) && !is_door {
                    self.bones = parse_full_bones_container(chunk);
                }
            }
            ObjectChunkId::BoundingBox => {
                if !is_door {
                    self.entity.bounding_box = parse_bounding_box(chunk);
                }
            }
            ObjectChunkId::InteractionActions41 => {
                if is_placement_object {
                    let acts = parse_interaction_actions_safe(chunk);
                    if !acts.is_empty() {
                        self.entity.interaction_actions.extend(acts);
                    } else if self.type_id == ObjectTypeId::LogicMarker {
                        self.entity.stand_model = parse_simple_model_binding(chunk);
                    } else {
                        self.pl_interaction_flags = Some(hex::encode_upper(chunk));
                    }
                }
            }
            ObjectChunkId::PlacedObject => {
                if is_placement_object {
                    self.entity.placed_object = parse_placed_object(chunk);
                }
            }
            ObjectChunkId::TriggerActive => {
                if self.type_id == ObjectTypeId::LogicMarker && !chunk.is_empty() {
                    self.pl_trigger_active = Some(chunk[0] != 0);
                }
            }
            ObjectChunkId::Unknown44 => {
                if is_placement_object && !chunk.is_empty() {
                    self.pl_unknown_44 = Some(chunk[0]);
                }
            }
            ObjectChunkId::SecondaryFlags => {
                if is_placement_object {
                    self.pl_secondary_flags = Some(hex::encode_upper(chunk));
                }
            }
            ObjectChunkId::MaterialId => {
                if is_placement_object && chunk.len() >= 4 {
                    self.pl_material_id =
                        u32::from_le_bytes(chunk[0..4].try_into().unwrap_or_default());
                }
            }
            ObjectChunkId::LogicEventLink => {
                if self.type_id == ObjectTypeId::LogicMarker {
                    if let Ok((_, sub_elems)) = parse_chunk_elements(chunk) {
                        let mut target_event = String::new();
                        let mut raw_hex_id = None;
                        let mut linked_environment_handle = None;

                        for (sid, sdata) in sub_elems {
                            if sid == 20 {
                                if let Some(s) =
                                    crate::engine::format::read_length_prefixed_string(&sdata)
                                {
                                    target_event = s;
                                }
                            } else if sid == 19 {
                                raw_hex_id = Some(hex::encode_upper(&sdata));
                                if sdata.len() >= 4 {
                                    let val = u32::from_le_bytes(
                                        sdata[0..4].try_into().unwrap_or_default(),
                                    );
                                    if let Some(h) = parse_entity_handle(val) {
                                        linked_environment_handle = Some(h.uid);
                                    }
                                }
                            }
                        }
                        if !target_event.is_empty() {
                            self.entity.logic_event_link = Some(LogicEventLinkJson {
                                target_event,
                                raw_hex_id,
                                linked_environment_handle,
                            });
                        }
                    }
                } else if is_door {
                    self.entity.stand_model = parse_simple_model_binding(chunk);
                }
            }
            ObjectChunkId::DoorStateCount => {
                if is_door && chunk.len() >= 4 {
                    self.pl_state_count = Some(u32::from_le_bytes(
                        chunk[0..4].try_into().unwrap_or_default(),
                    ));
                }
            }
            ObjectChunkId::PointLightParams => {
                if is_door {
                    self.entity.door_states = parse_door_states(chunk);
                } else if is_point_light {
                    self.entity.point_light = Some(super::model::parse_point_light_params(chunk)?);
                } else {
                    let acts = parse_interaction_actions_safe(chunk);
                    if !acts.is_empty() {
                        self.entity.interaction_actions.extend(acts);
                    } else {
                        self.entity
                            ._engine_metadata
                            .raw_fallbacks
                            .push(RawFallbackComponentJson {
                                id,
                                reason: "Unmapped component".into(),
                                hex: hex::encode_upper(chunk),
                            });
                    }
                }
            }
            ObjectChunkId::DoorDefaultState => {
                if is_door && chunk.len() >= 4 {
                    self.pl_default_state = Some(u32::from_le_bytes(
                        chunk[0..4].try_into().unwrap_or_default(),
                    ));
                } else {
                    let acts = parse_interaction_actions_safe(chunk);
                    if !acts.is_empty() {
                        self.entity.interaction_actions.extend(acts);
                    }
                }
            }
            ObjectChunkId::InteractionActions72
            | ObjectChunkId::InteractionActions73
            | ObjectChunkId::InteractionActions74
            | ObjectChunkId::InteractionActions75 => {
                if is_placement_object {
                    let acts = parse_interaction_actions_safe(chunk);
                    if !acts.is_empty() {
                        self.entity.interaction_actions.extend(acts);
                    }
                }
            }
            ObjectChunkId::OpenCollision => {
                if is_door {
                    self.entity.open_collision_model = parse_subcontainer_model_binding(chunk);
                }
            }
            ObjectChunkId::ClosedCollision => {
                if is_door {
                    self.entity.closed_collision_model = parse_subcontainer_model_binding(chunk);
                }
            }
            ObjectChunkId::PlacementOffset => {
                if is_placement_object {
                    if let Ok(offset) = super::model::parse_placement_offset(chunk) {
                        self.entity.placement_offset = Some(offset);
                    } else {
                        // Some shipped placement objects store a one-byte
                        // placeholder instead of the full 15-byte vector.
                        // Keep it verbatim so import can restore it exactly.
                        self.entity
                            ._engine_metadata
                            .raw_fallbacks
                            .push(RawFallbackComponentJson {
                                id: 300,
                                reason: "Unparsed placement offset".into(),
                                hex: hex::encode_upper(chunk),
                            });
                    }
                }
            }
            ObjectChunkId::Padding301 => {
                if is_placement_object && !chunk.is_empty() {
                    self.pl_padding_301 = Some(chunk[0]);
                }
            }
            ObjectChunkId::Terminator => {
                self.entity.has_sentinel_terminator = true;
            }
            ObjectChunkId::MeshBindings => {
                self.entity.mesh_bindings = parse_mesh_material_bindings(chunk);
            }
            ObjectChunkId::RagdollBones => {
                if !is_empty_container(chunk) {
                    self.entity.ragdoll_bone_groups = parse_ragdoll_bone_groups(chunk, &self.bones);
                }
            }
            ObjectChunkId::DefaultAnimation => {
                if !is_empty_container(chunk) {
                    self.entity.default_animation = parse_animation_linkage(chunk);
                }
            }
            ObjectChunkId::PhysicsState => {
                if chunk.len() == 16 {
                    self.entity.physics_state = parse_physics_state(chunk);
                }
            }
            ObjectChunkId::Attachments60
            | ObjectChunkId::Attachments86
            | ObjectChunkId::Attachments128 => {}
            ObjectChunkId::AttachmentSlots => {
                self.entity.attachments = parse_attachment_slots(chunk);
            }
            ObjectChunkId::Unknown(_) => {
                let acts = parse_interaction_actions_safe(chunk);
                if !acts.is_empty() {
                    self.entity.interaction_actions.extend(acts);
                } else {
                    self.entity
                        ._engine_metadata
                        .raw_fallbacks
                        .push(RawFallbackComponentJson {
                            id,
                            reason: "Unmapped component".into(),
                            hex: hex::encode_upper(chunk),
                        });
                }
            }
        }
        Ok(())
    }
}
