//! Commands of the Skills, Craft, Config, Compare, Party, and Notes pages at the shell level, so
//! they work wherever the focus is while the page shows.

use gpui::{Context, Div, Stateful, prelude::*};

use super::super::DesktopApp;
use super::tree::forward_to;
use crate::tabs::TabId;
use crate::tabs::compare::CompareTab;
use crate::tabs::config::ConfigTab;
use crate::tabs::craft::CraftTab;
use crate::tabs::notes::NotesTab;
use crate::tabs::party::PartyTab;
use crate::tabs::skills::SkillsTab;

impl DesktopApp {
    /// Adds the actions of the page that shows to the shell root.
    pub(in crate::app) fn route_page_events(
        &self,
        root: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        if self.shows_tab(TabId::Skills) {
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
        } else if self.shows_tab(TabId::Configuration) {
            root.on_action(forward_to(
                |app| &app.config,
                ConfigTab::toggle_show_all_options,
                cx,
            ))
        } else if self.shows_tab(TabId::Craft) {
            root.on_action(forward_to(|app| &app.craft, CraftTab::choose_base, cx))
                .on_action(forward_to(|app| &app.craft, CraftTab::take_from_build, cx))
                .on_action(forward_to(|app| &app.craft, CraftTab::add_to_build, cx))
                .on_action(forward_to(|app| &app.craft, CraftTab::replace_in_build, cx))
                .on_action(forward_to(|app| &app.craft, CraftTab::add_modifier, cx))
                .on_action(forward_to(|app| &app.craft, CraftTab::open_prices, cx))
                .on_action(forward_to(|app| &app.craft, CraftTab::undo, cx))
                .on_action(forward_to(|app| &app.craft, CraftTab::redo, cx))
                .on_action(forward_to(|app| &app.craft, CraftTab::restart, cx))
                .when(self.craft.read(cx).shows_calculator(cx), |root| {
                    root.on_action(forward_to(|app| &app.craft, CraftTab::calculate, cx))
                        .on_action(forward_to(
                            |app| &app.craft,
                            CraftTab::cancel_calculation,
                            cx,
                        ))
                })
                .when(self.craft.read(cx).shows_simulator(cx), |root| {
                    root.on_action(forward_to(|app| &app.craft, CraftTab::run_plan, cx))
                        .on_action(forward_to(|app| &app.craft, CraftTab::stop_plan, cx))
                        .on_action(forward_to(|app| &app.craft, CraftTab::add_plan_step, cx))
                        .on_action(forward_to(|app| &app.craft, CraftTab::save_plan, cx))
                        .on_action(forward_to(|app| &app.craft, CraftTab::new_plan, cx))
                })
        } else if self.shows_tab(TabId::Notes) {
            root.on_action(forward_to(|app| &app.notes, NotesTab::toggle_view, cx))
                .on_action(forward_to(|app| &app.notes, NotesTab::toggle_codes, cx))
        } else if self.shows_tab(TabId::Party) {
            root.on_action(forward_to(|app| &app.party, PartyTab::clear, cx))
                .on_action(forward_to(|app| &app.party, PartyTab::turn_off, cx))
                .on_action(forward_to(|app| &app.party, PartyTab::rebuild, cx))
                .on_action(forward_to(|app| &app.party, PartyTab::toggle_details, cx))
        } else if self.shows_tab(TabId::Compare) {
            root.on_action(forward_to(|app| &app.compare, CompareTab::add_build, cx))
                .on_action(forward_to(
                    |app| &app.compare,
                    CompareTab::compare_with_pin,
                    cx,
                ))
        } else {
            root
        }
    }
}
