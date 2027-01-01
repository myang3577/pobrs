//! The app in a window over the game. It shows the open documents of pobrs, takes the keyboard when
//! it opens, and the game gets the keyboard back when the user closes it. A closed window stays
//! hidden, so that it opens again at once and as the user left it.

mod bar;
#[cfg(test)]
mod tests;
mod view;

use gpui::{
    App, AppContext, Bounds, Context, Task, WindowBackgroundAppearance, WindowBounds, WindowHandle,
    WindowKind, WindowOptions, point, size,
};
use pob_core::Game;
use pob_session::SessionId;

use super::documents::{self, ShownDocuments};
use super::{ActiveOverlay, Overlay, input::Screen};
use view::AppView;

/// The part of the height and the width of the game that stays free on each side.
const MARGIN: f64 = 0.04;
/// The largest width for the height of the window. An ultrawide game stays in view at the sides.
const WIDEST: f64 = 16.0 / 9.0;
/// The smallest width of the window in pixels. The pages of the app need it.
const NARROWEST: f64 = 1100.0;

/// The window of the app over the game.
pub(super) struct OverlayApp {
    /// The number of the window in this process.
    number: u64,
    /// The session of its documents.
    session: SessionId,
    /// The window, after it opened.
    window: Option<WindowHandle<AppView>>,
    /// `None` while the window is hidden.
    shown: Option<Shown>,
}

/// The keyboard of a window that the user sees.
#[derive(Debug, Clone, Copy)]
struct Shown {
    /// Whether the window has the keyboard. It is so from the start, because the window takes it.
    has_keyboard: bool,
    /// Whether the window did not have the keyboard at the last look.
    left: bool,
}

impl Shown {
    const NEW: Self = Self {
        has_keyboard: true,
        left: false,
    };
}

impl OverlayApp {
    /// The title of the window, by which the system finds it. The user does not see it.
    fn title(&self) -> String {
        format!("pobrs overlay app {}", self.number)
    }

    pub(super) const fn is_shown(&self) -> bool {
        self.shown.is_some()
    }

    pub(super) fn has_keyboard(&self) -> bool {
        self.shown.is_some_and(|shown| shown.has_keyboard)
    }
}

/// Hides the app over the game, and keeps what the user typed there.
pub(in crate::windows) fn hide_app(cx: &mut App) {
    let Some(active) = cx.try_global::<ActiveOverlay>() else {
        return;
    };
    let overlay = active.overlay.clone();
    let window = overlay.read(cx).app.as_ref().and_then(|app| app.window);
    if let Some(window) = window {
        let _ = window.update(cx, |view, _, cx| view.leave(cx));
    }
    overlay.update(cx, Overlay::hide_app);
}

/// The place of the window in the window `game` of the game, on a screen with `scale` units in one
/// pixel. A small game has no room for a margin.
fn place_in(game: Bounds<f64>, scale: f64) -> Bounds<f64> {
    let height = game.size.height * 2.0f64.mul_add(-MARGIN, 1.0);
    let width = game.size.width * 2.0f64.mul_add(-MARGIN, 1.0);
    let width = width.min(height * WIDEST);
    if width < NARROWEST * scale {
        return game;
    }
    Bounds {
        origin: point(
            game.origin.x + (game.size.width - width) / 2.0,
            game.origin.y + (game.size.height - height) / 2.0,
        ),
        size: size(width, height),
    }
}

impl Overlay {
    /// Shows the app over the window of `game`, in place of the card.
    pub(super) fn open_app(&mut self, game: Game, cx: &mut Context<Self>) {
        self.remove_card(cx);
        let Some(window) = self.input.game_window() else {
            return;
        };
        let middle = point(
            window.origin.x + window.size.width / 2.0,
            window.origin.y + window.size.height / 2.0,
        );
        let Some(screen) = self.input.screen_at(middle, cx) else {
            return;
        };
        let place = place_in(window, screen.scale);
        let Some(shown) = documents::shown(game, cx) else {
            return;
        };
        if let Some(app) = self.app.as_mut().filter(|app| app.session == shown.id) {
            app.shown = Some(Shown::NEW);
            self.show_app(None, place, game, cx);
        } else {
            self.remove_app(cx);
            self.create_app(shown, screen, place, game, cx);
        }
        // The keys of the overlay go back to the system, so that the app can use them.
        self.follow_focus(cx);
    }

