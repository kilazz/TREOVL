use slint::{ModelRc, VecModel};

use super::InspectorContext;
use crate::gui::ActiveMeshPreview;
use crate::gui::worker::render;
use treovl_core::engine::assets::character::export_character;
use treovl_core::engine::assets::sniffer::AssetKind;
use treovl_core::engine::project;
pub(super) fn inspect_object_or_character(ctx: &mut InspectorContext, kind: AssetKind) {
    let (proj_dir, display_name) = {
        let st = ctx.state.lock();
        let dname = st
            .project
            .all_ui_items
            .get(ctx.filtered_index as usize)
            .map(|it| it.display_name.to_string())
            .unwrap_or_default();
        (st.project.current_proj_dir.clone(), dname)
    };

    let stem = ctx.path.file_stem().unwrap_or_default().to_string_lossy();
    let (composite_submeshes, has_composite) =
        project::build_composite_mesh_assembly(&stem, proj_dir.as_deref());

    let mut char_opt = None;
    let json = if kind == AssetKind::Character {
        if let Ok(extracted) = export_character(ctx.bytes, &stem) {
            if let Some(ref handle) = extracted.character.entity_handle {
                ctx.logger.log(&format!(
                    "[*] Recognized Map Entity UID: {}#{} (Handle: {})",
                    handle.domain_tag, handle.uid, handle.raw_hex
                ));
            }
            char_opt = Some(extracted.character.clone());
            let plain = serde_json::to_string_pretty(&extracted.character).unwrap_or_default();
            treovl_core::engine::assets::codec::enrich_with_schema(&plain, ctx.bytes)
        } else {
            String::new()
        }
    } else if let Ok(extracted) = treovl_core::engine::assets::object::export_object(ctx.bytes) {
        if let Some(ref handle) = extracted.entity.entity_handle {
            ctx.logger.log(&format!(
                "[*] Recognized Map Entity UID: {}#{} (Handle: {})",
                handle.domain_tag, handle.uid, handle.raw_hex
            ));
        }
        let plain = serde_json::to_string_pretty(&extracted.entity).unwrap_or_default();
        treovl_core::engine::assets::codec::enrich_with_schema(&plain, ctx.bytes)
    } else {
        String::new()
    };

    let clips = project::discover_body_animations(&display_name, &stem, proj_dir.as_deref());
    let has_clips = !clips.is_empty();

    let mut clip_names: Vec<slint::SharedString> = Vec::new();
    clip_names.push("0: [REST POSE / BIND POSE]".into());
    for (i, c) in clips.iter().enumerate() {
        clip_names.push(format!("{}: {} ({:.2}s)", i + 1, c.name, c.duration_seconds).into());
    }

    let discovered_rigs = project::discover_all_project_rigs(
        composite_submeshes
            .first()
            .map(|s| s.bones.as_slice())
            .unwrap_or(&[]),
        proj_dir.as_deref(),
    );
    let has_rigs = !discovered_rigs.is_empty();

    let mut rig_names: Vec<slint::SharedString> = Vec::new();
    for (i, r) in discovered_rigs.iter().enumerate() {
        rig_names.push(format!("{}: {}", i + 1, r.name).into());
    }

    let active_kind_id = kind.to_ui_kind_id();
    let v2f = treovl_core::engine::assets::codec::entity_fields_from_v2(&json);

    if has_composite && !composite_submeshes.is_empty() {
        let mut preview = ActiveMeshPreview {
            submeshes: composite_submeshes,
            is_composite: true,
            composite_name: stem.to_string(),
            available_clips: clips,
            available_facefx_clips: Vec::new(),
            current_clip_index: None,
            current_facefx_clip_index: None,
            play_facefx_with_body: false,
            available_rigs: discovered_rigs,
            current_rig_index: if has_rigs { Some(0) } else { None },
            current_time_seconds: 0.0,
            is_playing: false,
            playback_speed: 1.0,
        };
        let cam = render::center_camera_for_preview(ctx.state, &preview);

        {
            let mut st = ctx.state.lock();
            st.selection.active_mesh = Some(preview.clone());
        }

        render::evaluate_and_render_animated_frame(
            ctx.ui_handle,
            ctx.state,
            ctx.gpu_renderer,
            &mut preview,
            &cam,
        );

        let ui_h = ctx.ui_handle.clone();
        let p_str = ctx.path_str.to_string();
        let filtered_index = ctx.filtered_index;
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(ui) = ui_h.upgrade() {
                ui.set_selected_index(filtered_index);
                ui.set_active_file_path(p_str.into());
                ui.set_active_kind_id(active_kind_id);
                ui.set_mat_json_text(json.into());

                if let Some(ref char_data) = char_opt {
                    ui.set_form_char_name(
                        v2f.character_name
                            .clone()
                            .or_else(|| Some(char_data.character_name.clone()))
                            .unwrap_or_default()
                            .into(),
                    );
                    ui.set_form_char_tag(
                        v2f.resource_tag
                            .clone()
                            .or_else(|| char_data.resource_tag.clone())
                            .unwrap_or_default()
                            .into(),
                    );
                    if let Some(ref a) = char_data.combat_attributes {
                        ui.set_form_char_health(a.base_health.unwrap_or(100.0));
                        ui.set_form_char_speed(a.move_speed_scale.unwrap_or(1.0));
                        ui.set_form_char_aggro(a.aggro_range.unwrap_or(15.0));
                        ui.set_form_char_perception(a.perception_radius.unwrap_or(20.0));
                        ui.set_form_char_damage_mult(a.damage_multiplier.unwrap_or(1.0));
                        ui.set_form_char_faction_id(a.faction_id.unwrap_or(0) as i32);
                        ui.set_form_char_can_swim(a.can_swim.unwrap_or(false));
                    }
                    if let Some(ref f) = char_data.actor_flags {
                        ui.set_form_char_shadows(f.casts_dynamic_shadows);
                        ui.set_form_char_targetable(f.can_be_targeted);
                        ui.set_form_char_ragdoll(f.ragdoll_on_death);
                    }
                    {
                        let obj = v2f.model_object_path.clone().or_else(|| {
                            char_data
                                .model_binding
                                .as_ref()
                                .map(|mb| mb.object_path.clone())
                        });
                        let name = v2f.model_name.clone().or_else(|| {
                            char_data
                                .model_binding
                                .as_ref()
                                .map(|mb| mb.model_name.clone())
                        });
                        ui.set_form_model_object_path(obj.unwrap_or_default().into());
                        ui.set_form_model_name(name.unwrap_or_default().into());
                    }
                    if let Some(socket) = char_data.socket_offsets.first() {
                        ui.set_form_socket_name(socket.socket_name.clone().into());
                        ui.set_form_socket_tx(socket.translation[0]);
                        ui.set_form_socket_ty(socket.translation[1]);
                        ui.set_form_socket_tz(socket.translation[2]);
                        ui.set_form_socket_qx(socket.rotation_quat[0]);
                        ui.set_form_socket_qy(socket.rotation_quat[1]);
                        ui.set_form_socket_qz(socket.rotation_quat[2]);
                        ui.set_form_socket_qw(socket.rotation_quat[3]);
                    }
                }

                ui.set_has_mesh(true);
                ui.set_has_composite_available(true);
                ui.set_is_composite_active(true);
                ui.set_has_rigs(has_rigs);
                ui.set_available_rigs(ModelRc::from(std::rc::Rc::new(VecModel::from(rig_names))));
                ui.set_selected_rig_idx(0);
                ui.set_has_animations(has_clips);
                ui.set_is_anim_playing(false);
                ui.set_available_animations(ModelRc::from(std::rc::Rc::new(VecModel::from(
                    clip_names,
                ))));
                ui.set_selected_anim_idx(0);
                ui.set_anim_duration(0.0);
                ui.set_anim_current_time(0.0);
            }
        });
    } else {
        let ui_h = ctx.ui_handle.clone();
        let p_str = ctx.path_str.to_string();
        let filtered_index = ctx.filtered_index;
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(ui) = ui_h.upgrade() {
                ui.set_selected_index(filtered_index);
                ui.set_active_file_path(p_str.into());
                ui.set_active_kind_id(active_kind_id);
                ui.set_mat_json_text(json.into());

                if let Some(ref char_data) = char_opt {
                    ui.set_form_char_name(
                        v2f.character_name
                            .clone()
                            .or_else(|| Some(char_data.character_name.clone()))
                            .unwrap_or_default()
                            .into(),
                    );
                    ui.set_form_char_tag(
                        v2f.resource_tag
                            .clone()
                            .or_else(|| char_data.resource_tag.clone())
                            .unwrap_or_default()
                            .into(),
                    );
                    if let Some(ref a) = char_data.combat_attributes {
                        ui.set_form_char_health(a.base_health.unwrap_or(100.0));
                        ui.set_form_char_speed(a.move_speed_scale.unwrap_or(1.0));
                        ui.set_form_char_aggro(a.aggro_range.unwrap_or(15.0));
                        ui.set_form_char_perception(a.perception_radius.unwrap_or(20.0));
                        ui.set_form_char_damage_mult(a.damage_multiplier.unwrap_or(1.0));
                        ui.set_form_char_faction_id(a.faction_id.unwrap_or(0) as i32);
                        ui.set_form_char_can_swim(a.can_swim.unwrap_or(false));
                    }
                    if let Some(ref f) = char_data.actor_flags {
                        ui.set_form_char_shadows(f.casts_dynamic_shadows);
                        ui.set_form_char_targetable(f.can_be_targeted);
                        ui.set_form_char_ragdoll(f.ragdoll_on_death);
                    }
                    {
                        let obj = v2f.model_object_path.clone().or_else(|| {
                            char_data
                                .model_binding
                                .as_ref()
                                .map(|mb| mb.object_path.clone())
                        });
                        let name = v2f.model_name.clone().or_else(|| {
                            char_data
                                .model_binding
                                .as_ref()
                                .map(|mb| mb.model_name.clone())
                        });
                        ui.set_form_model_object_path(obj.unwrap_or_default().into());
                        ui.set_form_model_name(name.unwrap_or_default().into());
                    }
                    if let Some(socket) = char_data.socket_offsets.first() {
                        ui.set_form_socket_name(socket.socket_name.clone().into());
                        ui.set_form_socket_tx(socket.translation[0]);
                        ui.set_form_socket_ty(socket.translation[1]);
                        ui.set_form_socket_tz(socket.translation[2]);
                        ui.set_form_socket_qx(socket.rotation_quat[0]);
                        ui.set_form_socket_qy(socket.rotation_quat[1]);
                        ui.set_form_socket_qz(socket.rotation_quat[2]);
                        ui.set_form_socket_qw(socket.rotation_quat[3]);
                    }
                }

                ui.set_has_composite_available(false);
                ui.set_has_animations(false);
                ui.set_has_rigs(false);
            }
        });
    }
}

