//! An input that records what the overlay does, so no test sends a key.

use std::cell::{Cell, RefCell};

use gpui::{AnyWindowHandle, App, AsyncApp, Bounds, ClipboardItem, Point, point, size};
use pob_core::Game;
use pob_session::settings::overlay::OverlayKey;

use super::super::input::{GameInput, HeldModifier, KeyRepeat, Screen, Stroke};
use super::{GAME_LEFT, held};

/// The strokes of one press, with the text of the clipboard at that time.
type Sent = (String, Vec<Stroke>);

/// An input that records what the overlay does.
pub(in crate::windows::overlay) struct RecordingInput {
    pub(in crate::windows::overlay) game: Cell<Option<Game>>,
    pub(super) game_height: Cell<f64>,
    /// The process of the game. Without one, the overlay does not tell that it is on.
    pub(super) process: Cell<Option<u32>>,
    /// The keys that the overlay released since the last look.
    pub(in crate::windows::overlay) released: RefCell<Vec<OverlayKey>>,
    /// The modifier that the user holds.
    pub(super) held_modifier: Cell<Option<HeldModifier>>,
    /// The titles of the windows that let the mouse through.
    pub(super) mouse_passes: RefCell<Vec<String>>,
    pub(in crate::windows::overlay) permitted: Cell<bool>,
    pub(in crate::windows::overlay) asked: Cell<u32>,
    pub(in crate::windows::overlay) cursor: Cell<Point<f64>>,
    /// The last place of a window of the overlay.
    pub(in crate::windows::overlay) window_place: Cell<Option<Bounds<f64>>>,
    /// The place of each window of the overlay when it showed.
    pub(super) shown_at: RefCell<Vec<Option<Bounds<f64>>>>,
    /// Whether the system refuses the keyboard to the windows of the overlay.
    pub(in crate::windows::overlay) refuses_focus: Cell<bool>,
    /// The titles of the windows that the overlay hid.
    pub(in crate::windows::overlay) hidden: RefCell<Vec<String>>,
    pub(super) watches_clicks: Cell<bool>,
    /// The number of times that the overlay gave the keyboard back to the game.
    pub(in crate::windows::overlay) focused_again: Cell<u32>,
    pub(super) keys: RefCell<Vec<OverlayKey>>,
    /// The keys that the system refuses, for example because another app has them.
    pub(in crate::windows::overlay) refused_keys: RefCell<Vec<OverlayKey>>,
    pub(super) sent: RefCell<Vec<Sent>>,
    pub(super) watches_mouse: Cell<bool>,
    pub(super) clipboard: RefCell<Option<ClipboardItem>>,
    /// The number of writes that the system refuses, as when another app has the clipboard.
    pub(super) refused_writes: Cell<u32>,
    /// The number of reads that the system refuses.
    pub(super) refused_reads: Cell<u32>,
}

impl GameInput for RecordingInput {
    fn focused_game(&self) -> Option<Game> {
        self.game.get()
    }

    fn focused_process(&self) -> Option<u32> {
        self.process.get()
    }

    fn release(&self, key: OverlayKey) {
        self.released.borrow_mut().push(key);
    }

    fn key_repeat(&self) -> KeyRepeat {
        // No other test waits so long between two presses of a key.
        KeyRepeat {
            delay: held::DELAY,
            interval: held::INTERVAL,
        }
    }

    fn is_held(&self, modifier: HeldModifier) -> bool {
        self.held_modifier.get() == Some(modifier)
    }

    fn pass_mouse(&self, title: &str) {
        self.mouse_passes.borrow_mut().push(title.to_owned());
    }

    fn register(&self, key: OverlayKey) -> bool {
        let accepted = !self.refused_keys.borrow().contains(&key);
        if accepted {
            self.keys.borrow_mut().push(key);
        }
        accepted
    }

    fn unregister(&self, key: OverlayKey) {
        self.keys.borrow_mut().retain(|entry| *entry != key);
    }

