//! The database of the game. It belongs to no tool: the open documents stay as they are.

use gpui::{AppContext, Context, Entity, Window};
use pob_core::Game;
use pob_session::database::EntryId;

use super::DesktopApp;
use crate::home::database::{DatabaseEvent, DatabasePage};
use crate::rail::{ToolId, View};

impl DesktopApp {
    /// The Database page, after the user opened it.
    #[cfg(test)]
    pub(crate) const fn database_page(&self) -> Option<&Entity<DatabasePage>> {
        self.database_page.as_ref()
    }

    /// Opens the Database page from the rail or from a command. As with an open tool, the open page
    /// returns to its start.
    pub(super) fn select_database_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.view == View::Database
            && let Some(page) = &self.database_page
        {
            page.update(cx, |page, cx| page.show_overview(window, cx));
        } else {
            self.show_database_page(window, cx);
        }
    }

    /// Shows the database of the active game. The page keeps the place of each game.
    pub(super) fn show_database_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.made_database_page(window, cx);
        self.set_view(View::Database, cx);
        self.focus_shown_page(window, cx);
    }

    /// The Database page, which the first call creates.
    fn made_database_page(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<DatabasePage> {
        if let Some(page) = &self.database_page {
            return page.clone();
        }
        let session = self.session.clone();
        let page = cx.new(|cx| DatabasePage::new(session, window, cx));
        cx.subscribe_in(&page, window, |this, _, event, window, cx| match *event {
            DatabaseEvent::ShowOnAtlas(node) => this.show_on_atlas(node, window, cx),
        })
        .detach();
        cx.observe(&page, |this, _, cx| this.record_place(cx))
            .detach();
        self.database_page = Some(page.clone());
        page
    }

    /// Shows the entry `id` of `game`. The entry of the other game shows after the switch to it.
    pub(super) fn show_entry_of(
        &mut self,
        game: Game,
        id: EntryId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_popovers(cx);
        // A window without a document keeps its page during the switch.
        if game == self.page_game || self.active_tab.is_none() {
            self.show_database_page(window, cx);
        } else {
            self.other_page.show_database();
        }
        let page = self.made_database_page(window, cx);
        page.update(cx, |page, cx| page.open_entry_of(game, id, window, cx));
    }

    /// Shows the passive `node` on the open atlas tree. The tree stays as it is.
    fn show_on_atlas(&mut self, node: u32, window: &mut Window, cx: &mut Context<Self>) {
        self.close_atlas_home(cx);
        self.select_tool(ToolId::Atlas, window, cx);
        self.atlas
            .workspace
            .update(cx, |workspace, cx| workspace.show_passive(node, cx));
    }
}

#[cfg(test)]
#[path = "database_tests.rs"]
mod tests;
