use treovl_core::engine::assets::sniffer::AssetKind;

use super::InspectorContext;
pub(super) fn inspect_animation(ctx: &InspectorContext) {
    let mut info = String::new();
    if let Ok(clip) = treovl_core::engine::assets::animation::parse_animation_clip(ctx.bytes) {
        info = format!(
            "Clip: {} | Rig: {} | {:.1} FPS | Duration: {:.3}s | Tracks: {}",
            clip.name,
            clip.target_rig,
            clip.frame_rate,
            clip.duration_seconds,
            clip.bone_tracks.len()
        );
    }
    let json = treovl_core::engine::assets::animation::export_animation_to_json(ctx.bytes)
        .unwrap_or_default();
    let ui_h = ctx.ui_handle.clone();
    let p_str = ctx.path_str.to_string();
    let filtered_index = ctx.filtered_index;
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(ui) = ui_h.upgrade() {
            ui.set_selected_index(filtered_index);
            ui.set_active_file_path(p_str.into());
            ui.set_active_kind_id(AssetKind::Animation.to_ui_kind_id());
            ui.set_mesh_info(info.into());
            ui.set_mat_json_text(json.into());
            ui.set_has_animations(false);
            ui.set_has_rigs(false);
        }
    });
}
