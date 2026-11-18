//! Execution of the system commands.

use slint::{ModelRc, VecModel};

use crate::gui::commands::SystemCmd;
use crate::gui::worker::BackgroundWorker;

impl SystemCmd {
    pub(crate) fn execute(self, worker: &mut BackgroundWorker) {
        match self {
            SystemCmd::FilterAssets { query, generation } => {
                worker.filter_assets(&query, generation);
            }
        }
    }
}

impl BackgroundWorker {
    /// Narrows the asset list down to the entries that match the search query.
    fn filter_assets(&mut self, query: &str, generation: u64) {
        let q = query.trim().to_lowercase();
        let filtered_ui = {
            let mut st = self.state.lock();
            if generation < st.project.filter_generation {
                return;
            }
            st.project.filter_generation = generation;

            let mut visible = Vec::new();
            let mut ui_items = Vec::new();

            for (i, token) in st.project.all_search_haystack.iter().enumerate() {
                if q.is_empty() || token.contains(&q) {
                    visible.push(i);
                    if let Some(item) = st.project.all_ui_items.get(i) {
                        ui_items.push(item.clone());
                    }
                }
            }
            st.project.visible_indices = visible;
            ui_items
        };

        let ui_h = self.ui_handle.clone();
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(ui) = ui_h.upgrade() {
                ui.set_asset_list(ModelRc::from(std::rc::Rc::new(VecModel::from(filtered_ui))));
                ui.set_selected_index(-1);
            }
        });
    }
}
