//! The system calls of the overlay: which game has the keyboard, the global keys, the mouse wheel,
//! and the keys that the overlay sends to the game.

mod mouse;
mod native;

use gpui::{App, Bounds, ClipboardItem, Point};
use pob_core::Game;
use pob_session::settings::overlay::OverlayKey;

pub use mouse::WheelTurn;
pub use native::{NativeInput, NativeInputError};

/// Something that the user does in the game.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum InputEvent {
    /// A press of a global key. A key that the user holds gives one press.
    Key(OverlayKey),
    /// A step of the mouse wheel with `Ctrl`.
    Wheel {
        /// The direction.
        turn: WheelTurn,
        /// The cursor, in the unit of [`GameInput::game_window`].
        at: Point<f64>,
    },
}

/// What the user does in the game.
pub type InputEvents = async_channel::Receiver<InputEvent>;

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
    /// Goes to the stash tab on the left.
    PreviousTab,
    /// Goes to the stash tab on the right.
    NextTab,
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

    /// What the clipboard has. An empty clipboard gives an empty text, and `None` means that the
    /// system refuses to open the clipboard, because another app has it.
    fn read_clipboard(&self, cx: &App) -> Option<ClipboardItem>;

    /// Starts or stops to report the mouse wheel. Returns whether the overlay now listens to it:
    /// the system can refuse that.
    fn watch_wheel(&self, on: bool) -> bool;

    /// The place on the screen of the window that has the keyboard, in the unit of the system.
    fn game_window(&self) -> Option<Bounds<f64>>;

    /// Writes `item` to the clipboard. The system can refuse it.
    fn write_clipboard(&self, item: ClipboardItem, cx: &App);
}
