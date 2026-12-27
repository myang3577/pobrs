//! The notice that the overlay is on, which a game shows one time after it starts.

use gpui::Context;
use pob_session::settings::overlay::{OverlayAction, OverlayKey, OverlaySettings};

use super::Overlay;
use super::card::CardContent;

/// What the notice tells. It has only the keys that the overlay got from the system.
pub(super) struct LiveNotice {
    /// The process of the game.
    pub(super) process: u32,
    pub(super) check_price: Option<OverlayKey>,
    pub(super) open_settings: Option<OverlayKey>,
}

impl Overlay {
    /// Tells that the overlay is on when a game gets the keyboard for the first time after the game
    /// started or the overlay went on.
    pub(super) fn announce(&mut self, settings: &OverlaySettings, cx: &mut Context<Self>) {
        if self.game.is_none() || self.card.is_some() || self.page.is_some() {
            return;
        }
        let Some(process) = self.input.focused_process() else {
            return;
        };
        if self.announced.contains(&process) {
            return;
        }
        let key = |action| {
            let key = settings.key(action);
            (!self.refused_keys.contains(&key)).then_some(key)
        };
        let notice = LiveNotice {
            process,
            check_price: key(OverlayAction::CheckPrice),
            open_settings: key(OverlayAction::OpenSettings),
        };
        self.open_card(CardContent::Live(notice), cx);
        // The game can have no window yet.
        if self.card.is_some() {
            self.announced.insert(process);
        }
    }
}
