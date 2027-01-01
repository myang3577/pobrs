//! The app in a window over the game. It shows the open documents of pobrs, takes the keyboard when
//! it opens, and the game gets the keyboard back when the user closes it. A closed window stays
//! hidden, so that it opens again at once and as the user left it.

mod bar;
#[cfg(test)]
mod tests;
pub(super) mod view;

use gpui::{
    App, AppContext, Bounds, Context, Entity, Task, WindowBackgroundAppearance, WindowBounds,
    WindowHandle, WindowKind, WindowOptions, point, size,
};
use pob_core::Game;
use pob_session::SessionId;
use pob_session::database::EntryId;

use super::card::Card;
use super::documents::{self, ShownDocuments};
use super::{ActiveOverlay, CoveredPrice, Overlay, input::Screen};
use crate::dialogs::quick_switcher::SwitcherTarget;
use crate::session::SessionController;
use view::{AppView, leave};

/// The part of the height and the width of the game that stays free on each side.
const MARGIN: f64 = 0.04;
/// The largest width for the height of the window. An ultrawide game stays in view at the sides.
const WIDEST: f64 = 16.0 / 9.0;
/// The smallest width of the window in pixels. The pages of the app need it.
const NARROWEST: f64 = 1100.0;

/// The game that the user plays, and what the app opens there. Without a target, it shows the page
/// that the user left.
type AppTarget = (Game, Option<SwitcherTarget>);

/// The window of the app over the game.
pub(super) struct OverlayApp {
    /// The number of the window in this process.
    number: u64,
    /// The session of its documents.
    session: SessionId,
    controller: Entity<SessionController>,
    /// The window, after it opened.
    window: Option<WindowHandle<AppView>>,
    /// `None` while the window is hidden.
    shown: Option<Shown>,
}

/// The looks that a new window waits for the keyboard. Windows can refuse it, for example while the
/// user holds a mouse button in the game.
const KEYBOARD_LOOKS: u8 = 5;

/// The keyboard of a window that the user sees.
#[derive(Debug, Clone, Copy)]
struct Shown {
    /// Whether the window has the keyboard. The window tells this when it gets or loses it.
    has_keyboard: bool,
    /// The looks that the window still waits for the keyboard after it opened.
    waits: u8,
    /// Whether the window did not have the keyboard at the last look.
    left: bool,
}

