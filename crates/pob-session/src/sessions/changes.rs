//! The changes of the builds of the open sessions, for the windows that show them.

use std::sync::{Mutex, PoisonError};

use async_channel::{Receiver, Sender};

use super::SessionId;

/// Who changed the build of a session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChangeSource {
    /// An agent, through the MCP endpoint.
    Agent {
        /// What the agent did, for example the label of its edits or the name of its tool.
        label: String,
    },
    /// The user, in the window of the session.
    User,
}

/// A change of the build of an open session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionChange {
    /// ID of the session.
    pub id: SessionId,
    /// Who changed the build.
    pub source: ChangeSource,
}

/// The receivers of the changes. Each receiver gets each change.
#[derive(Debug, Default)]
pub(super) struct ChangeListeners(Mutex<Vec<Sender<SessionChange>>>);

impl ChangeListeners {
    /// A new receiver of the later changes.
    pub(super) fn subscribe(&self) -> Receiver<SessionChange> {
        let (sender, receiver) = async_channel::unbounded();
        self.senders().push(sender);
        receiver
    }

    /// Sends `change` to each receiver, and forgets the receivers that are gone.
    pub(super) fn send(&self, change: &SessionChange) {
        self.senders()
            .retain(|sender| sender.try_send(change.clone()).is_ok());
    }

    fn senders(&self) -> std::sync::MutexGuard<'_, Vec<Sender<SessionChange>>> {
        // A push or a retain leaves a valid list, so a poisoned lock still holds one.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
