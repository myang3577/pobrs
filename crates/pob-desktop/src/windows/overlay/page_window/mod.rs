//! The settings page in a window over the game. It takes the keyboard when it opens, and the game
//! gets the keyboard back when the user closes it.

#[cfg(test)]
mod tests;
mod view;

use gpui::{
    AppContext, Context, WindowBackgroundAppearance, WindowBounds, WindowHandle, WindowKind,
    WindowOptions, point,
};

use super::Overlay;
use view::PageView;

/// The open window of the page.
pub(super) struct PageWindow {
    /// The number of the window in this process.
    number: u64,
    /// The window, after it opened.
    window: Option<WindowHandle<PageView>>,
    /// Whether the window has the keyboard. It is so from the start, because the window takes it.
    pub(super) has_keyboard: bool,
    /// Whether neither the game nor the window had the keyboard at the last look.
    left: bool,
}

impl Overlay {
    /// Opens the page over the window of the game, in place of the card.
    pub(super) fn open_page(&mut self, cx: &mut Context<Self>) {
        self.remove_card(cx);
        let Some(game) = self.input.game_window() else {
            return;
        };
        let middle = point(
            game.origin.x + game.size.width / 2.,
            game.origin.y + game.size.height / 2.,
        );
        let Some(screen) = self.input.screen_at(middle, cx) else {
            return;
        };
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(screen.window_bounds(game))),
            titlebar: None,
            focus: false,
            kind: WindowKind::PopUp,
            is_movable: false,
            is_resizable: false,
            is_minimizable: false,
            display_id: Some(screen.display),
            window_background: WindowBackgroundAppearance::Transparent,
            ..WindowOptions::default()
        };
        self.pages_opened += 1;
        let number = self.pages_opened;
        // The system finds the window by its title. The user does not see it.
        let title = format!("pobrs overlay page {number}");
        self.page = Some(PageWindow {
            number,
            window: None,
            has_keyboard: true,
            left: false,
        });
        let overlay = cx.weak_entity();
        let sessions = self.sessions.clone();
        let window_title = title.clone();
        let opening = cx.open_window(options, move |window, cx| {
            window.set_window_title(&window_title);
            cx.new(|cx| PageView::new(number, sessions, overlay, window, cx))
        });
        cx.spawn(async move |overlay, cx| {
            let opened = opening.await.ok();
            let input = overlay.update(cx, |overlay, _| {
                let page = overlay.open_page_mut(number)?;
                page.window = opened;
                if opened.is_none() {
                    overlay.page = None;
                }
                Some(overlay.input.clone())
            });
            let Some(window) = opened else {
                return;
            };
            if let Ok(Some(input)) = input {
                // The system can keep a window that it opens out of the menu bar.
                input.move_window(&title, game);
                input.focus_window(&title, window.into(), cx);
            } else {
                // The page closed before its window opened.
                let _ = window.update(cx, |_, window, _| window.remove_window());
            }
        })
        .detach();
        // The keys of the overlay go back to the system, so that the page can record them.
        self.follow_focus(cx);
    }

    /// The open window of the page, if it is the window `number`.
    fn open_page_mut(&mut self, number: u64) -> Option<&mut PageWindow> {
        self.page.as_mut().filter(|page| page.number == number)
    }

    /// Closes the page. The game gets the keyboard back when the page had it. Do not call this
    /// during an update of the window of the page.
    pub(super) fn close_page(&mut self, cx: &mut Context<Self>) {
        if self.remove_page(cx).is_some_and(|page| page.has_keyboard) {
            self.input.focus_game();
        }
    }

    pub(super) fn remove_page(&mut self, cx: &mut Context<Self>) -> Option<PageWindow> {
        let page = self.page.take()?;
        if let Some(window) = page.window {
            let _ = window.update(cx, |_, window, _| window.remove_window());
        }
        Some(page)
    }

    /// Closes the page when another app has the keyboard at two looks. The keyboard can be between
    /// the game and the page at one look.
    pub(super) fn follow_page(&mut self, game_has_keyboard: bool, cx: &mut Context<Self>) {
        let Some(page) = &mut self.page else {
            return;
        };
        let left = !game_has_keyboard && !page.has_keyboard;
        if left && page.left {
            self.remove_page(cx);
        } else {
            page.left = left;
        }
    }
}
