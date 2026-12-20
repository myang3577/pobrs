//! Native GPUI desktop application for `pobrs`.
//!
//! Each window has a [`DesktopApp`] and its own [`SessionController`]; [`windows`] opens them and
//! runs New Window and Quit. [`SessionController`] owns a [`pob_session::BuildSession`], caches
//! build views and desktop status, serializes edits on the background executor, and provides
//! read-only queries. [`DesktopApp`] hosts the header, sidebar, modals, and close guards.
//! Workspace tabs register a [`TabId`] in [`tabs`]. Until the user picks the user folder at the
//! first launch, [`windows::welcome`] shows the welcome window instead.

#[cfg(test)]
extern crate self as pob_desktop;

pub mod actions;
pub mod app;
pub mod assets;
pub mod dialogs;
pub mod header;
pub mod home;
pub mod install;
pub mod instance;
pub mod session;
pub mod sidebar;
pub mod tabs;
pub mod widgets;
pub mod windows;

pub use app::DesktopApp;
pub use app::rail::{self, ToolId};
pub use assets::GameAssets;
pub use header::{HeaderEvent, HeaderView, PendingClassChange};
pub use session::{
    ActionOutcome, AgentActivityEntry, AscendancyEntry, AscendancyKind, EditOutcome,
    SessionController, SessionEvent, StartupBuild,
};
pub use sidebar::{SidebarEvent, SidebarPanel};
pub use tabs::TabId;
