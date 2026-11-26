pub struct ExtractedObject {
    pub entity: ObjectEntityJson,
    pub bones: Vec<FullObjectBoneJson>,
}

use anyhow::{Context, Result, bail};

use crate::engine::assets::object::builder::ObjectEntityBuilder;
use crate::engine::assets::object::ids::ObjectTypeId;
use crate::engine::assets::object::model::*;
use crate::engine::assets::object::physics::*;
use crate::engine::assets::object::placement::*;
use crate::engine::assets::{parse_chunk_elements, parse_typed_container};
pub fn export_object(data: &[u8]) -> Result<ExtractedObject> {
    if data.len() < 5 {
        bail!("Chunk data too short to be an Object Entity container.");
    }

    let direct_type = u32::from_le_bytes(data[0..4].try_into()?);
    let hi = direct_type >> 8;
    let is_door = hi == 0x004650;
    let is_known_object = matches!(
        direct_type,
        0x0041004B
            | 0x00464621
            | 0x00464661
            | 0x00464669
            | 0x00464665
            | 0x00462103
            | 0x00462107
            | 0x00464181
            | 0x00464681
    ) || is_door
        || hi == 0x004646
        || hi == 0x004640
        || hi == 0x004621;

    let (raw_type_id, elements) = if is_known_object {
        parse_typed_container(data)?
    } else {
        let (_, root_elements) = parse_chunk_elements(data)?;
        let mut found_payload: Option<Vec<u8>> = None;
        let mut found_type = 0x00464621;

        for (_, chunk_bytes) in &root_elements {
            if chunk_bytes.len() >= 4 {
                let t = u32::from_le_bytes(chunk_bytes[0..4].try_into().unwrap_or_default());
                let t_hi = t >> 8;
                if matches!(
                    t,
                    0x0041004B
                        | 0x00464621
                        | 0x00464661
                        | 0x00464669
                        | 0x00464665
                        | 0x00462103
                        | 0x00462107
                        | 0x00464181
                        | 0x00464681
                ) || t_hi == 0x004650
                    || t_hi == 0x004646
                    || t_hi == 0x004640
                    || t_hi == 0x004621
                {
                    found_type = t;
                    found_payload = Some(chunk_bytes.clone());
                    break;
                }
            }
            if let Ok((_, inner_elems)) = parse_chunk_elements(chunk_bytes) {
                for (_, ic) in inner_elems {
                    if ic.len() >= 4 {
                        let t = u32::from_le_bytes(ic[0..4].try_into().unwrap_or_default());
                        let t_hi = t >> 8;
                        if matches!(
                            t,
                            0x0041004B
                                | 0x00464621
                                | 0x00464661
                                | 0x00464669
                                | 0x00464665
                                | 0x00462103
                                | 0x00462107
                                | 0x00464181
                                | 0x00464681
                        ) || t_hi == 0x004650
                            || t_hi == 0x004646
                            || t_hi == 0x004640
                            || t_hi == 0x004621
                        {
                            found_type = t;
                            found_payload = Some(ic.clone());
                            break;
                        }
                    }
                }
            }
            if found_payload.is_some() {
                break;
            }
        }

        let payload =
            found_payload.context("Failed to locate inner Object typed container payload")?;
        let (_, elems) = parse_typed_container(&payload)?;
        (found_type, elems)
    };

    let type_id = ObjectTypeId::from(raw_type_id);
    let is_placement_object = matches!(
        type_id,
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

    let mut builder = ObjectEntityBuilder {
        entity: ObjectEntityJson {
            _engine_metadata: ObjectEngineMetadataJson {
                type_id_hex: format!("{:08X}", raw_type_id),
                type_id: Some(raw_type_id),
                class_name: Some(format!("{:?}", type_id)),
                raw_fallbacks: Vec::new(),
            },
            ..Default::default()
        },
        bones: Vec::new(),
        type_id,
        pl_material_id: 2,
        pl_is_enabled: true,
        pl_casts_shadows: false,
        pl_can_be_carried: true,
        pl_entity_handle: None,
        pl_group_count: None,
        pl_state_count: None,
        pl_default_state: None,
        pl_trigger_active: None,
        pl_stance_id: None,
        pl_interaction_flags: None,
        pl_secondary_flags: None,
        pl_flags_hex: None,
        pl_unknown_44: None,
        pl_padding_301: None,
    };

    for (id, chunk) in elements {
        builder
            .parse_chunk(id, &chunk)
            .with_context(|| format!("Failed to parse Object Chunk ID {}", id))?;
    }

    if builder
        .entity
        .ragdoll_bone_groups
        .iter()
        .all(|g| g.bone_ids.is_empty())
    {
        let ids = parse_bone_ids_from_tail(data);
        if !ids.is_empty() {
            for group in &mut builder.entity.ragdoll_bone_groups {
                group.bone_ids = ids.clone();
                group.bone_names = ids
                    .iter()
                    .filter_map(|id| builder.bones.get(*id as usize).map(|b| b.name.clone()))
                    .collect();
            }
        }
    }

    if is_placement_object {
        builder.entity.placement_config = Some(PlacementConfigJson {
            physics_material_id: builder.pl_material_id,
            is_enabled: builder.pl_is_enabled,
            casts_shadows: builder.pl_casts_shadows,
            can_be_carried: builder.pl_can_be_carried,
            entity_handle: builder.pl_entity_handle,
            group_count: builder.pl_group_count,
            state_count: builder.pl_state_count,
            default_state: builder.pl_default_state,
            trigger_active: builder.pl_trigger_active,
            stance_id: builder.pl_stance_id,
            interaction_flags: builder.pl_interaction_flags,
            secondary_flags: builder.pl_secondary_flags,
            raw_flags_hex: builder.pl_flags_hex,
            unknown_44: builder.pl_unknown_44,
            padding_301: builder.pl_padding_301,
        });
    }

    Ok(ExtractedObject {
        entity: builder.entity,
        bones: builder.bones,
    })
}

/// Moves the extracted skeleton into the entity before it is serialized.
///
/// `export_object` keeps bones in `ExtractedObject::bones`, but `ObjectEntityJson`
/// skips an empty `bones` vector. Every JSON export must go through here or the
/// skeleton silently disappears (the GLB still carries it, which hides the bug).
pub fn object_json_with_bones(mut extracted: ExtractedObject) -> ObjectEntityJson {
    extracted.entity.bones = extracted.bones;
    extracted.entity
}

pub fn export_object_to_json(data: &[u8]) -> Result<String> {
    let entity = object_json_with_bones(export_object(data)?);
    serde_json::to_string_pretty(&entity).map_err(|e| anyhow::anyhow!(e))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shipped_unparsed_chunks_export_and_roundtrip() {
        for path in [
            "E:/Games/SteamLibrary/steamapps/common/Overlord/Resources/zzzzzzzz/game/Character Fallen Knight/data/0/31/21/0/chunk_0090_id0x0.bin",
            "E:/Games/SteamLibrary/steamapps/common/Overlord/Resources/zzzzzzzz/game/Structures Fake_Tower/data/0/34/21/2/chunk_0303_id0x2.bin",
            "E:/Games/SteamLibrary/steamapps/common/Overlord/Resources/zzzzzzzz/game/Character Female Peasant/data/0/31/21/5/chunk_0300_id0x5.bin",
        ] {
            let Ok(data) = std::fs::read(path) else {
                continue;
            };
            let sniffed = crate::engine::assets::sniffer::sniff_asset(&data, "chunk");
            assert_eq!(
                sniffed.kind,
                crate::engine::assets::sniffer::AssetKind::Object
            );
            let json = export_object_to_json(&data).expect(path);
            let rebuilt =
                crate::engine::assets::object::import::import_object_from_json_with_baseline(
                    &json,
                    crate::engine::format::Endian::Little,
                    Some(&data),
                )
                .expect(path);
            assert_eq!(rebuilt, data, "byte-exact roundtrip for {path}");
        }
    }

    #[test]
    fn object_json_keeps_the_skeleton() {
        let extracted = ExtractedObject {
            entity: ObjectEntityJson::default(),
            bones: vec![FullObjectBoneJson {
                id: 0,
                name: "Root".into(),
                bone_id: 0,
                parent_index: -1,
                first_child_index: 1,
                next_sibling_index: -1,
                aux_id: 0,
                translation: [0.0, 0.0, 0.0],
                rotation_quat: [0.0, 0.0, 0.0, 1.0],
                transform_matrix: None,
            }],
        };

        let entity = object_json_with_bones(extracted);
        assert_eq!(entity.bones.len(), 1);
        assert_eq!(entity.bones[0].name, "Root");
        assert_eq!(entity.bones[0].parent_index, -1);
    }
}
