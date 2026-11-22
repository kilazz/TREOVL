//! Execution of native container-editor commands.
//!
//! The editor works straight on `data/**/*.bin` leaves: no JSON projection is
//! involved, and edits are marked as native so `pack` keeps them.

use std::path::{Path, PathBuf};

use slint::{ModelRc, VecModel};

use crate::ElementRow;
use crate::TreeRow;
use crate::gui::commands::NativeCmd;
use crate::gui::worker::BackgroundWorker;
use treovl_core::engine::container::native_edit::{
    open_leaf, restore_element, save_leaf, write_leaf_bytes,
};
use treovl_core::engine::container::node::PrpNode;
use treovl_core::engine::container::project::ProjectManifest;

impl NativeCmd {
    pub(crate) fn execute(self, worker: &mut BackgroundWorker) {
        match self {
            NativeCmd::RefreshTree => worker.refresh_native_tree(),
            NativeCmd::FilterTree { query } => worker.filter_native_tree(&query),
            NativeCmd::SelectTreeRow { index } => worker.select_native_tree(index),
            NativeCmd::SelectElement { index } => worker.select_native_element(index),
            NativeCmd::ApplyElement { hex } => worker.apply_native_element(&hex),
            NativeCmd::RestoreElement => worker.restore_native_element(),
            NativeCmd::ApplyLeaf { hex } => worker.apply_native_leaf(&hex),
        }
    }
}

impl BackgroundWorker {
    fn native_project_dir(&self) -> Option<PathBuf> {
        self.state.lock().project.current_proj_dir.clone()
    }

    fn refresh_native_tree(&mut self) {
        let Some(dir) = self.native_project_dir() else {
            self.logger
                .log("[!] No project loaded for the native editor.");
            return;
        };
        let text = match std::fs::read_to_string(dir.join("project.json")) {
            Ok(t) => t,
            Err(e) => {
                self.logger
                    .log(&format!("[!] Cannot read project.json: {e}"));
                return;
            }
        };
        let manifest: ProjectManifest = match serde_json::from_str(&text) {
            Ok(m) => m,
            Err(e) => {
                self.logger.log(&format!("[!] Bad project.json: {e}"));
                return;
            }
        };
        let mut rows = Vec::new();
        flatten_node(&manifest.root, 0, &dir, &mut rows);
        self.native_tree_all = rows;
        self.native_tree = self.native_tree_all.clone();
        self.logger.log(&format!(
            "[+] Native tree: {} leaves from project.json",
            self.native_tree.len()
        ));
        self.push_native_ui();
    }

    fn filter_native_tree(&mut self, query: &str) {
        let q = query.trim().to_lowercase();
        self.native_tree = if q.is_empty() {
            self.native_tree_all.clone()
        } else {
            self.native_tree_all
                .iter()
                .filter(|row| {
                    row.label.to_lowercase().contains(&q)
                        || row.file_path.to_lowercase().contains(&q)
                })
                .cloned()
                .collect()
        };
        self.push_native_ui();
    }

    fn select_native_tree(&mut self, index: usize) {
        let Some(entry) = self.native_tree.get(index).cloned() else {
            return;
        };
        self.push_native_tree_selection(index as i32);
        if entry.is_leaf {
            self.open_native_leaf(&entry.file_path);
        }
    }

    fn open_native_leaf(&mut self, rel: &str) {
        let Some(dir) = self.native_project_dir() else {
            return;
        };
        match open_leaf(&dir, rel) {
            Ok(leaf) => {
                let info = format!(
                    "{}  |  leaf {}  |  type {}  |  {} elements  |  {} bytes",
                    rel,
                    if leaf.leaf_path.is_empty() {
                        "?"
                    } else {
                        &leaf.leaf_path
                    },
                    leaf.type_id
                        .map(|id| format!("0x{id:08X}"))
                        .unwrap_or_else(|| "plain".to_string()),
                    leaf.elements.len(),
                    leaf.bytes.len()
                );
                self.native_leaf = Some(leaf);
                self.logger.log(&format!("[+] Opened native leaf {rel}"));
                self.push_native_ui_with_info(&info);
            }
            Err(e) => self.logger.log(&format!("[!] Cannot open leaf {rel}: {e}")),
        }
    }

    fn select_native_element(&mut self, index: usize) {
        let Some(hex) = self
            .native_leaf
            .as_ref()
            .and_then(|l| l.elements.get(index))
            .map(|e| hex::encode(&e.raw))
        else {
            return;
        };
        self.push_native_element_selection(index as i32, &hex);
    }

    fn apply_native_element(&mut self, hex: &str) {
        let Some(dir) = self.native_project_dir() else {
            return;
        };
        let Some(mut leaf) = self.native_leaf.clone() else {
            return;
        };
        let ui = match self.ui_handle.upgrade() {
            Some(u) => u,
            None => return,
        };
        let index = ui.get_native_selected_element();
        if index < 0 {
            return;
        }
        let index = index as usize;
        let raw = match hex::decode(hex.trim()) {
            Ok(b) => b,
            Err(e) => {
                self.logger.log(&format!("[!] Bad element hex: {e}"));
                return;
            }
        };
        let Some(element) = leaf.elements.get_mut(index) else {
            return;
        };
        element.raw = raw;
        let element_id = element.id;
        let rel = leaf.chunk_rel_path.clone();
        match save_leaf(&dir, &rel, leaf.type_id, leaf.has_magic, &leaf.elements) {
            Ok(()) => {
                self.logger
                    .log(&format!("[+] Applied element {element_id:02X} to {rel}"));
                self.reload_native_leaf();
            }
            Err(e) => self.logger.log(&format!("[!] Save element failed: {e}")),
        }
    }