    /// Opens a hidden window for the documents `shown`, and shows it.
    fn create_app(
        &mut self,
        shown: ShownDocuments,
        screen: Screen,
        place: Bounds<f64>,
        game: Game,
        cx: &mut Context<Self>,
    ) {
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(screen.window_bounds(place))),
            titlebar: None,
            focus: false,
            show: false,
            kind: WindowKind::PopUp,
            is_movable: false,
            is_resizable: false,
            is_minimizable: false,
            display_id: Some(screen.display),
            window_background: WindowBackgroundAppearance::Opaque,
            ..WindowOptions::default()
        };
        self.apps_opened += 1;
        let app = OverlayApp {
            number: self.apps_opened,
            session: shown.id,
            window: None,
            shown: Some(Shown::NEW),
        };
        let (number, title) = (app.number, app.title());
        self.app = Some(app);
        let overlay = cx.weak_entity();
        let sessions = self.sessions.clone();
        let opening = cx.open_window(options, move |window, cx| {
            window.set_window_title(&title);
            cx.new(|cx| AppView::new(number, shown, sessions, overlay, window, cx))
        });
        self.show_app(Some(opening), place, game, cx);
    }

    /// Shows the window at `place`, after it opened, and gives it the keyboard.
    fn show_app(
        &self,
        opening: Option<Task<gpui::Result<WindowHandle<AppView>>>>,
        place: Bounds<f64>,
        game: Game,
        cx: &mut Context<Self>,
    ) {
        let Some(number) = self.app.as_ref().map(|app| app.number) else {
            return;
        };
        cx.spawn(async move |overlay, cx| {
            if let Some(opening) = opening {
                let opened = opening.await.ok();
                let kept = overlay.update(cx, |overlay, _| overlay.app_opened(number, opened));
                if let Some(window) = opened.filter(|_| !kept.unwrap_or(false)) {
                    // The app closed the window before it opened.
                    let _ = window.update(cx, |_, window, _| window.remove_window());
                    return;
                }
            }
            let shown = overlay.update(cx, |overlay, _| {
                let app = overlay.app_mut(number).filter(|app| app.is_shown())?;
                let (window, title) = (app.window?, app.title());
                Some((window, title, overlay.input.clone()))
            });
            let Ok(Some((window, title, input))) = shown else {
                return;
            };
            // The system can keep a window that it opens out of the menu bar.
            input.move_window(&title, place);
            let _ = window.update(cx, |view, window, cx| view.enter(game, window, cx));
            input.show_window(&title);
            input.focus_window(&title, window.into(), cx);
        })
        .detach();
    }

    /// Keeps the `opened` window of the app `number`. Returns whether the overlay still has it.
    fn app_opened(&mut self, number: u64, opened: Option<WindowHandle<AppView>>) -> bool {
        let Some(app) = self.app_mut(number) else {
            return false;
        };
        app.window = opened;
        if opened.is_none() {
            self.app = None;
        }
        true
    }

    /// The window of the app, if it is the window `number`.
    fn app_mut(&mut self, number: u64) -> Option<&mut OverlayApp> {
        self.app.as_mut().filter(|app| app.number == number)
    }

    /// Whether the user sees the app.
    pub(super) fn shows_app(&self) -> bool {
        self.app.as_ref().is_some_and(OverlayApp::is_shown)
    }

    /// Whether the user sees the app with the documents of the session `id`.
    pub(super) fn shows_app_of(&self, id: SessionId) -> bool {
        self.app
            .as_ref()
            .is_some_and(|app| app.is_shown() && app.session == id)
    }

    /// Closes the app. The game gets the keyboard back when the app had it.
    pub(super) fn close_app(&mut self, cx: &mut Context<Self>) {
        let had_keyboard = self.app.as_ref().is_some_and(OverlayApp::has_keyboard);
        if had_keyboard {
            // Windows lets only the app with the keyboard give it away, so this comes before the
            // window hides.
            self.input.focus_game();
        }
        self.hide_app(cx);
    }

    /// Hides the window of the app, and leaves the keyboard to the system.
    pub(super) fn hide_app(&mut self, cx: &mut Context<Self>) {
        let Some(app) = self.app.as_mut().filter(|app| app.is_shown()) else {
            return;
        };
        app.shown = None;
        // The task that opens the window sees that it must stay hidden.
        let Some(window) = app.window else {
            return;
        };
        let (number, title) = (app.number, app.title());
        let input = self.input.clone();
        cx.spawn(async move |overlay, cx| {
            let _ = window.update(cx, |view, _, cx| view.leave(cx));
            let is_hidden = overlay.update(cx, |overlay, _| {
                overlay.app_mut(number).is_some_and(|app| !app.is_shown())
            });
            if is_hidden.unwrap_or(false) {
                input.hide_window(&title);
            }
        })
        .detach();
    }

    /// Closes the window of the app for good.
    pub(super) fn remove_app(&mut self, cx: &mut Context<Self>) {
        if let Some(window) = self.app.take().and_then(|app| app.window) {
            cx.defer(move |cx| {
                let _ = window.update(cx, |view, window, cx| {
                    view.leave(cx);
                    window.remove_window();
                });
            });
        }
    }

    /// Closes the window of the app when it shows the documents of the session `id`.
    pub(super) fn forget_app(&mut self, id: SessionId, cx: &mut Context<Self>) {
        if self.app.as_ref().is_some_and(|app| app.session == id) {
            self.remove_app(cx);
        }
    }

    /// Hides the app when it does not have the keyboard at two looks: the user went back to the
    /// game with a click, or to another app. The keyboard can be between two windows at one look.
    /// While the overlay is off, no hidden window stays.
    pub(super) fn follow_app(&mut self, is_on: bool, cx: &mut Context<Self>) {
        let Some(app) = &mut self.app else {
            return;
        };
        let Some(shown) = &mut app.shown else {
            if !is_on {
                self.remove_app(cx);
            }
            return;
        };
        let left_before = std::mem::replace(&mut shown.left, !shown.has_keyboard);
        if left_before && !shown.has_keyboard {
            self.hide_app(cx);
        }
    }
}
