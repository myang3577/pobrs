//! The page of each game: a game switch shows the page that the new game had when it was last
//! active, and keeps the page of the other game.

use gpui::{Context, Entity, Subscription, Window};
use pob_core::Game;

use super::super::DesktopApp;
use crate::home::{atlas::AtlasHome, builds::BuildsHome, document_home::DocumentHome};
use crate::rail::{ToolId, View};
use crate::tabs::TabId;
use crate::widgets::keywords;

/// What the window shows of a game. A game without a page yet opens on the startup tab.
pub(in crate::app) struct GamePage {
    tab: Option<TabId>,
    view: View,
    builds_home: Option<(Entity<BuildsHome>, Subscription)>,
    atlas_home: Option<(Entity<AtlasHome>, Subscription)>,
}

impl GamePage {
    pub(in crate::app) const fn new() -> Self {
        Self {
            tab: None,
            view: View::Tool(ToolId::Builds),
            builds_home: None,
            atlas_home: None,
        }
    }

    /// What of the page is visible.
    const fn visible(&self) -> (Option<TabId>, View, bool, bool) {
        (
            self.tab,
            self.view,
            self.builds_home.is_some(),
            self.atlas_home.is_some(),
        )
    }
}

impl DesktopApp {
    /// Switches the window to `game`. Its open documents and its page show as they were. The
    /// documents of the other game stay open, so nothing is lost and nothing asks.
    pub fn request_switch_game(&mut self, game: Game, cx: &mut Context<Self>) {
        let session = self.session.read(cx);
        // While an operation runs, a queued switch can still change the active game.
        if session.active_game() == game && !session.is_busy() {
            return;
        }
        self.commit_party_draft(cx);
        self.session
            .update(cx, |session, cx| session.switch_game(game, cx));
    }

    /// Follows the session: the page and the Atlas tree of the active game, the first page, and the
    /// window title.
    pub(in crate::app) fn sync_with_session(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let game = self.session.read(cx).active_game();
        self.follow_game(cx);
        self.sync_startup_page(window, cx);
        self.open_waiting_target(window, cx);
        self.start_atlas_tree(cx);
        self.sync_window_title(window, cx);
        let glossary = self.session.read(cx).build_session().keywords(game).ok();
        keywords::set_glossary(window, glossary, cx);
    }

    /// Shows the page and the atlas tree of the active game after a game switch.
    pub(in crate::app) fn follow_game(&mut self, cx: &mut Context<Self>) {
        let game = self.session.read(cx).active_game();
        if game == self.page_game {
            return;
        }
        self.page_game = game;
        self.atlas
            .controller
            .update(cx, |controller, cx| controller.switch_game(game, cx));
        cx.notify();
        // The last build that opens at startup can be of the other game. The window showed no
        // document yet, so what the user opened in the meantime stays.
        if self.active_tab.is_none() {
            return;
        }
        let next = std::mem::replace(&mut self.other_page, GamePage::new());
        let left = GamePage {
            tab: self.active_tab,
            view: self.view,
            builds_home: self.builds_home.take(),
            atlas_home: self.atlas.home.take(),
        };
        let is_other_view = left.visible() != next.visible();
        self.other_page = left;
        self.show_tab(next.tab, cx);
        self.set_view(next.view, cx);
        self.builds_home = next.builds_home;
        self.atlas.home = next.atlas_home;
        // The saved documents can change while a home page is hidden.
        if let Some((home, _)) = &self.builds_home {
            home.update(cx, DocumentHome::reload_list);
        }
        self.reload_atlas_home(cx);
        if is_other_view {
            self.tab_focus = Some(self.default_focus_handle(cx));
        }
    }

    /// Opens the target that waits for its game. A game switch and the first page of a game would
    /// else replace it.
    pub(in crate::app) fn open_waiting_target(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let game = self.page_game;
        let has_page = self.active_tab.is_some();
        let target = self.target.take_if(|(of, _)| has_page && *of == game);
        if let Some((_, target)) = target {
            self.open_target(target, window, cx);
        }
    }

    /// Shows the build of the active game in place of the Atlas tool and the Builds home page.
    pub(in crate::app) fn show_build(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.select_tool(ToolId::Builds, window, cx);
        self.close_builds_home(cx);
    }

    /// Shows the atlas tree that opened. A tree of the other game switches the window to the page
    /// of that game.
    pub(super) fn show_opened_atlas_tree(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let game = self.atlas.controller.read(cx).game();
        if game == self.page_game {
            self.select_tool(ToolId::Atlas, window, cx);
            self.close_atlas_home(cx);
            self.sync_window_title(window, cx);
        } else {
            self.other_page.view = View::Tool(ToolId::Atlas);
            self.other_page.atlas_home = None;
            self.request_switch_game(game, cx);
        }
    }
}