    fn restore_native_element(&mut self) {
        let Some(dir) = self.native_project_dir() else {
            return;
        };
        let ui = match self.ui_handle.upgrade() {
            Some(u) => u,
            None => return,
        };
        let index = ui.get_native_selected_element();
        if index < 0 {
            return;
        }
        let Some(mut leaf) = self.native_leaf.clone() else {
            return;
        };
        let id = leaf.elements[index as usize].id;
        if let Err(e) = restore_element(&mut leaf, id) {
            self.logger.log(&format!("[!] Restore element failed: {e}"));
            return;
        }
        if let Err(e) = save_leaf(
            &dir,
            &leaf.chunk_rel_path,
            leaf.type_id,
            leaf.has_magic,
            &leaf.elements,
        ) {
            self.logger
                .log(&format!("[!] Save restored element failed: {e}"));
            return;
        }
        self.logger.log(&format!("[+] Restored element {id:02X}"));
        self.reload_native_leaf();
    }

    fn apply_native_leaf(&mut self, hex: &str) {
        let Some(dir) = self.native_project_dir() else {
            return;
        };
        let Some(leaf) = self.native_leaf.clone() else {
            return;
        };
        let bytes = match hex::decode(hex.trim()) {
            Ok(b) => b,
            Err(e) => {
                self.logger.log(&format!("[!] Bad leaf hex: {e}"));
                return;
            }
        };
        match write_leaf_bytes(&dir, &leaf.chunk_rel_path, &bytes) {
            Ok(()) => {
                self.logger.log(&format!(
                    "[+] Wrote {} bytes to {}",
                    bytes.len(),
                    leaf.chunk_rel_path
                ));
                self.reload_native_leaf();
            }
            Err(e) => self.logger.log(&format!("[!] Save leaf failed: {e}")),
        }
    }

    fn reload_native_leaf(&mut self) {
        let Some(rel) = self.native_leaf.as_ref().map(|l| l.chunk_rel_path.clone()) else {
            return;
        };
        self.open_native_leaf(&rel);
    }

    fn push_native_tree_selection(&self, index: i32) {
        let ui_h = self.ui_handle.clone();
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(ui) = ui_h.upgrade() {
                ui.set_native_selected_element(-1);
                ui.set_native_selected_tree(index);
            }
        });
    }

    fn push_native_element_selection(&self, index: i32, hex: &str) {
        let ui_h = self.ui_handle.clone();
        let hex = hex.to_string();
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(ui) = ui_h.upgrade() {
                ui.set_native_selected_element(index);
                ui.set_native_element_hex(hex.into());
            }
        });
    }

    fn push_native_ui(&self) {
        let info = self
            .native_leaf
            .as_ref()
            .map(|l| {
                format!(
                    "{}  |  leaf {}  |  type {}  |  {} elements  |  {} bytes",
                    l.chunk_rel_path,
                    if l.leaf_path.is_empty() {
                        "?"
                    } else {
                        &l.leaf_path
                    },
                    l.type_id
                        .map(|id| format!("0x{id:08X}"))
                        .unwrap_or_else(|| "plain".to_string()),
                    l.elements.len(),
                    l.bytes.len()
                )
            })
            .unwrap_or_else(|| "No leaf selected.".to_string());
        self.push_native_ui_with_info(&info);
    }

    fn push_native_ui_with_info(&self, info: &str) {
        let tree = self.native_tree.clone();
        let elements: Vec<ElementRow> = self
            .native_leaf
            .as_ref()
            .map(|l| {
                l.elements
                    .iter()
                    .map(|e| ElementRow {
                        id_text: format!("{:02X}", e.id).into(),
                        size_text: format!("{}B", e.raw.len()).into(),
                        hex_preview: hex::encode(&e.raw[..e.raw.len().min(10)]).into(),
                    })
                    .collect()
            })
            .unwrap_or_default();
        let leaf_hex = self
            .native_leaf
            .as_ref()
            .map(|l| hex::encode(&l.bytes))
            .unwrap_or_default();
        let info = info.to_string();
        let ui_h = self.ui_handle.clone();
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(ui) = ui_h.upgrade() {
                ui.set_native_tree_rows(ModelRc::from(std::rc::Rc::new(VecModel::from(tree))));
                ui.set_native_element_rows(ModelRc::from(std::rc::Rc::new(VecModel::from(
                    elements,
                ))));
                ui.set_native_leaf_info(info.into());
                ui.set_native_leaf_hex(leaf_hex.into());
            }
        });
    }
}

fn flatten_node(node: &PrpNode, depth: i32, project_dir: &Path, out: &mut Vec<TreeRow>) {
    if node.is_container {
        out.push(TreeRow {
            label: format!(
                "[{:02X}] container ({} children)",
                node.id,
                node.children.len()
            )
            .into(),
            depth,
            file_path: String::new().into(),
            is_leaf: false,
        });
        for child in &node.children {
            flatten_node(child, depth + 1, project_dir, out);
        }
    } else if let Some(path) = &node.file_path {
        // The label is derived from the chunk bytes / state.json at display
        // time. No name is ever stored a second time.
        let bytes = std::fs::read(project_dir.join(path)).unwrap_or_default();
        let name = treovl_core::engine::project::scan::leaf_label(project_dir, path, &bytes);
        out.push(TreeRow {
            label: format!("[{:02X}] {name}", node.id).into(),
            depth,
            file_path: path.clone().into(),
            is_leaf: true,
        });
    }
}
