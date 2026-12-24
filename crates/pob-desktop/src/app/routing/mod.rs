//! Keyboard, shortcut, and tab-level event routing for [`super::DesktopApp`].

mod config;
mod items;
mod shortcuts;
mod skills;
mod tree;
mod view_shortcuts;

use super::DesktopApp;
use crate::rail::ToolId;
use crate::tabs::TabId;

impl DesktopApp {
    /// Whether the page `tab` of the build shows.
    fn shows_tab(&self, tab: TabId) -> bool {
        self.active_tool == ToolId::Builds
            && !self.is_builds_home_open()
            && self.active_tab == Some(tab)
    }
}
