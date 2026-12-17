//! Desktop settings, view state, and closing with unsaved changes.

mod close_guard;
pub(crate) mod store;
/// Saved view state and edits.
pub mod view_state;

pub use close_guard::{CloseGuard, ClosePrompt};
pub use store::{DesktopStatus, RestoreError};

#[cfg(test)]
mod settings_tests;
#[cfg(test)]
mod view_state_tests;
