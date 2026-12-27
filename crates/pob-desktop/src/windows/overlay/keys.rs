//! The keys of the overlay in a game.

use pob_core::Game;
use pob_session::settings::overlay::{ChatText, OverlayAction, OverlayKey, OverlaySettings};

/// What a key press does in the game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum KeyPress {
    /// Checks the price of the item under the cursor.
    CheckPrice,
    /// Opens the wiki page of the item under the cursor.
    OpenWiki,
    /// Sends the text to the chat.
    Chat(ChatText),
    /// Closes the card of the overlay.
    CloseCard,
}

/// A key and what it does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct GameKey {
    pub(super) key: OverlayKey,
    pub(super) press: KeyPress,
}

/// The key that closes a card while the game has the keyboard.
pub(super) const CLOSE_KEY: GameKey = GameKey {
    key: OverlayKey::ESC,
    press: KeyPress::CloseCard,
};

/// The keys of `settings` that work in `game`.
pub(super) fn game_keys(settings: &OverlaySettings, game: Game) -> Vec<GameKey> {
    let items = [
        (OverlayAction::CheckPrice, KeyPress::CheckPrice),
        (OverlayAction::OpenWiki, KeyPress::OpenWiki),
    ];
    let items = items.map(|(action, press)| GameKey {
        key: settings.key(action),
        press,
    });
    let chat = settings
        .chat_keys()
        .into_iter()
        .filter(|chat| chat.games.includes(game))
        .map(|chat| GameKey {
            key: chat.key,
            press: KeyPress::Chat(chat.text),
        });
    items.into_iter().chain(chat).collect()
}
