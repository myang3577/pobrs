//! The settings page of the overlay. The app shows it as the Overlay page, and the overlay shows it
//! in a window over the game. A change applies at once: the page writes the settings, and the other
//! page and the overlay read them.

mod chat_rows;
mod key_button;
mod leagues;
mod record;
mod render;
#[cfg(test)]
mod tests;

use std::time::Duration;

use gpui::{Context, FocusHandle, Focusable, ScrollHandle, Subscription, Task, Window};
use pob_core::Game;
use pob_session::Sessions;
use pob_session::settings::overlay::{OverlayAction, OverlayKey, OverlaySettings};
use rustc_hash::{FxHashMap, FxHashSet};

use crate::dialogs::trade::site::TradeSite;
use chat_rows::ChatRow;
use leagues::LeagueChoice;
use record::Recording;
pub(super) use record::overlay_key;

/// The time between two looks at the settings, which the other page and the tray can change.
const SETTINGS_INTERVAL: Duration = Duration::from_millis(200);

/// The settings page.
pub(crate) struct OverlayPage {
    sessions: Sessions,
    /// The settings that the page shows.
    settings: OverlaySettings,
    /// Why the last key of an action was refused.
    key_errors: FxHashMap<OverlayAction, String>,
    /// The keys that the system refused when the overlay tried them last.
    refused_keys: FxHashSet<OverlayKey>,
    /// The focus of the key button of each action, in the order of [`OverlayAction::ALL`].
    key_focus: [FocusHandle; 3],
    rows: Vec<ChatRow>,
    /// The number of rows that the page made, for the ID of the next one.
    rows_made: usize,
    recording: Option<Recording>,
    leagues: [LeagueChoice; 2],
    /// Why the last change was not saved.
    save_error: Option<String>,
    /// Whether the system does not let the app send keys.
    lacks_permission: bool,
    scroll: ScrollHandle,
    focus: FocusHandle,
    _follow: Task<()>,
    _sites: Subscription,
}

impl OverlayPage {
    pub(crate) fn new(sessions: Sessions, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let follow = cx.spawn_in(window, async move |page, cx| {
            loop {
                cx.background_executor().timer(SETTINGS_INTERVAL).await;
                if page.update_in(cx, Self::follow).is_err() {
                    break;
                }
            }
        });
        let mut page = Self {
            settings: sessions.overlay(),
            sessions,
            key_errors: FxHashMap::default(),
            refused_keys: FxHashSet::default(),
            key_focus: OverlayAction::ALL.map(|_| cx.focus_handle()),
            rows: Vec::new(),
            rows_made: 0,
            recording: None,
            leagues: [Game::Poe1, Game::Poe2].map(|game| LeagueChoice::new(game, window, cx)),
            save_error: None,
            lacks_permission: false,
            scroll: ScrollHandle::new(),
            focus: cx.focus_handle(),
            _follow: follow,
            _sites: cx.observe_global::<TradeSite>(Self::show_leagues),
        };
        page.show_rows(window, cx);
        page.open(window, cx);
        // The window can close, or the app can quit, while the user still types.
        cx.on_release(|page, cx| page.save_last_texts(cx)).detach();
        page
    }

    /// Reads what can change while the page is hidden, and loads a league list that failed again.
    pub(crate) fn open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.lacks_permission = !super::may_send_keys(cx);
        for league in &self.leagues {
            league.retry(cx);
        }
        self.follow(window, cx);
        self.show_leagues(cx);
        self.refresh_errors(cx);
    }

    /// Shows a change of the settings from another place, and the keys that the system refuses.
    /// Hides the request for the permission after the user gives it.
    fn follow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.lacks_permission && super::may_send_keys(cx) {
            self.lacks_permission = false;
            cx.notify();
        }
        let refused_keys = super::refused_keys(cx);
        if refused_keys != self.refused_keys {
            self.refused_keys = refused_keys;
            cx.notify();
        }
        let settings = self.sessions.overlay();
        if settings != self.settings {
            self.settings = settings;
            self.show_rows(window, cx);
            self.show_leagues(cx);
        }
    }

    /// Saves `settings`. When that fails, the overlay keeps its settings, and the page shows why.
    fn save(&mut self, settings: OverlaySettings, cx: &mut Context<Self>) -> bool {
        cx.notify();
        self.store(settings)
    }

    /// Does the work of [`Self::save`], also when no window shows the page any more.
    fn store(&mut self, settings: OverlaySettings) -> bool {
        match self.sessions.set_overlay(settings.clone()) {
            Ok(()) => {
                self.settings = settings;
                self.save_error = None;
                true
            }
            Err(err) => {
                self.save_error = Some(format!("Couldn't save your overlay settings. {err}"));
                false
            }
        }
    }

    /// Turns the overlay on or off.
    fn set_enabled(&mut self, enabled: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.follow(window, cx);
        let mut settings = self.settings.clone();
        settings.set_enabled(enabled);
        self.save(settings, cx);
    }

    /// Gives all keys their defaults. It also removes the rows that are not complete.
    fn reset_keys(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.follow(window, cx);
        let mut settings = self.settings.clone();
        settings.reset_keys();
        if self.save(settings, cx) {
            self.recording = None;
            self.key_errors.clear();
            self.rows.clear();
            self.show_rows(window, cx);
        }
    }
}

impl Focusable for OverlayPage {
    fn focus_handle(&self, _: &gpui::App) -> FocusHandle {
        self.focus.clone()
    }
}
