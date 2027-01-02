//! The system calls of the overlay: which game has the keyboard, the global keys, the mouse, the
//! places on the screen, and the keys that the overlay sends to the game.

mod key_code;
mod mouse;
mod native;
mod screen;

use std::time::Duration;

use gpui::{AnyWindowHandle, App, AsyncApp, Bounds, ClipboardItem, Point};
use pob_core::Game;
use pob_session::settings::overlay::OverlayKey;

pub use mouse::WheelTurn;
pub use native::{NativeInput, NativeInputError};
pub use screen::Screen;

/// Something that the user does in the game.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum InputEvent {
    /// A press of a global key. A key that the user holds gives one press.
    Key(OverlayKey),
    /// A step of the mouse wheel with `Ctrl`.
    Wheel {
        /// The direction.
        turn: WheelTurn,
        /// The cursor, in units of the [`Screen`].
        at: Point<f64>,
    },
    /// A press of the left or the right mouse button.
    Click {
        /// The cursor, in units of the [`Screen`].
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

/// A modifier key that the user can hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeldModifier {
    /// The Ctrl key, also on macOS.
    Ctrl,
    /// The Alt key, which is Option on macOS.
    Alt,
}

/// The times in which the system repeats a key that the user holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyRepeat {
    /// The time from the press to the first repeat.
    pub delay: Duration,
    /// The longest time between two later repeats.
    pub interval: Duration,
}

/// The system calls of the overlay.
pub trait GameInput {
    /// The game whose window has the keyboard.
    fn focused_game(&self) -> Option<Game>;

    /// The process of the app that has the keyboard. A game that starts again has a new process.
    fn focused_process(&self) -> Option<u32>;

    /// Makes `key` a global key. Returns `false` if the system refuses it, for example because
    /// another app has it.
    fn register(&self, key: OverlayKey) -> bool;

    /// Gives `key` back to the other apps.
    fn unregister(&self, key: OverlayKey);

    /// Releases `key`, but not its modifiers. The system can hide the press of a global key from
    /// the game, but not the state of the key: the character would walk until the user releases it.
    fn release(&self, key: OverlayKey);

    /// How the system repeats a key that the user holds.
    fn key_repeat(&self) -> KeyRepeat;

    /// Whether the user holds `modifier`. The keys that the overlay sends do not change this.
    fn is_held(&self, modifier: HeldModifier) -> bool;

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

    /// Starts or stops to listen to the mouse. Returns whether the overlay now listens to it: the
    /// system can refuse that.
    fn watch_mouse(&self, on: bool) -> bool;

    /// Starts or stops to report the presses of the mouse buttons. It needs no permission.
    fn watch_clicks(&self, on: bool);

    /// The place on the screen of the window that has the keyboard, in units of the [`Screen`].
    fn game_window(&self) -> Option<Bounds<f64>>;

    /// The place of the cursor, in units of the [`Screen`].
    fn cursor(&self) -> Option<Point<f64>>;

    /// The display that shows `at`.
    fn screen_at(&self, at: Point<f64>, cx: &App) -> Option<Screen>;

    /// Lets the mouse through the window of the overlay with the title `title`, so that it takes no
    /// click from the game. Do not call this during an update of the app.
    fn pass_mouse(&self, title: &str);

    /// Moves the content of the window of the overlay with the title `title` to `to`, in units of
    /// the [`Screen`]. The window can report its new size at once, so do not call this during an
    /// update of the app.
    fn move_window(&self, title: &str, to: Bounds<f64>);

    /// Shows the window of the overlay with the title `title` above its other windows, with no
    /// animation. The game keeps the keyboard. The window can draw at once, so do not call this
    /// during an update of the app.
    fn show_window(&self, title: &str);

    /// Hides the window of the overlay with the title `title`, with no animation. The window can
    /// tell the app at once, so do not call this during an update of the app.
    fn hide_window(&self, title: &str);

    /// Gives the keyboard to `window` of the overlay, which has the title `title`. The window can
    /// tell the app at once, so do not call this during an update of the app.
    fn focus_window(&self, title: &str, window: AnyWindowHandle, cx: &mut AsyncApp);

    /// Gives the keyboard back to the game after a window of the overlay had it.
    fn focus_game(&self);

    /// Writes `item` to the clipboard. The system can refuse it.
    fn write_clipboard(&self, item: ClipboardItem, cx: &App);
}
