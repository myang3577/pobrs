//! The system calls of the overlay: which game has the keyboard, the global keys, and the keys that
//! the overlay sends to the game.

mod native;

use gpui::{App, ClipboardItem};
use pob_core::Game;
use pob_session::settings::overlay::OverlayKey;

pub use native::{NativeInput, NativeInputError};

/// The presses of the global keys. A key that the user holds gives one press.
pub type KeyPresses = async_channel::Receiver<OverlayKey>;

/// A key, or a key with a modifier, that the overlay sends to the game.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stroke {
    /// Opens the chat, or sends its line.
    Enter,
    /// Selects the text of the chat line.
    SelectAll,
    /// Pastes the clipboard in the chat line.
    Paste,
    /// Copies the text of the item under the cursor.
    CopyItem,
}

/// The system calls of the overlay.
pub trait GameInput {
    /// The game whose window has the keyboard.
    fn focused_game(&self) -> Option<Game>;

    /// Makes `key` a global key. Returns `false` if the system refuses it, for example because
    /// another app has it.
    fn register(&self, key: OverlayKey) -> bool;

    /// Gives `key` back to the other apps.
    fn unregister(&self, key: OverlayKey);

    /// Whether the system lets the app send keys.
    fn may_send_keys(&self) -> bool;

    /// Makes the system ask the user to let the app send keys.
    fn ask_to_send_keys(&self);

    /// Sends `strokes` to the window that has the keyboard. The user can still hold the modifiers
    /// of the key that they pressed, and the strokes must not get them.
    fn send(&self, strokes: &[Stroke]);

    /// What the clipboard has. `None` when it is empty, or when the system refuses to open it.
    fn read_clipboard(&self, cx: &App) -> Option<ClipboardItem> {
        cx.read_from_clipboard()
    }

    /// Writes `item` to the clipboard. The system can refuse it.
    fn write_clipboard(&self, item: ClipboardItem, cx: &App) {
        cx.write_to_clipboard(item);
    }
}
