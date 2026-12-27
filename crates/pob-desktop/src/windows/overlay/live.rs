//! The notice that the overlay is on, which a game shows one time after it starts.

use gpui::Context;
use pob_session::settings::overlay::{OverlayAction, OverlayKey, OverlaySettings};

use super::Overlay;
use super::card::CardContent;

/// The keys that the notice tells.
pub(super) struct LiveKeys {
    pub(super) check_price: OverlayKey,
    pub(super) open_settings: OverlayKey,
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
        let keys = LiveKeys {
            check_price: settings.key(OverlayAction::CheckPrice),
            open_settings: settings.key(OverlayAction::OpenSettings),
        };
        self.open_card(CardContent::Live(keys), cx);
        // The game can have no window yet.
        if self.card.is_some() {
            self.announced.insert(process);
        }
    }
}
