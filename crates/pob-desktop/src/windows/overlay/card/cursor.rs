//! Closes the price of an item when the cursor leaves the item, as other price check overlays do.
//! The user holds the modifier of the key to move into the card, and a click keeps the card open.

use std::time::Duration;

use gpui::Context;
use pob_session::settings::overlay::OverlayAction;

use super::place::CardPlace;
use super::{CardUse, Overlay};
use crate::windows::overlay::input::HeldModifier;

/// The time between two looks at the cursor.
pub(in crate::windows::overlay) const CURSOR_INTERVAL: Duration = Duration::from_millis(30);

impl Overlay {
    /// Follows the cursor until the card `number` closes or the user clicks it.
    pub(super) fn watch_cursor(number: u64, cx: &Context<Self>) {
        cx.spawn(async move |overlay, cx| {
            loop {
                cx.background_executor().timer(CURSOR_INTERVAL).await;
                let follows = overlay.update(cx, |overlay, cx| overlay.follow_cursor(number, cx));
                if !follows.unwrap_or(false) {
                    return;
                }
            }
        })
        .detach();
    }

    /// Closes the card `number` when the cursor left it, or when the cursor left the item and was
    /// not in the card. Returns whether the card still needs looks at the cursor.
    fn follow_cursor(&mut self, number: u64, cx: &mut Context<Self>) -> bool {
        let Some(card) = self.card.as_ref().filter(|card| card.number == number) else {
            return false;
        };
        let left = match card.used {
            CardUse::Clicked => return false,
            CardUse::Entered => self.input.cursor().is_some_and(|at| card.is_outside(at)),
            CardUse::Unused => self.left_item(&card.place),
        };
        if left {
            self.close_card(cx);
        }
        !left
    }

    /// Whether the cursor left the item of `place`, and the user does not go to the card.
    pub(super) fn left_item(&self, place: &CardPlace) -> bool {
        let cursor = self.input.cursor();
        cursor.is_some_and(|at| place.is_off_item(at)) && !self.keeps_price()
    }

    /// Whether the user holds the modifier that keeps the price open away from the item: the one of
    /// the price check key. It is `Ctrl` for a key without `Ctrl` and `Alt`, because Windows does
    /// not know that the user holds `Shift` after the overlay released it for the copy.
    pub(in crate::windows::overlay) fn keeps_price(&self) -> bool {
        let settings = self.sessions.overlay();
        let key = settings.key(OverlayAction::CheckPrice).modifiers();
        self.input.is_held(if key.alt && !key.ctrl {
            HeldModifier::Alt
        } else {
            HeldModifier::Ctrl
        })
    }

    /// Keeps the card `number` open after a click in it, wherever the cursor goes.
    pub(super) fn click_card(&mut self, number: u64, cx: &Context<Self>) {
        if let Some(card) = self.open_card_mut(number) {
            card.used = CardUse::Clicked;
        }
        self.raise_preview(number, cx);
    }
}
