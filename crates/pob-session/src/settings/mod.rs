//! Desktop settings, view state, and closing with unsaved changes.

mod close_guard;
pub(crate) mod data_load;
pub(crate) mod store;
/// Saved view state and edits.
pub mod view_state;

pub use close_guard::{CloseGuard, ClosePrompt};
pub use data_load::RestoreError;
pub use store::DesktopStatus;

#[cfg(test)]
mod data_load_tests;
#[cfg(test)]
mod view_state_tests;
