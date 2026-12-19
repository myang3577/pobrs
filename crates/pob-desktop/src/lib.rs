//! Native GPUI desktop application for `pobrs`.
//!
//! [`WorkbenchStore`] owns [`pob_workbench::Workbench`], caches build views and desktop status,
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
pub mod sidebar;
pub mod tabs;
pub mod widgets;
pub mod workbench;

pub use app::{DesktopApp, register_quit_handler};
pub use assets::WorkbenchAssets;
pub use header::{HeaderEvent, HeaderView, PendingClassChange};
pub use sidebar::{SidebarEvent, SidebarPanel};
pub use tabs::TabId;
pub use workbench::{
    ActionOutcome, AscendancyEntry, AscendancyKind, EditOutcome, WorkbenchEvent, WorkbenchStore,
};
