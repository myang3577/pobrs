//! The notice that the overlay is on, which a game shows one time after it starts.

use gpui::Context;
use pob_session::settings::overlay::{OverlayAction, OverlayKey, OverlaySettings};

use super::Overlay;
use super::card::CardContent;

/// What the notice tells.
pub(super) struct LiveNotice {
    /// The process of the game.
    pub(super) process: u32,
    /// The key of the price check, if the overlay got it from the system.
    pub(super) check_price: Option<OverlayKey>,
    /// The key of the settings, if the overlay got it from the system.
    pub(super) open_settings: Option<OverlayKey>,
    /// The keys of the overlay in this game that the system refused.
    pub(super) refused: Vec<OverlayKey>,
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
            refused: self
                .keys
                .iter()
                .map(|entry| entry.key)
                .filter(|key| self.refused_keys.contains(key))
                .collect(),
        };
        self.open_card(CardContent::Live(notice), cx);
        // The game can have no window yet.
        if self.card.is_some() {
            self.announced.insert(process);
        }
    }
}