pub(super) fn inspect_attachment(ctx: &InspectorContext) {
    let json = treovl_core::engine::assets::attachment::export_attachment_to_json(ctx.bytes)
        .unwrap_or_default();
    let item_opt: Option<treovl_core::engine::assets::attachment::ItemAttachmentJson> =
        serde_json::from_str(&json).ok();

    let ui_h = ctx.ui_handle.clone();
    let p_str = ctx.path_str.to_string();
    let filtered_index = ctx.filtered_index;
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(ui) = ui_h.upgrade() {
            ui.set_selected_index(filtered_index);
            ui.set_active_file_path(p_str.into());
            ui.set_active_kind_id(AssetKind::Attachment.to_ui_kind_id());
            ui.set_mat_json_text(json.into());

            if let Some(ref item) = item_opt {
                ui.set_form_item_name(item.item_name.clone().into());
                ui.set_form_item_mesh_pkg(item.mesh_package.clone().into());
                ui.set_form_item_submesh(item.submesh_name.clone().into());
                ui.set_form_item_sound_bank(item.sound_bank.clone().into());
                ui.set_form_item_mount_point(item.socket.mount_point.clone().into());
                ui.set_form_item_pickable(item.flags.is_pickable);
                ui.set_form_item_shadows(item.flags.cast_shadows);
                ui.set_form_item_physics(item.flags.drop_physics);
                if let Some(ref w) = item.weapon_config {
                    ui.set_form_item_damage(w.damage_multiplier.unwrap_or(1.0));
                    ui.set_form_item_range(w.attack_range.unwrap_or(2.5));
                    ui.set_form_item_speed_mod(w.speed_modifier.unwrap_or(1.0));
                }
            }

            ui.set_has_animations(false);
            ui.set_has_rigs(false);
        }
    });
}
