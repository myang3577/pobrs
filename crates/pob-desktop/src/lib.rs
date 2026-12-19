//! Native GPUI desktop application for `pobrs`.
//!
//! [`SessionController`] owns [`pob_session::BuildSession`], caches build views and desktop status,
//! serializes edits on the background executor, and provides read-only queries. [`DesktopApp`]
//! hosts the header, sidebar, modals, and close guards. Workspace tabs register a [`TabId`] in
//! [`tabs`].

#[cfg(test)]
extern crate self as pob_desktop;

pub mod actions;
pub mod app;
pub mod assets;
pub mod bundled_data;
pub mod dialogs;
pub mod header;
pub mod session;
pub mod sidebar;
pub mod tabs;
pub mod widgets;

pub use app::{DesktopApp, register_quit_handler};
pub use assets::GameAssets;
pub use header::{HeaderEvent, HeaderView, PendingClassChange};
pub use session::{
    ActionOutcome, AscendancyEntry, AscendancyKind, EditOutcome, SessionController, SessionEvent,
};
pub use sidebar::{SidebarEvent, SidebarPanel};
pub use tabs::TabId;
