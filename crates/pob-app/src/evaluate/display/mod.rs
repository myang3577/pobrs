//! What the sidebar and the Calcs tab show of a calculation, by the display lists of upstream.

mod actor;
mod sidebar;
#[cfg(test)]
mod sidebar_tests;

pub use sidebar::{SidebarRow, SidebarSection, SidebarView, sidebar_view};
