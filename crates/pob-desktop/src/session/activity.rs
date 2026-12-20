//! In-memory activity log of changes that agents make to the build of a window.

use gpui::Context;
use pob_build::PreviewStatDelta;

use super::queue::OpCallback;
use super::{ActionOutcome, SessionController};

/// Maximum number of agent activity entries kept in memory per window.
const MAX_ACTIVITY_ENTRIES: usize = 200;

/// One recorded agent change to this window's build.
#[derive(Debug, Clone, PartialEq)]
pub struct AgentActivityEntry {
    /// Local wall-clock time when the change was recorded (`HH:MM:SS`).
    pub time: String,
    /// Agent-supplied edit label or MCP tool name.
    pub label: String,
    /// Main sidebar stat changes produced by this action, when evaluated.
    pub changes: Vec<PreviewStatDelta>,
}

fn current_local_time() -> String {
    jiff::ZonedDateTime::now().strftime("%H:%M:%S").to_string()
}

impl SessionController {
    /// Recorded agent changes to this window's build, newest first.
    #[must_use]
    pub fn agent_activity(&self) -> &[AgentActivityEntry] {
        &self.agent_activity
    }

    /// Refreshes the build view after an agent change and prepends an entry to
    /// [`Self::agent_activity`].
    pub fn show_agent_change(
        &mut self,
        label: String,
        changes: Vec<PreviewStatDelta>,
        cx: &mut Context<Self>,
    ) {
        let entry = AgentActivityEntry {
            time: current_local_time(),
            label,
            changes,
        };
        let callback: OpCallback = Box::new(move |_, controller, cx| {
            controller.agent_activity.insert(0, entry);
            controller.agent_activity.truncate(MAX_ACTIVITY_ENTRIES);
            cx.notify();
        });
        self.enqueue(
            Self::action_op(|_| Ok(ActionOutcome::default()), Some(callback)),
            cx,
        );
    }
}
