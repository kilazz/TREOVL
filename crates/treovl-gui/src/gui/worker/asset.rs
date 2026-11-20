//! Execution of the asset commands: inspecting, exporting, importing and saving.

use crate::gui::commands::AssetCmd;
use crate::gui::worker::BackgroundWorker;
use crate::gui::worker::inspectors;
use treovl_core::engine::assets::codec::{EntityV2Fields, entity_fields_to_v2};
use treovl_core::engine::assets::sniffer::AssetKind;
use treovl_core::engine::container::validator::{
    build_tag_tree, format_report, tag_tree_dump, validate_container,
};
use treovl_core::engine::service;

impl AssetCmd {
    pub(crate) fn execute(self, worker: &mut BackgroundWorker) {
        match self {
            AssetCmd::ValidateChunk { chunk_path } => match std::fs::read(&chunk_path) {
                Ok(data) => match validate_container(&data) {
                    Some(report) => worker
                        .logger
                        .log(&format_report(&report, &chunk_path.to_string_lossy())),
                    None => worker.logger.log("[!] Validate: not a typed container"),
                },
                Err(e) => worker
                    .logger
                    .log(&format!("[!] Validate read error: {}", e)),
            },
            AssetCmd::DumpTagTree {
                chunk_path,
                out_path,
            } => match std::fs::read(&chunk_path) {
                Ok(data) => match build_tag_tree(&data) {
                    Some(tree) => match std::fs::write(&out_path, tag_tree_dump(&tree, None)) {
                        Ok(()) => worker
                            .logger
                            .log(&format!("[+] Tag tree written to {:?}", out_path)),
                        Err(e) => worker
                            .logger
                            .log(&format!("[!] Tag tree write error: {}", e)),
                    },
                    None => worker
                        .logger
                        .log("[!] Dump tag tree: not a typed container"),
                },
                Err(e) => worker
                    .logger
                    .log(&format!("[!] Tag tree read error: {}", e)),
            },
            AssetCmd::SelectAsset {
                filtered_index,
                path,
                kind,
            } => {
                inspectors::handle_select_asset(
                    &worker.ui_handle,
                    &worker.state,
                    &worker.logger,
                    &mut worker.gpu_renderer,
                    filtered_index,
                    &path,
                    kind,
                );
            }

            AssetCmd::ExportDds {
                chunk_path,
                out_path,
            } => worker.log_service(
                service::export_texture(&chunk_path, &out_path),
                |_| format!("[+] Texture exported to: {:?}", out_path),
                |e| format!("[!] DDS export error: {}", e),
            ),

            AssetCmd::ImportDds {
                chunk_path,
                in_path,
            } => worker.log_service(
                service::import_texture(&chunk_path, &in_path),
                |_| format!("[+] Chunk {:?} updated with new DDS.", chunk_path),
                |e| format!("[!] DDS replacement error: {}", e),
            ),

            AssetCmd::ExportWav {
                chunk_path,
                out_path,
            } => worker.log_service(
                service::export_audio(&chunk_path, &out_path),
                |_| format!("[+] Audio exported to: {:?}", out_path),
                |e| format!("[!] Audio export error: {}", e),
            ),

            AssetCmd::ImportWav {
                chunk_path,
                in_path,
            } => worker.log_service(
                service::import_audio(&chunk_path, &in_path),
                |_| format!("[+] Audio chunk {:?} updated.", chunk_path),
                |e| format!("[!] Audio import error: {}", e),
            ),

            AssetCmd::ExportMesh {
                chunk_path,
                out_path,
                is_glb,
            } => worker.log_service(
                service::export_mesh(&chunk_path, &out_path, is_glb),
                |stats| {
                    let kind = if is_glb { "glTF" } else { "OBJ" };
                    format!(
                        "[+] {} exported: {:?} ({} verts, {} tris, skinned: {})",
                        kind, out_path, stats.vertex_count, stats.triangle_count, stats.is_skinned
                    )
                },
                |e| format!("[!] Mesh export error: {}", e),
            ),

            AssetCmd::ImportMesh {
                chunk_path,
                in_path,
                is_glb,
            } => worker.log_service(
                service::import_mesh(&chunk_path, &in_path, is_glb),
                |_| {
                    let kind = if is_glb { ".glb" } else { "OBJ" };
                    format!(
                        "[+] Mesh chunk {:?} rebuilt from {} (Skinning preserved)",
                        chunk_path, kind
                    )
                },
                |e| format!("[!] Mesh import error: {}", e),
            ),

            AssetCmd::ExportTerrain {
                chunk_path,
                out_path,
                is_glb,
            } => worker.log_service(
                service::export_terrain(&chunk_path, &out_path, is_glb),
                |(v_count, tri_count)| {
                    let ext = if is_glb { "glTF" } else { "OBJ" };
                    format!(
                        "[+] Terrain {} exported: {:?} ({} vertices, {} triangles)",
                        ext, out_path, v_count, tri_count
                    )
                },
                |e| format!("[!] Terrain export error: {}", e),
            ),

            AssetCmd::ExportCollisionGlb {
                chunk_path,
                out_path,
            } => worker.log_service(
                service::export_collision_glb(&chunk_path, &out_path),
                |size| {
                    format!(
                        "[+] 3D Collision exported to glTF (.glb): {:?} ({} bytes)",
                        out_path, size
                    )
                },
                |e| format!("[!] 3D Collision GLB export error: {}", e),
            ),

            AssetCmd::ImportCollisionGlb {
                chunk_path,
                in_path,
            } => worker.log_service(
                service::import_collision_glb(&chunk_path, &in_path),
                |_| {
                    format!(
                        "[+] Collision chunk {:?} updated from 3D .glb boxes.",
                        chunk_path
                    )
                },
                |e| format!("[!] 3D Collision GLB import error: {}", e),
            ),

            AssetCmd::ExportLua {
                chunk_path,
                out_path,
            } => worker.log_service(
                service::export_lua(&chunk_path, &out_path),
                |_| format!("[+] Lua bytecode exported: {:?}", out_path),
                |e| format!("[!] Lua export error: {}", e),
            ),

            AssetCmd::ImportLua {
                chunk_path,
                in_path,
            } => worker.log_service(
                service::import_lua(&chunk_path, &in_path),
                |_| format!("[+] Lua chunk {:?} updated.", chunk_path),
                |e| format!("[!] Lua import error: {}", e),
            ),

            AssetCmd::ExportAnimGlb {
                chunk_path,
                out_path,
            } => worker.log_service(
                service::export_anim_glb(&chunk_path, &out_path),
                |_| format!("[+] Animation timeline exported to glTF: {:?}", out_path),
                |e| format!("[!] Animation GLB export error: {}", e),
            ),

            AssetCmd::ExportAnimJson {
                chunk_path,
                out_path,
            } => worker.log_service(
                service::export_anim_json(&chunk_path, &out_path),
                |_| format!("[+] Animation keyframes exported to JSON: {:?}", out_path),
                |e| format!("[!] Animation JSON export error: {}", e),
            ),

            AssetCmd::SaveMaterial {
                chunk_path,
                json_data,
            } => worker.log_save(
                "Material",
                format!("[+] Material chunk {:?} updated.", chunk_path),
                service::save_asset(AssetKind::Material, &chunk_path, json_data.as_bytes()),
            ),

            AssetCmd::SaveUI {
                chunk_path,
                json_data,
            } => worker.log_save(
                "UI",
                format!("[+] UI layout chunk {:?} updated.", chunk_path),
                service::save_asset(AssetKind::UI, &chunk_path, json_data.as_bytes()),
            ),

            AssetCmd::SaveObject {
                chunk_path,
                json_data,
            } => worker.log_save(
                "Object",
                format!("[+] 3D Object entity chunk {:?} updated.", chunk_path),
                service::save_asset(AssetKind::Object, &chunk_path, json_data.as_bytes()),
            ),

            AssetCmd::SaveCharacter {
                chunk_path,
                json_data,
            } => worker.log_save(
                "Character",
                format!("[+] Character chunk {:?} updated.", chunk_path),
                service::save_asset(AssetKind::Character, &chunk_path, json_data.as_bytes()),
            ),

            AssetCmd::SaveAttachment {
                chunk_path,
                json_data,
            } => worker.log_save(
                "Attachment",
                format!("[+] Attachment chunk {:?} updated.", chunk_path),
                service::save_asset(AssetKind::Attachment, &chunk_path, json_data.as_bytes()),
            ),

            AssetCmd::SaveTerrainPalette {
                chunk_path,
                json_data,
            } => worker.log_save(
                "Terrain Palette",
                format!("[+] Terrain Palette chunk {:?} updated.", chunk_path),
                service::save_asset(AssetKind::TerrainPalette, &chunk_path, json_data.as_bytes()),
            ),

            AssetCmd::SaveEnvironment {
                chunk_path,
                json_data,
            } => worker.log_save(
                "Environment",
                format!("[+] Environment chunk {:?} updated.", chunk_path),
                service::save_asset(AssetKind::Environment, &chunk_path, json_data.as_bytes()),
            ),

            AssetCmd::SaveM8ld {
                chunk_path,
                json_data,
            } => worker.log_save(
                "M8ld",
                format!("[+] Level Map Logic (.8ld) {:?} updated.", chunk_path),
                service::save_asset(AssetKind::M8ldMap, &chunk_path, json_data.as_bytes()),
            ),

            AssetCmd::SaveUiSprite {
                chunk_path,
                json_data,
            } => worker.log_save(
                "UI Sprite",
                format!("[+] UI Sprite Collection {:?} updated.", chunk_path),
                service::save_asset(AssetKind::UiSprite, &chunk_path, json_data.as_bytes()),
            ),

            AssetCmd::SaveDta {
                chunk_path,
                json_data,
            } => worker.log_save(
                "DTA",
                format!("[+] Lighting Set (.dta) {:?} updated.", chunk_path),
                service::save_asset(AssetKind::Dta, &chunk_path, json_data.as_bytes()),
            ),

            AssetCmd::SaveVpk {
                chunk_path,
                json_data,
            } => worker.log_save(
                "VPK",
                format!("[+] Voice Package (.debug-vpk) {:?} updated.", chunk_path),
                service::save_asset(AssetKind::VoicePackage, &chunk_path, json_data.as_bytes()),
            ),

            AssetCmd::SaveCharacterFromForm => worker.save_character_from_form(),
            AssetCmd::SaveAttachmentFromForm => worker.save_attachment_from_form(),
        }
    }
}

