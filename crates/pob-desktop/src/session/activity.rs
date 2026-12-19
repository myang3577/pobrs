//! The changes that agents make to the build of the window.

use gpui::Context;

use super::queue::OpCallback;
use super::{ActionOutcome, SessionController};

impl SessionController {
    /// What the last agent change of the build did, for example the label of its edits or the
    /// name of its tool. `None` when no agent changed the build, or another change came after.
    #[must_use]
    pub fn agent_activity(&self) -> Option<&str> {
        self.agent_activity.as_deref()
    }

    /// Shows a change that an agent made to the build: reads the build again after the
    /// operations in the queue, then shows `label` as the [`Self::agent_activity`] until the
    /// next change.
    pub fn show_agent_change(&mut self, label: String, cx: &mut Context<Self>) {
        let callback: OpCallback = Box::new(move |_, controller, cx| {
            controller.agent_activity = Some(label);
            cx.notify();
        });
        self.enqueue(
            Self::action_op(|_| Ok(ActionOutcome::default()), Some(callback)),
            cx,
        );
    }
}
