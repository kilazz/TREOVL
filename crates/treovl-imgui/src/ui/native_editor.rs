//! Native chunk/element editor tab.
use dear_imgui_rs::Ui;

use super::*;
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_native_editor(
    ui: &Ui,
    leaves: &[NativeLeaf],
    filter: &mut String,
    leaf: Option<&treovl_core::engine::container::native_edit::NativeLeaf>,
    selected_native: &mut Option<usize>,
    element_hex: &mut String,
    element_msg: &mut String,
    mono_font: Option<dear_imgui_rs::FontId>,
    on_open_leaf: &dyn Fn(usize),
    on_apply_element: &dyn Fn(usize, String),
    on_restore_element: &dyn Fn(usize),
) {
    // Tree (top half)
    ui.text("Leaves (click to open):");
    ui.input_text("##native_filter", filter).build();
    ui.child_window("NativeTree")
        .size([0.0, 180.0])
        .border(true)
        .build(ui, || {
            let f = filter.to_lowercase();
            for (idx, leaf_entry) in leaves.iter().enumerate() {
                if !f.is_empty()
                    && !leaf_entry.name.to_lowercase().contains(&f)
                    && !leaf_entry.path.to_lowercase().contains(&f)
                {
                    continue;
                }
                let indent = "  ".repeat(leaf_entry.depth.min(10));
                // Several sibling chunks share the same display label.
                let _id_token = ui.push_id(idx as i32);
                if ui
                    .selectable_config(&format!("{}{}", indent, leaf_entry.name))
                    .selected(*selected_native == Some(idx))
                    .build()
                {
                    *selected_native = Some(idx);
                    on_open_leaf(idx);
                }
            }
        });

    ui.separator();
    if let Some(leaf) = leaf {
        ui.text(format!(
            "{} ({} bytes)",
            leaf.chunk_rel_path.rsplit('/').next().unwrap_or(""),
            leaf.bytes.len()
        ));
        ui.text(format!(
            "type={:?} container={}",
            leaf.type_id
                .map(|t| format!("0x{t:08X}"))
                .unwrap_or_default(),
            leaf.is_container
        ));
        if !element_msg.is_empty() {
            ui.text_colored(theme::accent::GREEN, element_msg);
        }
        ui.separator();
        for (eidx, el) in leaf.elements.iter().enumerate() {
            let label = format!("[{}] id=0x{:02X} size={}", eidx, el.id, el.raw.len());
            if ui
                .selectable_config(&label)
                .selected(*selected_native == Some(eidx) && !element_hex.is_empty())
                .build()
            {
                // Show raw hex in the editor box without re-opening a leaf.
                *element_hex = el
                    .raw
                    .iter()
                    .map(|b| format!("{b:02X}"))
                    .collect::<Vec<_>>()
                    .join(" ");
            }
        }
        ui.separator();
        ui.text("Element hex (space-separated bytes):");
        let _font = mono_font.map(|f| ui.push_font(f));
        ui.input_text_multiline("##element_hex", element_hex, [0.0, 80.0])
            .build();
        drop(_font);
        if let Some(sel) = *selected_native {
            if ui.button("Apply element") {
                on_apply_element(sel, element_hex.clone());
            }
            ui.same_line();
            if ui.button("Restore element") {
                on_restore_element(sel);
            }
        }
    } else {
        ui.text("No leaf opened. Click a leaf in the tree above.");
    }
}