    fn may_send_keys(&self) -> bool {
        self.permitted.get()
    }

    fn ask_to_send_keys(&self) {
        self.asked.set(self.asked.get() + 1);
    }

    fn watch_mouse(&self, on: bool) -> bool {
        self.watches_mouse.set(on);
        on
    }

    fn game_window(&self) -> Option<Bounds<f64>> {
        Some(Bounds {
            origin: point(GAME_LEFT, 0.0),
            size: size(1600.0, self.game_height.get()),
        })
    }

    fn cursor(&self) -> Option<Point<f64>> {
        Some(self.cursor.get())
    }

    fn screen_at(&self, _: Point<f64>, cx: &App) -> Option<Screen> {
        Some(Screen {
            display: cx.primary_display()?.id(),
            origin: point(GAME_LEFT, 0.0),
            scale: 1.0,
        })
    }

    fn move_window(&self, _: &str, to: Bounds<f64>) {
        self.window_place.set(Some(to));
    }

    fn show_window(&self, _: &str) {
        self.shown_at.borrow_mut().push(self.window_place.get());
    }

    fn hide_window(&self, title: &str) {
        self.hidden.borrow_mut().push(title.to_owned());
    }

    fn watch_clicks(&self, on: bool) {
        self.watches_clicks.set(on);
    }

    fn focus_window(&self, _: &str, window: AnyWindowHandle, cx: &mut AsyncApp) {
        if !self.refuses_focus.get() {
            let _ = window.update(cx, |_, window, _| window.activate_window());
        }
    }

    fn focus_game(&self) {
        self.focused_again.set(self.focused_again.get() + 1);
    }

    fn send(&self, strokes: &[Stroke]) {
        let clipboard = self.clipboard_text().unwrap_or_default();
        self.sent.borrow_mut().push((clipboard, strokes.to_vec()));
    }

    fn read_clipboard(&self, _: &App) -> Option<ClipboardItem> {
        let empty = || ClipboardItem::new_string(String::new());
        match self.refused_reads.get() {
            0 => Some(self.clipboard.borrow().clone().unwrap_or_else(empty)),
            left => {
                self.refused_reads.set(left - 1);
                None
            }
        }
    }

    fn write_clipboard(&self, item: ClipboardItem, _: &App) {
        match self.refused_writes.get() {
            0 => _ = self.clipboard.replace(Some(item)),
            left => self.refused_writes.set(left - 1),
        }
    }
}

impl RecordingInput {
    /// No game has the keyboard, and the cursor is in the window of the game.
    pub(super) fn new() -> Self {
        Self {
            game: Cell::new(None),
            game_height: Cell::new(900.0),
            process: Cell::default(),
            released: RefCell::default(),
            held_modifier: Cell::default(),
            mouse_passes: RefCell::default(),
            permitted: Cell::new(true),
            asked: Cell::default(),
            cursor: Cell::new(point(GAME_LEFT + 300.0, 450.0)),
            window_place: Cell::default(),
            shown_at: RefCell::default(),
            refuses_focus: Cell::default(),
            hidden: RefCell::default(),
            watches_clicks: Cell::default(),
            focused_again: Cell::default(),
            keys: RefCell::default(),
            refused_keys: RefCell::default(),
            sent: RefCell::default(),
            watches_mouse: Cell::default(),
            clipboard: RefCell::default(),
            refused_writes: Cell::default(),
            refused_reads: Cell::default(),
        }
    }

    pub(super) fn clipboard_text(&self) -> Option<String> {
        let clipboard = self.clipboard.borrow();
        clipboard.as_ref().and_then(ClipboardItem::text)
    }

    /// Copies `text`, as the user or the game does.
    pub(super) fn copy(&self, text: &str) {
        let item = ClipboardItem::new_string(text.to_owned());
        self.clipboard.replace(Some(item));
    }
}
