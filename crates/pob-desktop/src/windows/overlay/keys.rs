//! The keys of the overlay in a game.

use std::time::{Duration, Instant};

use pob_core::Game;
use pob_session::settings::overlay::{ChatText, OverlayAction, OverlayKey, OverlaySettings};

use super::input::KeyRepeat;

/// What a key press does in the game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum KeyPress {
    /// Checks the price of the item under the cursor.
    CheckPrice,
    /// Opens the wiki page of the item under the cursor.
    OpenWiki,
    /// Opens the item under the cursor in the Database.
    OpenDatabase,
    /// Sends the text to the chat.
    Chat(ChatText),
    /// Opens the app over the game, or closes it.
    OpenApp,
    /// Closes the window of the overlay.
    Close,
}

/// A key and what it does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct GameKey {
    pub(super) key: OverlayKey,
    pub(super) press: KeyPress,
}

/// The key that closes a window of the overlay while the game has the keyboard.
pub(super) const CLOSE_KEY: GameKey = GameKey {
    key: OverlayKey::ESC,
    press: KeyPress::Close,
};

/// The keys of `settings` that work in `game`.
pub(super) fn game_keys(settings: &OverlaySettings, game: Game) -> Vec<GameKey> {
    let actions = [
        (OverlayAction::OpenApp, KeyPress::OpenApp),
        (OverlayAction::CheckPrice, KeyPress::CheckPrice),
        (OverlayAction::OpenDatabase, KeyPress::OpenDatabase),
        (OverlayAction::OpenWiki, KeyPress::OpenWiki),
    ];
    let actions = actions.map(|(action, press)| GameKey {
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
    actions.into_iter().chain(chat).collect()
}

/// The time by which the system can be late with a later repeat of a key.
const REPEAT_MARGIN: Duration = Duration::from_millis(100);

/// Finds the presses that come from a key that the user still holds. The system reports such a
/// repeat as a new press, because the overlay releases the key.
#[derive(Debug, Default)]
pub(super) struct HeldKey {
    last: Option<LastPress>,
}

#[derive(Debug)]
struct LastPress {
    key: OverlayKey,
    at: Instant,
    is_repeat: bool,
}

impl HeldKey {
    /// Whether the press of `key` at `now` is a repeat. The first repeat comes at a known time
    /// after the press, so a quicker second press is from the user.
    pub(super) fn is_repeat(&mut self, key: OverlayKey, now: Instant, repeat: KeyRepeat) -> bool {
        let is_repeat = self.last.as_ref().is_some_and(|last| {
            let time = now.duration_since(last.at);
            last.key == key
                && if last.is_repeat {
                    time <= repeat.interval + REPEAT_MARGIN
                } else {
                    (repeat.delay * 3 / 4..=repeat.delay * 5 / 4).contains(&time)
                }
        });
        self.last = Some(LastPress {
            key,
            at: now,
            is_repeat,
        });
        is_repeat
    }
}
