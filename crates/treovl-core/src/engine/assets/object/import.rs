pub fn import_object_from_json(json_str: &str) -> Result<Vec<u8>> {
    import_object_from_json_with_endian(json_str, Endian::Little)
}

use anyhow::{Context, Result};

use crate::engine::assets::build_typed_container_with_endian;
use crate::engine::assets::object::ids::ObjectTypeId;
use crate::engine::assets::object::model::*;
use crate::engine::assets::object::physics::*;
use crate::engine::assets::object::placement::*;
use crate::engine::format::Endian;
pub fn import_object_from_json_with_endian(json_str: &str, endian: Endian) -> Result<Vec<u8>> {
    import_object_from_json_with_baseline(json_str, endian, None)
}

pub fn import_object_from_json_with_baseline(
    json_str: &str,
    endian: Endian,
    baseline: Option<&[u8]>,
) -> Result<Vec<u8>> {
    // An unchanged export must reproduce the original bytes exactly. The
    // generic rebuild cannot guarantee that for every hand-authored layout,
    // so compare the editable payload (ignoring engine metadata added by the
    // schema enricher) with a fresh export of the baseline first.
    if let Some(baseline) = baseline
        && let Ok(original) = crate::engine::assets::object::export::export_object_to_json(baseline)
    {
        let strip_metadata = |text: &str| -> Option<serde_json::Value> {
            let mut value: serde_json::Value = serde_json::from_str(text).ok()?;
            if let Some(obj) = value.as_object_mut() {
                obj.remove("_engine_metadata");
            }
            Some(value)
        };
        if strip_metadata(json_str).is_some_and(|edited| {
            strip_metadata(&original).is_some_and(|original| edited == original)
        }) {
            return Ok(baseline.to_vec());
        }
    }

    let parsed: ObjectEntityJson = serde_json::from_str(json_str)?;
    let raw_type_id = u32::from_str_radix(&parsed._engine_metadata.type_id_hex, 16)
        .context("Invalid TypeID hex in Object JSON metadata")?;
    let type_id = ObjectTypeId::from(raw_type_id);

    let is_door = type_id == ObjectTypeId::DoorController;
    let is_point_light = type_id == ObjectTypeId::PointLight;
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

    let mut elements = Vec::new();

    let get_fallback = |id: u32| -> Option<Vec<u8>> {
        parsed
            ._engine_metadata
            .raw_fallbacks
            .iter()
            .find(|fb| fb.id == id)
            .and_then(|fb| hex::decode(&fb.hex).ok())
    };

    if let Some(ref tag) = parsed.group_tag {
        elements.push((20, endian.write_length_prefixed_string(tag)));
    } else if let Some(raw) = get_fallback(20) {
        elements.push((20, raw));
    }

    if let Some(ref name) = parsed.entity_name {
        elements.push((21, endian.write_length_prefixed_string(name)));
        if is_placement_object {
            elements.push((25, endian.write_length_prefixed_string(name)));
        }
    } else {
        if let Some(raw) = get_fallback(21) {
            elements.push((21, raw));
        }
        if let Some(raw) = get_fallback(25) {
            elements.push((25, raw));
        }
    }

    if is_door {
        let pl = parsed.placement_config.as_ref();
        let enabled = pl.is_none_or(|p| p.is_enabled);

        let handle_val = if let Some(ref h) = parsed.entity_handle {
            let tag_byte = h.domain_tag.as_bytes().first().copied().unwrap_or(b'M');
            (tag_byte as u32) << 24 | (h.uid & 0x00FF_FFFF)
        } else if let Some(raw_h) = pl.and_then(|p| p.raw_flags_hex.as_ref()) {
            let clean = raw_h
                .trim()
                .trim_start_matches("0x")
                .trim_start_matches("0X");
            u32::from_str_radix(clean, 16).unwrap_or(0x4D00_0001)
        } else {
            0x4D00_0001
        };
        elements.push((22, endian.u32_to_bytes(handle_val).to_vec()));

        elements.push((23, vec![if enabled { 1 } else { 0 }]));

        let stance = pl.and_then(|p| p.stance_id).unwrap_or(0);
        elements.push((28, vec![stance]));

        if let Some(raw) = get_fallback(29) {
            elements.push((29, raw));
        } else {
            elements.push((
                29,
                vec![1, 40, 0, 2, 40, 0, 43, 4, 1, 1, 0, 0, 0, 1, 1, 0, 0, 0, 0],
            ));
        }

        elements.push((33, vec![1, 1, 0, 0]));
        elements.push((34, vec![0]));
        elements.push((36, vec![0]));

        if let Some(ref stand) = parsed.stand_model {
            elements.push((
                50,
                build_simple_model_binding(&stand.object_path, &stand.model_name, endian),
            ));
        } else if let Some(raw) = get_fallback(50) {
            elements.push((50, raw));
        }

        let sc = pl.and_then(|p| p.state_count).unwrap_or(2);
        elements.push((55, endian.u32_to_bytes(sc).to_vec()));

        if let Some(raw) = get_fallback(70) {
            elements.push((70, raw));
        }

        let def_s = pl.and_then(|p| p.default_state).unwrap_or(1);
        elements.push((71, endian.u32_to_bytes(def_s).to_vec()));

        for i in 80..=87 {
            if let Some(raw) = get_fallback(i) {
                elements.push((i, raw));
            } else {
                elements.push((i, vec![3, 10, 0, 11, 1, 13, 5, 0, 1, 1, 0, 0, 0]));
            }
        }

        for i in 90..=97 {
            if let Some(raw) = get_fallback(i) {
                elements.push((i, raw));
            } else {
                elements.push((
                    i,
                    vec![
                        6, 20, 0, 21, 1, 22, 2, 24, 6, 25, 7, 26, 8, 0, 0, 1, 1, 0, 0, 0, 0, 0,
                    ],
                ));
            }
        }

        if let Some(ref col) = parsed.open_collision_model {
            elements.push((100, build_subcontainer_model_binding(col, endian)));
        } else if let Some(raw) = get_fallback(100) {
            elements.push((100, raw));
        }

        if let Some(ref col) = parsed.closed_collision_model {
            elements.push((101, build_subcontainer_model_binding(col, endian)));
        } else if let Some(raw) = get_fallback(101) {
            elements.push((101, raw));
        }

        for i in 102..=107 {
            if let Some(raw) = get_fallback(i) {
                elements.push((i, raw));
            } else {
                elements.push((
                    i,
                    vec![
                        6, 20, 0, 21, 1, 22, 2, 24, 6, 25, 7, 26, 8, 0, 0, 1, 1, 0, 0, 0, 0, 0,
                    ],
                ));
            }
        }
    } else if is_point_light {
        let pl = parsed.placement_config.as_ref();
        let enabled = pl.is_none_or(|p| p.is_enabled);

        let handle_val = if let Some(ref h) = parsed.entity_handle {
            let tag_byte = h.domain_tag.as_bytes().first().copied().unwrap_or(b'M');
            (tag_byte as u32) << 24 | (h.uid & 0x00FF_FFFF)
        } else if let Some(raw_h) = pl.and_then(|p| p.raw_flags_hex.as_ref()) {
            let clean = raw_h
                .trim()
                .trim_start_matches("0x")
                .trim_start_matches("0X");
            u32::from_str_radix(clean, 16).unwrap_or(0x4D00_0001)
        } else {
            0x4D00_0001
        };
        elements.push((22, endian.u32_to_bytes(handle_val).to_vec()));

        elements.push((23, vec![if enabled { 1 } else { 0 }]));

        let stance = pl.and_then(|p| p.stance_id).unwrap_or(1);
        elements.push((28, vec![stance]));

        if let Some(raw) = get_fallback(29) {
            elements.push((29, raw));
        } else {
            elements.push((
                29,
                vec![
                    1, 40, 0, 2, 40, 0, 43, 4, 1, 1, 0, 0, 0, 1, 20, 0, 0, 0, 0, 0, 0, 0, 0x3F, 0,
                    0, 0, 0, 0,
                ],
            ));
        }

        if let Some(ref stand) = parsed.stand_model {
            elements.push((
                31,
                build_simple_model_binding(&stand.object_path, &stand.model_name, endian),
            ));
        } else if let Some(raw) = get_fallback(31) {
            elements.push((31, raw));
        }

        elements.push((41, vec![1, 1, 0, 0]));
        elements.push((42, vec![2, 0x1E, 0, 0x23, 1, 0, 0, 0, 0, 0, 1, 1, 0, 0]));
        elements.push((45, vec![2, 0, 0, 0]));
        elements.push((
            46,
            endian
                .u32_to_bytes(pl.map(|p| p.physics_material_id).unwrap_or(2176))
                .to_vec(),
        ));

        if let Some(ref light) = parsed.point_light {
            elements.push((70, super::model::build_point_light_params(light, endian)));
        } else if let Some(raw) = get_fallback(70) {
            elements.push((70, raw));
        }
    } else if is_placement_object {
        let pl = parsed.placement_config.as_ref();
        let mat_id = pl.map(|p| p.physics_material_id).unwrap_or(2);
        let enabled = pl.is_none_or(|p| p.is_enabled);
        let carry = pl.is_none_or(|p| p.can_be_carried);
        let shadows = pl.is_none_or(|p| p.casts_shadows);

        let handle_val = if let Some(ref h) = parsed.entity_handle {
            let tag_byte = h.domain_tag.as_bytes().first().copied().unwrap_or(b'M');
            let mut mask = (tag_byte as u32) << 24 | (h.uid & 0x00FF_FFFF);
            if shadows {
                mask |= 0x2000_0000;
            }
            mask
        } else if let Some(raw_h) = pl.and_then(|p| p.raw_flags_hex.as_ref()) {
            let clean = raw_h
                .trim()
                .trim_start_matches("0x")
                .trim_start_matches("0X");
            let mut mask = u32::from_str_radix(clean, 16).unwrap_or(0x4D00_0001);
            if shadows {
                mask |= 0x2000_0000;
            } else {
                mask &= !0x2000_0000;
            }
            mask
        } else {
            0x4D00_0001
        };
        elements.push((22, endian.u32_to_bytes(handle_val).to_vec()));

        elements.push((23, vec![if enabled { 1 } else { 0 }]));

        if let Some(count) = pl.and_then(|p| p.group_count) {
            elements.push((26, endian.u32_to_bytes(count).to_vec()));
        }

        let stance = pl.and_then(|p| p.stance_id).unwrap_or(0);
        elements.push((28, vec![stance]));

        if carry {
            elements.push((29, vec![1, 40, 0, 3, 40, 0, 43, 4, 44, 5, 1, 1, 0, 0, 0, 1]));
        } else {
            elements.push((29, vec![0u8]));
        }

        if type_id == ObjectTypeId::LogicMarker {
            if let Some(ref stand) = parsed.stand_model {
                elements.push((
                    31,
                    build_simple_model_binding(&stand.object_path, &stand.model_name, endian),
                ));
            } else if let Some(raw) = get_fallback(31) {
                elements.push((31, raw));
            }

            let trig_act = pl.and_then(|p| p.trigger_active).unwrap_or(true);
            elements.push((43, vec![if trig_act { 1 } else { 0 }]));

            if let Some(ref le) = parsed.logic_event_link {
                let mut sub_elems =
                    vec![(20, endian.write_length_prefixed_string(&le.target_event))];
                if let Some(h) = le.linked_environment_handle {
                    let hex_bytes = endian
                        .u32_to_bytes(0x4D00_0000 | (h & 0x00FF_FFFF))
                        .to_vec();
                    sub_elems.push((19, hex_bytes));
                } else if let Some(ref hex_str) = le.raw_hex_id
                    && let Ok(b) = hex::decode(hex_str)
                {
                    sub_elems.push((19, b));
                }
                let chunk_50 = crate::engine::assets::build_chunk_from_elements_with_endian(
                    false, &sub_elems, endian,
                );
                elements.push((50, chunk_50));
            } else if let Some(raw) = get_fallback(50) {
                elements.push((50, raw));
            }

            if let Some(raw) = get_fallback(45) {
                elements.push((45, raw));
            } else {
                let flag_45 = pl
                    .and_then(|p| p.secondary_flags.as_ref())
                    .and_then(|h| hex::decode(h).ok())
                    .unwrap_or_else(|| vec![1, 1, 0, 0]);
                elements.push((45, flag_45));
            }
        } else {
            if let Some(ref stand) = parsed.stand_model {
                elements.push((
                    31,
                    build_simple_model_binding(&stand.object_path, &stand.model_name, endian),
                ));
            } else if let Some(raw) = get_fallback(31) {
                elements.push((31, raw));
            }

            elements.push((38, vec![1u8]));

            let flag_41 = pl
                .and_then(|p| p.interaction_flags.as_ref())
                .and_then(|h| hex::decode(h).ok())
                .unwrap_or_else(|| vec![1, 1, 0, 0]);
            elements.push((41, flag_41));

            let flag_45 = pl
                .and_then(|p| p.secondary_flags.as_ref())
                .and_then(|h| hex::decode(h).ok())
                .unwrap_or_else(|| vec![1, 1, 0, 0]);
            elements.push((45, flag_45));
        }

        if let Some(ref placed) = parsed.placed_object {
            elements.push((42, build_placed_object(placed, endian)));
        } else if let Some(raw) = get_fallback(42) {
            elements.push((42, raw));
        }

        if let Some(val) = pl.and_then(|p| p.unknown_44) {
            elements.push((44, vec![val]));
        } else if let Some(raw) = get_fallback(44) {
            elements.push((44, raw));
        } else {
            elements.push((44, vec![0u8]));
        }

        elements.push((46, endian.u32_to_bytes(mat_id).to_vec()));

        if let Some(offset) = parsed.placement_offset {
            elements.push((300, super::model::build_placement_offset(offset, endian)));
        } else if let Some(raw) = get_fallback(300) {
            elements.push((300, raw));
        } else {
            elements.push((
                300,
                super::model::build_placement_offset([0.0, 0.5, 0.0], endian),
            ));
        }

        if let Some(val) = pl.and_then(|p| p.padding_301) {
            elements.push((301, vec![val]));
        } else if let Some(raw) = get_fallback(301) {
            elements.push((301, raw));
        } else {
            elements.push((301, vec![0u8]));
        }
    } else {
        if !parsed.mesh_bindings.is_empty() {
            let chunk_30 = rebuild_mesh_material_bindings(&parsed.mesh_bindings, endian)?;
            elements.push((30, chunk_30));
        } else if let Some(raw) = get_fallback(30) {
            elements.push((30, raw));
        }

        if let Some(s) = parsed.scale {
            elements.push((32, write_scale_vector(s, endian)));
        } else if let Some(raw) = get_fallback(32) {
            elements.push((32, raw));
        }

        if !parsed.bones.is_empty() {
            let chunk_33 = rebuild_full_bones_container(&parsed.bones, endian)?;
            elements.push((33, chunk_33));
        } else if let Some(raw) = get_fallback(33) {
            elements.push((33, raw));
        } else {
            elements.push((33, vec![0u8]));
        }

        if let Some(ref bbox) = parsed.bounding_box {
            elements.push((34, rebuild_bounding_box(bbox, endian)));
        } else if let Some(raw) = get_fallback(34) {
            elements.push((34, raw));
        }

        if !parsed.ragdoll_bone_groups.is_empty() {
            let chunk_35 = rebuild_ragdoll_bone_groups(&parsed.ragdoll_bone_groups, endian)?;
            elements.push((35, chunk_35));
        } else if let Some(raw) = get_fallback(35) {
            elements.push((35, raw));
        }

        if let Some(ref anim) = parsed.default_animation {
            elements.push((36, rebuild_animation_linkage(anim, endian)));
        } else if let Some(raw) = get_fallback(36) {
            elements.push((36, raw));
        } else {
            elements.push((36, vec![0u8]));
        }

        if let Some(ref phys) = parsed.physics_state {
            elements.push((37, rebuild_physics_state(phys, endian)));
        } else if let Some(raw) = get_fallback(37) {
            elements.push((37, raw));
        }
    }

    if parsed.has_sentinel_terminator {
        elements.push((19, vec![0xFF, 0xFF, 0xFF, 0xFF]));
    }

    if !parsed.attachments.is_empty() {
        elements.push((1, rebuild_attachment_slots(&parsed.attachments, endian)));
    } else if let Some(raw) = get_fallback(1) {
        elements.push((1, raw));
    } else {
        elements.push((1, vec![0u8]));
    }

    for fb in &parsed._engine_metadata.raw_fallbacks {
        if let Ok(raw) = hex::decode(&fb.hex) {
            elements.push((fb.id, raw));
        }
    }

    // Preserve the elements we do not model, and prefer the baseline bytes for the
    // elements whose rebuild shrank them, so that nothing is lost on a round trip.
    if let Some(baseline) = baseline {
        let owned: std::collections::HashSet<u32> = elements.iter().map(|(id, _)| *id).collect();
        if let Ok((_, baseline_elements)) = crate::engine::assets::parse_typed_container(baseline) {
            for (id, bytes) in &baseline_elements {
                if !owned.contains(id) {
                    elements.push((*id, bytes.clone()));
                }
            }
            for (id, baseline_bytes) in &baseline_elements {
                if let Some((_, modelled_bytes)) = elements.iter_mut().find(|(i, _)| *i == *id)
                    && modelled_bytes.len() < baseline_bytes.len()
                {
                    *modelled_bytes = baseline_bytes.clone();
                }
            }
        }
    }

    // The stored container table is ordered by offset, which is not always
    // the same as id order (300/301 can precede 31, sentinels come last).
    // Preserving the baseline order keeps unmodified chunks byte identical.
    if let Some(baseline) = baseline
        && let Ok((_, baseline_elements)) =
            crate::engine::assets::parse_typed_container(baseline)
    {
        let order: Vec<u32> = baseline_elements.iter().map(|(id, _)| *id).collect();
        elements.sort_by_key(|(id, _)| {
            order
                .iter()
                .position(|original| original == id)
                .unwrap_or(usize::MAX)
        });
    } else {
        elements.sort_by_key(|&(id, _)| id);
    }
    Ok(build_typed_container_with_endian(
        raw_type_id,
        &elements,
        endian,
    ))
}
