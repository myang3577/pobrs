//! The page of the in-game overlay, and the shell in the window of the overlay over the game.

use gpui::{AnyView, AppContext, Context, Window};
use pob_core::Game;

use super::{DesktopApp, Documents};
use crate::app::title::Frame;
use crate::rail::View;
use crate::windows::overlay::page::OverlayPage;
use crate::windows::sessions;

impl DesktopApp {
    /// Creates the shell for the window of the overlay over the game, with `bar` above it.
    pub(crate) fn over_game(
        documents: Documents,
        bar: AnyView,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        Self::in_frame(Frame::OverGame(bar), documents, window, cx)
    }

    /// Shows the documents of `game` in the window over the game, which shows again, and the notice
    /// that came while it was hidden.
    pub(crate) fn enter(&mut self, game: Game, window: &mut Window, cx: &mut Context<Self>) {
        self.request_switch_game(game, cx);
        self.show_notice(window, cx);
    }

    /// Keeps what the user typed in the editor that has the focus, before the window hides.
    pub(crate) fn commit_drafts(&self, cx: &mut Context<Self>) {
        self.commit_party_draft(cx);
        if let Some(page) = &self.overlay_page {
            page.update(cx, |page, cx| page.save_last_texts(cx));
        }
    }

    /// Shows the page of the overlay, which belongs to no tool: the open documents stay as they
    /// are. The page stays in the window, with the chat keys that the user did not complete.
    pub(super) fn open_overlay_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.view == View::Overlay {
            return;
        }
        if let Some(page) = &self.overlay_page {
            page.update(cx, |page, cx| page.open(window, cx));
        } else {
            let sessions = sessions(cx);
            self.overlay_page = Some(cx.new(|cx| OverlayPage::new(sessions, window, cx)));
        }
        self.set_view(View::Overlay, cx);
        self.focus_shown_page(window, cx);
    }
}

#[cfg(test)]
#[path = "overlay_tests.rs"]
mod tests;
