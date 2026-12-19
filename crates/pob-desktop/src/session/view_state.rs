//! Non-undoable view state writes of [`SessionController`].

use gpui::Context;
use pob_session::settings::view_state::ViewStateChange;

use super::SessionController;
use super::queue::{OpOutput, PendingOp};

impl SessionController {
    /// Persists a non-undoable view state change and updates the cached view state and dirty flag
    /// without bumping [`Self::build_revision`].
    ///
    /// The write runs in the operation queue after the queued edits, build replacements, and saves.
    /// The queue drops it when another build replaces the active build first.
    pub fn set_view_state(&mut self, change: ViewStateChange, cx: &mut Context<Self>) {
        if let Some(build) = self.build.as_mut() {
            build.view_state.apply(&change);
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
