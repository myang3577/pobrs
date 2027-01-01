//! The pages of the rail: which page shows, and what a click or a key opens.

use gpui::{Context, IntoElement, Window};
use pob_build::atlas::AtlasVariant;

use super::DesktopApp;
use crate::actions::SelectPage;
use crate::atlas::labels::document_label;
use crate::dialogs::quick_switcher::SwitcherTarget;
use crate::header::game_metadata::{GAMES, game_label};
use crate::header::{AtlasSubject, DocumentCommands, HeaderSubject, HeaderView};
use crate::rail::{Page, RailState, ToolId, View, expanded, render_rail};
use crate::sidebar::SidebarPanel;
use crate::tabs::TabId;
use crate::widgets::input::key_repeat;
use crate::windows::bring_to_front;

impl DesktopApp {
    /// The page that shows. `None` before the first tab opens.
    #[must_use]
    pub fn active_page(&self) -> Option<Page> {
        match self.view {
            View::Tool(ToolId::Atlas) => Some(Page::Atlas),
            View::Tool(ToolId::Builds) if self.is_builds_home_open() => Some(Page::Builds),
            View::Tool(ToolId::Builds) => self.active_tab.map(Page::Tab),
            View::Database => Some(Page::Database),
            View::Overlay => Some(Page::Overlay),
        }
    }

    /// Opens `page`. The Atlas page returns to the open atlas tree or to its home page, as the
    /// user left it.
    pub fn open_page(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        self.close_popovers(cx);
        match page {
            Page::Builds => self.open_builds_home(None, window, cx),
            Page::Atlas => self.select_tool(ToolId::Atlas, window, cx),
            Page::Database => self.select_database_page(window, cx),
            #[cfg(any(target_os = "macos", target_os = "windows"))]
            Page::Overlay => self.open_overlay_page(window, cx),
            #[cfg(not(any(target_os = "macos", target_os = "windows")))]
            Page::Overlay => {}
            Page::Tab(tab) => self.select_tab(tab, cx),
        }
    }

    /// Closes the popover of the header and the list of problems, which belong to the page.
    pub(super) fn close_popovers(&self, cx: &mut Context<Self>) {
        self.header.update(cx, HeaderView::close_popover);
        self.sidebar.update(cx, SidebarPanel::close_problems);
    }

    /// Goes to `target`, or runs it: a row of the quick switcher.
    pub(in crate::app) fn open_target(
        &mut self,
        target: SwitcherTarget,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match target {
            // The dispatch waits until this update ends, so the handlers of the shell can run.
            SwitcherTarget::Action(action) => window.dispatch_action(action, cx),
            SwitcherTarget::Page(page) => self.open_page(page, window, cx),
            SwitcherTarget::Window(other) => cx.defer(move |cx| {
                let _ = other.update(cx, |_, window, cx| bring_to_front(window, cx));
            }),
            SwitcherTarget::Build(path) => self.open_recent_build(path, window, cx),
            SwitcherTarget::Loadout(selection) => {
                self.session
                    .update(cx, |session, cx| session.switch_loadout(selection, cx));
            }
            SwitcherTarget::SkillGroup(index) => {
                self.select_tab(TabId::Skills, cx);
                self.skills
                    .update(cx, |skills, cx| skills.select_group(index, cx));
            }
            SwitcherTarget::Item(id) => {
                self.select_tab(TabId::Items, cx);
                self.items
                    .update(cx, |items, cx| items.open_build_item(id, cx));
            }
            SwitcherTarget::Node(id) => {
                self.select_tab(TabId::Tree, cx);
                self.tree.update(cx, |tree, cx| tree.center_on_node(id, cx));
            }
            SwitcherTarget::Stat(stat) => {
                self.select_tab(TabId::Calcs, cx);
                self.calcs.update(cx, |calcs, cx| calcs.show_stat(stat, cx));
            }
            SwitcherTarget::Game(game) => self.request_switch_game(game, cx),
            SwitcherTarget::ConfigOption { id, label } => {
                self.select_tab(TabId::Configuration, cx);
                self.config
                    .update(cx, |config, cx| config.show_option(&id, &label, cx));
            }
            SwitcherTarget::Database(id) => {
                let game = self.page_game;
                self.show_database_page(window, cx);
                if let Some(page) = &self.database_page {
                    page.update(cx, |page, cx| page.open_entry_of(game, id, window, cx));
                }
            }
        }
    }