impl Shown {
    const NEW: Self = Self {
        has_keyboard: false,
        waits: KEYBOARD_LOOKS,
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
        leave(window, cx);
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
    /// Shows the app over the window of `game`, in place of the card. With `entry`, the app shows
    /// this entry of the Database.
    pub(super) fn open_app(&mut self, game: Game, entry: Option<EntryId>, cx: &mut Context<Self>) {
        // While the card has the keyboard, the system does not name the window of the game.
        let card = self.card.as_ref().filter(|card| card.has_keyboard);
        let below_card = card.map(Card::game_window);
        let price = self.shown_price(cx);
        self.covered_price = price.map(|content| CoveredPrice {
            content,
            left: false,
        });
        self.remove_card(cx);
        let Some(window) = below_card.or_else(|| self.input.game_window()) else {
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
        let target = (game, entry.map(SwitcherTarget::Database));
        let Some(shown) = documents::shown(game, cx) else {
            return;
        };
        if let Some(app) = self.app.as_mut().filter(|app| app.session == shown.id) {
            app.shown = Some(Shown::NEW);
            self.show_app(None, place, target, cx);
        } else {
            self.remove_app(cx);
            self.create_app(shown, screen, place, target, cx);
        }
    }

    /// Opens a hidden window for the documents `shown`, and shows it.
    fn create_app(
        &mut self,
        shown: ShownDocuments,
        screen: Screen,
        place: Bounds<f64>,
        (game, target): AppTarget,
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
            controller: shown.documents.session.clone(),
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
        let target = target.unwrap_or(SwitcherTarget::Page(self.app_page));
        self.show_app(Some(opening), place, (game, Some(target)), cx);
    }

    /// Shows the window at `place`, after it opened, and gives it the keyboard.
    fn show_app(
        &self,
        opening: Option<Task<gpui::Result<WindowHandle<AppView>>>>,
        place: Bounds<f64>,
        (game, target): AppTarget,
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
            let _ = window.update(cx, |view, window, cx| {
                view.enter(game, target, window, cx);
            });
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

    /// Closes the app. The game gets the keyboard back when the app had it. The price check from
    /// which the user opened the app shows again.
    pub(super) fn close_app(&mut self, cx: &mut Context<Self>) {
        let had_keyboard = self.app.as_ref().is_some_and(OverlayApp::has_keyboard);
        if had_keyboard {
            // Windows lets only the app with the keyboard give it away, so this comes before the
            // window hides.
            self.input.focus_game();
        }
        let price = self.covered_price.take();
        self.hide_app(cx);
        self.covered_price = price;
        self.return_to_price(cx);
    }

    /// Shows the price check again from which the user opened the app, when the game has the
    /// keyboard.
    pub(super) fn return_to_price(&mut self, cx: &mut Context<Self>) {
        if self.focused_game().is_some()
            && let Some(price) = self.covered_price.take()
        {
            self.open_card(price.content, cx);
        }
    }

    /// Hides the window of the app, and leaves the keyboard to the system. The price check does not
    /// show again.
    pub(super) fn hide_app(&mut self, cx: &mut Context<Self>) {
        self.covered_price = None;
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
            leave(window, cx);
            let is_hidden = overlay.update(cx, |overlay, _| {
                overlay.app_mut(number).is_some_and(|app| !app.is_shown())
            });
            if is_hidden.unwrap_or(false) {
                input.hide_window(&title);
            }
        })
        .detach();
    }

    /// Closes the window of the app for good. The next one opens on the same page.
    pub(super) fn remove_app(&mut self, cx: &mut Context<Self>) {
        if let Some(window) = self.app.take().and_then(|app| app.window) {
            let view = window.read(cx).ok();
            if let Some(page) = view.and_then(|view| view.app.read(cx).active_page()) {
                self.app_page = page;
            }
            cx.defer(move |cx| {
                leave(window, cx);
                let _ = window.update(cx, |_, window, _| window.remove_window());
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
        if shown.has_keyboard {
            shown.left = false;
        } else if shown.waits > 0 {
            if let Some(window) = app.window {
                shown.waits -= 1;
                let title = app.title();
                self.focus_app_again(title, window, cx);
            }
        } else if std::mem::replace(&mut shown.left, true) {
            self.hide_app(cx);
        }
    }

    /// Gives the keyboard to the window of the app while the game still has it.
    fn focus_app_again(
        &self,
        title: String,
        window: WindowHandle<AppView>,
        cx: &mut Context<Self>,
    ) {
        if self.input.focused_game().is_some() {
            let input = self.input.clone();
            cx.spawn(async move |_, cx| input.focus_window(&title, window.into(), cx))
                .detach();
        }
    }

    /// Follows the keyboard of the window `number`. The keys of the overlay go back to the system
    /// when the window gets it, so that the app can use them.
    fn app_activated(&mut self, number: u64, has_keyboard: bool, cx: &mut Context<Self>) {
        let app = self.app_mut(number);
        let Some(shown) = app.and_then(|app| app.shown.as_mut()) else {
            return;
        };
        shown.has_keyboard = has_keyboard;
        if has_keyboard {
            shown.waits = 0;
            self.follow_focus(cx);
        }
    }

    /// The window with the app, while the user sees it.
    pub(super) fn shown_window(&self) -> Option<WindowHandle<AppView>> {
        self.app
            .as_ref()
            .filter(|app| app.is_shown())
            .and_then(|app| app.window)
    }

    /// The documents that the user sees over the game.
    pub(super) fn shown_session(&self) -> Option<&Entity<SessionController>> {
        let app = self.app.as_ref().filter(|app| app.is_shown())?;
        Some(&app.controller)
    }
}
