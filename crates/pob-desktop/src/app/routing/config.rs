//! Config tab actions at the shell level, so they work wherever the focus is while the tab shows.

use gpui::{Context, Div, InteractiveElement, Stateful};

use super::tree::forward_to;
use crate::DesktopApp;
use crate::rail::ToolId;
use crate::tabs::TabId;
use crate::tabs::config::ConfigTab;

impl DesktopApp {
    /// Adds the Config tab actions to the shell root while the tab is visible.
    pub(in crate::app) fn route_config_events(
        &self,
        root: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let visible = self.active_tool == ToolId::Builds
            && !self.is_builds_home_open()
            && self.active_tab == Some(TabId::Configuration);
        if !visible {
            return root;
        }
        root.on_action(forward_to(
            |app| &app.config,
            ConfigTab::toggle_show_all_options,
            cx,
        ))
    }
}