    /// Handles a click on `tool` on the rail. A click on the other tool shows it as the user left
    /// it. A click on the open tool closes the library of builds, or goes between the library of
    /// atlas trees and the open one.
    pub fn click_rail_tool(&mut self, tool: ToolId, window: &mut Window, cx: &mut Context<Self>) {
        if self.has_open_modal(cx) {
            return;
        }
        self.close_popovers(cx);
        if self.active_tool() != Some(tool) {
            self.select_tool(tool, window, cx);
            return;
        }
        match tool {
            ToolId::Builds => {
                self.close_builds_home(cx);
            }
            ToolId::Atlas if self.atlas.is_home_open() => {
                self.close_atlas_home(cx);
            }
            ToolId::Atlas => self.open_atlas_home(None, window, cx),
        }
    }

    pub(in crate::app) fn handle_select_page(
        &mut self,
        SelectPage(position): &SelectPage,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(page) = Page::at(*position)
            && !self.has_open_modal(cx)
            && !key_repeat::is_repeat(cx)
        {
            self.open_page(page, window, cx);
        }
    }

    pub(in crate::app) fn render_rail(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let documents = self.documents();
        let state = RailState {
            game: self.session.read(cx).active_game(),
            dirty_games: GAMES.map(|game| documents.has_unsaved_work_in(game, cx)),
            active: self.active_page(),
            tool: self.active_tool(),
            builds_dirty: self.is_tool_dirty(ToolId::Builds, cx),
            atlas_dirty: self.is_tool_dirty(ToolId::Atlas, cx),
            update: self.update_button.as_ref(),
            expanded: expanded::is_expanded(cx),
        };
        render_rail(&state, &cx.entity().downgrade(), cx)
    }

    /// Shows the document of the active page in the header. A dialog closes the popovers,
    /// which would draw over it.
    pub(in crate::app) fn sync_header_subject(&self, cx: &mut Context<Self>) {
        let subject = match self.view {
            View::Tool(tool) if self.is_tool_home_open(tool) => {
                HeaderSubject::Heading(tool.home_label())
            }
            View::Tool(ToolId::Builds) => HeaderSubject::Build,
            View::Tool(ToolId::Atlas) => self.atlas_subject(cx),
            View::Database => HeaderSubject::Heading(Page::Database.label()),
            View::Overlay => HeaderSubject::Heading(Page::Overlay.label()),
        };
        let has_dialog = self.has_open_modal(cx);
        let (can_go_back, can_go_forward) = self.history.can_go();
        self.header.update(cx, |header, cx| {
            header.set_navigation(can_go_back, can_go_forward);
            header.set_subject(subject, cx);
        });
        if has_dialog {
            self.close_popovers(cx);
        }
    }

    fn atlas_subject(&self, cx: &Context<Self>) -> HeaderSubject {
        let controller = self.atlas.controller.read(cx);
        let Some(snapshot) = controller.snapshot() else {
            return HeaderSubject::Heading(ToolId::Atlas.home_label());
        };
        let busy = controller.is_busy();
        let is_named = snapshot.saved_name.is_some();
        let detail = match snapshot.tree.variant {
            AtlasVariant::Standard => format!("{} atlas tree", game_label(snapshot.tree.game)),
            AtlasVariant::Ruthless => {
                format!("{} Ruthless atlas tree", game_label(snapshot.tree.game))
            }
        };
        HeaderSubject::Atlas(AtlasSubject {
            name: document_label(snapshot.saved_name.as_deref()).to_owned(),
            detail,
            is_dirty: snapshot.is_dirty,
            commands: DocumentCommands {
                can_undo: snapshot.can_undo,
                can_redo: snapshot.can_redo,
                can_save: !busy && (!is_named || snapshot.is_dirty),
            },
            is_named: is_named && !busy,
        })
    }
}
