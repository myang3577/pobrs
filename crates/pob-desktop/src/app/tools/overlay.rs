//! The page of the in-game overlay. It belongs to no tool: the open documents stay as they are.

use gpui::{AppContext, Context, Window};

use super::DesktopApp;
use crate::rail::View;
use crate::windows::overlay::page::OverlayPage;
use crate::windows::sessions;

impl DesktopApp {
    /// Shows the page of the overlay. The page stays in the window, with the chat keys that the
    /// user did not complete.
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
