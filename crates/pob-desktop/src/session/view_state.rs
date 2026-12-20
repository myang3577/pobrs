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
                work: Box::new(move |session| {
                    let changed = session.set_view_state(change)?;
                    Ok(OpOutput::ViewState {
                        is_dirty: changed.is_dirty,
                    })
                }),
                on_complete: None,
                clear_error: false,
                error_banner: false,
                expected_generation: Some(self.session_generation),
                build_edit: false,
            },
            cx,
        );
        cx.notify();
    }
}
