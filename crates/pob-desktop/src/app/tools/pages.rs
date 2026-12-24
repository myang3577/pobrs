//! The pages of the page rail: which page shows, and what a click or a key opens.

use gpui::{Context, IntoElement, Window};

use super::DesktopApp;
use crate::actions::{SelectPage, TogglePageRail};
use crate::atlas::labels::{document_label, points_label};
use crate::dialogs::quick_switcher::SwitcherTarget;
use crate::header::game_metadata::{GAMES, game_label};
use crate::header::{AtlasSubject, DocumentCommands, HeaderSubject, HeaderView};
use crate::rail::{GameRailState, Page, PageRailState, ToolId, render_game_rail, render_page_rail};
use crate::tabs::TabId;
use crate::widgets::input::key_repeat;

impl DesktopApp {
    /// The page that shows. `None` before the first tab opens.
    #[must_use]
    pub fn active_page(&self) -> Option<Page> {
        match self.active_tool {
            ToolId::Atlas => Some(Page::Atlas),
            ToolId::Crafting => Some(Page::Crafting),
            ToolId::Builds if self.is_builds_home_open() => Some(Page::Builds),
            ToolId::Builds => self.active_tab.map(Page::Tab),
        }
    }

    /// Opens `page`. The Atlas page returns to the open atlas tree or to its home page, as the
    /// user left it.
    pub fn open_page(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        self.header.update(cx, HeaderView::close_popover);
        match page {
            Page::Builds => self.open_builds_home(None, window, cx),
            Page::Atlas => self.select_tool(ToolId::Atlas, window, cx),
            Page::Crafting => self.select_tool(ToolId::Crafting, window, cx),
            Page::Tab(tab) => self.select_tab(tab, cx),
        }
    }

    /// Goes to `target`, or runs it: a row of the quick switcher, or a button of the overview.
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
                let _ = other.update(cx, |_, window, _| window.activate_window());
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
        }
    }

    /// Handles a click on `page` in the page rail. A click on the open Atlas page goes to the
    /// Atlas home page and back.
    pub fn click_rail_page(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        if self.has_open_modal(cx) {
            return;
        }
        if page == Page::Atlas && self.active_tool == ToolId::Atlas {
            if self.atlas.is_home_open() {
                self.close_atlas_home(cx);
            } else {
                self.open_atlas_home(None, window, cx);
            }
            return;
        }
        self.open_page(page, window, cx);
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

    pub(in crate::app) fn handle_toggle_page_rail(
        &mut self,
        _: &TogglePageRail,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.has_open_modal(cx) && !key_repeat::is_repeat(cx) {
            self.toggle_page_rail(cx);
        }
    }

    /// Expands or collapses the page rail, and remembers it for the next window. A settings file
    /// that cannot be written does not stop the change.
    pub fn toggle_page_rail(&mut self, cx: &mut Context<Self>) {
        self.page_rail_expanded = !self.page_rail_expanded;
        let expanded = self.page_rail_expanded;
        self.session
            .read(cx)
            .query(
                move |session| session.remember_page_rail_expanded(expanded),
                cx,
            )
            .detach();
        cx.notify();
    }

    /// Whether the page rail shows as a side panel.
    #[must_use]
    pub const fn is_page_rail_expanded(&self) -> bool {
        self.page_rail_expanded
    }

    pub(in crate::app) fn render_games(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let state = GameRailState {
            active: self.session.read(cx).active_game(),
            dirty: GAMES.map(|game| self.has_unsaved_work_in(game, cx)),
            update: self.update_button.as_ref(),
        };
        render_game_rail(&state, &cx.entity().downgrade(), cx)
    }

    pub(in crate::app) fn render_pages(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let state = PageRailState {
            active: self.active_page(),
            expanded: self.page_rail_expanded,
            builds_dirty: self.is_tool_dirty(ToolId::Builds, cx),
            atlas_dirty: self.is_tool_dirty(ToolId::Atlas, cx),
            build: self.session.read(cx).build(),
        };
        render_page_rail(&state, &cx.entity().downgrade(), cx)
    }

    /// Shows the document of the active page in the header. A dialog closes the popover of the
    /// header, which would draw over it.
    pub(in crate::app) fn sync_header_subject(&self, cx: &mut Context<Self>) {
        let subject = if self.is_tool_home_open(self.active_tool) {
            HeaderSubject::Library
        } else {
            match self.active_tool {
                ToolId::Builds => HeaderSubject::Build,
                ToolId::Atlas => self.atlas_subject(cx),
                ToolId::Crafting => HeaderSubject::Crafting(self.craft.read(cx).subject(cx)),
            }
        };
        let has_dialog = self.has_open_modal(cx);
        self.header.update(cx, |header, cx| {
            header.set_subject(subject, cx);
            if has_dialog {
                header.close_popover(cx);
            }
        });
    }

    fn atlas_subject(&self, cx: &Context<Self>) -> HeaderSubject {
        let controller = self.atlas.controller.read(cx);
        let Some(snapshot) = controller.snapshot() else {
            return HeaderSubject::Library;
        };
        let busy = controller.is_busy();
        let is_named = snapshot.saved_name.is_some();
        HeaderSubject::Atlas(AtlasSubject {
            name: document_label(snapshot.saved_name.as_deref()).to_owned(),
            detail: format!(
                "{} atlas tree, {} points",
                game_label(snapshot.tree.game),
                points_label(snapshot.points)
            ),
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
