//! Non-undoable view state writes of [`WorkbenchStore`].

use gpui::Context;
use pob_workbench::BuildView;
use pob_workbench::settings::view_state::ViewStateChange;

use super::WorkbenchStore;
use super::queue::{OpOutput, PendingOp};

impl WorkbenchStore {
    /// Persists a non-undoable view state change and updates the cached view state and dirty flag
    /// without bumping [`Self::build_revision`].
    ///
    /// The write runs in the operation queue after the queued edits, build replacements, and saves.
    /// The queue drops it when another build replaces the active build first.
    pub fn set_view_state(&mut self, change: ViewStateChange, cx: &mut Context<Self>) {
        if let Some(build) = self.build.as_mut() {
            apply_view_state_local(build, &change);
        }
        self.enqueue(
            PendingOp {
                work: Box::new(move |workbench| {
                    let changed = workbench.set_view_state(change)?;
                    Ok(OpOutput::ViewState {
                        is_dirty: changed.is_dirty,
                    })
                }),
                on_complete: None,
                clear_error: false,
                error_banner: false,
                expected_generation: Some(self.build_generation),
                build_edit: false,
            },
            cx,
        );
        cx.notify();
    }

    /// Toggles `show_item_stat_differences` on the active build's view state (`Ctrl+D`).
    pub fn toggle_item_stat_differences(&mut self, cx: &mut Context<Self>) {
        let Some(current) = self
            .build
            .as_ref()
            .map(|build| build.view_state.show_item_stat_differences)
        else {
            return;
        };
        self.set_view_state(ViewStateChange::ItemStatDifferences { show: !current }, cx);
    }
}

fn apply_view_state_local(build: &mut BuildView, change: &ViewStateChange) {
    match change {
        ViewStateChange::TreeCamera {
            zoom_level,
            zoom_x,
            zoom_y,
        } => {
            build.view_state.tree_view.zoom_level = *zoom_level;
            build.view_state.tree_view.zoom_x = *zoom_x;
            build.view_state.tree_view.zoom_y = *zoom_y;
        }
        ViewStateChange::TreeSearch { search } => {
            build.view_state.tree_view.search.clone_from(search);
        }
        ViewStateChange::TreeStatDifferences { show } => {
            build.view_state.tree_view.show_stat_differences = *show;
        }
        ViewStateChange::ItemStatDifferences { show } => {
            build.view_state.show_item_stat_differences = *show;
        }
        ViewStateChange::CalcsSkill(calcs) => {
            build.view_state.calcs = calcs.clone();
        }
        ViewStateChange::CalcsSection { .. } => {}
        ViewStateChange::TimelessFinder(finder) => {
            build.view_state.timeless = finder.clone();
        }
    }
}