impl BackgroundWorker {
    /// Runs a service call and logs either the success or the failure message.
    fn log_service<T, E: std::fmt::Display>(
        &self,
        result: Result<T, E>,
        ok: impl FnOnce(T) -> String,
        err: impl FnOnce(E) -> String,
    ) {
        match result {
            Ok(value) => self.logger.log(&ok(value)),
            Err(e) => self.logger.log(&err(e)),
        }
    }

    /// Logs the outcome of writing the edited JSON back into a chunk.
    fn log_save(&self, label: &str, ok_msg: String, result: Result<(), anyhow::Error>) {
        match result {
            Ok(_) => self.logger.log(&ok_msg),
            Err(e) => self.logger.log(&format!("[!] {} save error: {}", label, e)),
        }
    }

    /// Applies the character property form to the active asset and saves it.
    fn save_character_from_form(&mut self) {
        let ui_h = self.ui_handle.clone();
        let logger = self.logger.clone();
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(ui) = ui_h.upgrade() {
                let path_str = ui.get_active_file_path().to_string();
                if path_str.is_empty() {
                    return;
                }
                let path = std::path::PathBuf::from(&path_str);
                let json_str = ui.get_mat_json_text().to_string();
                let mut char_actor: treovl_core::engine::assets::character::CharacterActorJson =
                    match serde_json::from_str(&json_str) {
                        Ok(c) => c,
                        Err(e) => {
                            logger.log(&format!("[!] JSON parse error on form save: {}", e));
                            return;
                        }
                    };


                if let Some(ref mut attrs) = char_actor.combat_attributes {
                    attrs.base_health = Some(ui.get_form_char_health());
                    attrs.move_speed_scale = Some(ui.get_form_char_speed());
                    attrs.aggro_range = Some(ui.get_form_char_aggro());
                    attrs.perception_radius = Some(ui.get_form_char_perception());
                    attrs.damage_multiplier = Some(ui.get_form_char_damage_mult());
                    attrs.can_swim = Some(ui.get_form_char_can_swim());
                }

                if let Some(ref mut flags) = char_actor.actor_flags {
                    flags.casts_dynamic_shadows = ui.get_form_char_shadows();
                    flags.can_be_targeted = ui.get_form_char_targetable();
                    flags.ragdoll_on_death = ui.get_form_char_ragdoll();
                }

                let name = ui.get_form_char_name().to_string();
                let tag = ui.get_form_char_tag().to_string();
                let model_object_path = ui.get_form_model_object_path().to_string();
                let model_name = ui.get_form_model_name().to_string();
                if let Ok(updated_json) = serde_json::to_string_pretty(&char_actor) {
                    let fields = EntityV2Fields {
                        character_name: Some(name),
                        resource_tag: Some(tag),
                        model_object_path: Some(model_object_path),
                        model_name: Some(model_name),
                        socket_offsets: Vec::new(),
                    };
                    let updated_json = entity_fields_to_v2(&updated_json, &fields);
                    ui.set_mat_json_text(updated_json.clone().into());
                    match service::save_asset(AssetKind::Character, &path, updated_json.as_bytes())
                    {
                        Ok(_) => {
                            logger.log(&format!("[+] Character properties saved for {:?}", path))
                        }
                        Err(e) => {
                            logger.log(&format!("[!] Error saving character properties: {}", e))
                        }
                    }
                }
            }
        });
    }

    /// Applies the attachment property form to the active asset and saves it.
    fn save_attachment_from_form(&mut self) {
        let ui_h = self.ui_handle.clone();
        let logger = self.logger.clone();
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(ui) = ui_h.upgrade() {
                let path_str = ui.get_active_file_path().to_string();
                if path_str.is_empty() {
                    return;
                }
                let path = std::path::PathBuf::from(&path_str);
                let json_str = ui.get_mat_json_text().to_string();
                let mut item_att: treovl_core::engine::assets::attachment::ItemAttachmentJson =
                    match serde_json::from_str(&json_str) {
                        Ok(i) => i,
                        Err(e) => {
                            logger.log(&format!("[!] JSON parse error on form save: {}", e));
                            return;
                        }
                    };

                item_att.item_name = ui.get_form_item_name().to_string();
                item_att.mesh_package = ui.get_form_item_mesh_pkg().to_string();
                item_att.submesh_name = ui.get_form_item_submesh().to_string();
                item_att.sound_bank = ui.get_form_item_sound_bank().to_string();
                item_att.socket.mount_point = ui.get_form_item_mount_point().to_string();
                item_att.flags.is_pickable = ui.get_form_item_pickable();
                item_att.flags.cast_shadows = ui.get_form_item_shadows();
                item_att.flags.drop_physics = ui.get_form_item_physics();

                if let Some(ref mut w) = item_att.weapon_config {
                    w.damage_multiplier = Some(ui.get_form_item_damage());
                    w.attack_range = Some(ui.get_form_item_range());
                    w.speed_modifier = Some(ui.get_form_item_speed_mod());
                }

                if let Ok(updated_json) = serde_json::to_string_pretty(&item_att) {
                    ui.set_mat_json_text(updated_json.clone().into());
                    match service::save_asset(AssetKind::Attachment, &path, updated_json.as_bytes())
                    {
                        Ok(_) => {
                            logger.log(&format!("[+] Attachment properties saved for {:?}", path))
                        }
                        Err(e) => {
                            logger.log(&format!("[!] Error saving attachment properties: {}", e))
                        }
                    }
                }
            }
        });
    }
}
