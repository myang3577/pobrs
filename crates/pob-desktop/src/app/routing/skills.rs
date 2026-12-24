//! Skills tab commands at the shell level, so they work wherever the focus is while the tab shows.

use gpui::{Context, Div, Stateful, prelude::*};

use super::super::DesktopApp;
use super::tree::forward_to;
use crate::tabs::TabId;
use crate::tabs::skills::SkillsTab;

impl DesktopApp {
    /// Adds the Skills tab actions to the shell root while the tab is visible.
    pub(in crate::app) fn route_skills_events(
        &self,
        root: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        if !self.shows_tab(TabId::Skills) {
            return root;
        }
        root.on_action(forward_to(
            |app| &app.skills,
            SkillsTab::new_socket_group,
            cx,
        ))
        .on_action(forward_to(|app| &app.skills, SkillsTab::set_main_skill, cx))
        .on_action(forward_to(
            |app| &app.skills,
            SkillsTab::find_best_support,
            cx,
        ))
        .on_action(forward_to(
            |app| &app.skills,
            SkillsTab::toggle_gem_options,
            cx,
        ))
    }
}
