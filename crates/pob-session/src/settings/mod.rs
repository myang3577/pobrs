//! The user folder, desktop settings, view state, the bundled game data, and closing with unsaved
//! changes.

/// The location of the game data that ships with the desktop app.
pub mod bundled_data;
mod close_guard;
pub(crate) mod data_load;
pub mod overlay;
pub(crate) mod store;
mod user_folder;
/// Saved view state and edits.
pub mod view_state;

pub use close_guard::{CloseGuard, ClosePrompt};
pub use data_load::RestoreError;
pub use store::{BuildSort, DesktopStatus, WindowPlace};
pub use user_folder::{LocationFile, UserFolder, UserFolderProblem};

#[cfg(test)]
mod data_load_tests;
#[cfg(test)]
mod user_folder_tests;
#[cfg(test)]
mod view_state_tests;
