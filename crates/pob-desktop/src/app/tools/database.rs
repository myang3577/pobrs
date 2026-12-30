//! The database of the game. It belongs to no tool: the open documents stay as they are.

#[cfg(test)]
use gpui::Entity;
use gpui::{AppContext, Context, Window};

use super::DesktopApp;
use crate::home::database::DatabasePage;
use crate::rail::View;

impl DesktopApp {
    /// The Database page, after the user opened it.
    #[cfg(test)]
    pub(crate) const fn database_page(&self) -> Option<&Entity<DatabasePage>> {
        self.database_page.as_ref()
    }

    /// Shows the database of the active game. The page keeps the place of each game.
    pub(super) fn open_database_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.view == View::Database {
            return;
        }
        if self.database_page.is_none() {
            let session = self.session.clone();
            self.database_page = Some(cx.new(|cx| DatabasePage::new(session, window, cx)));
        }
        self.set_view(View::Database, cx);
        self.focus_shown_page(window, cx);
    }
}

#[cfg(test)]
#[path = "database_tests.rs"]
mod tests;
