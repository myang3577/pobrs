//! Sends a text to the chat of the game. The clipboard carries the text, because the game reads a
//! paste as one step and the user cannot type between its characters.

use std::time::Duration;

use gpui::{ClipboardItem, Context};
use pob_session::settings::overlay::{ChatText, OverlayKey};

use super::Overlay;
use super::input::Stroke;

/// The time that the game gets to read the clipboard before the overlay restores it.
const PASTE_TIME: Duration = Duration::from_millis(120);

/// The first characters of a text that replaces the channel that the chat line starts with.
const CHANNELS: [char; 6] = ['/', '#', '%', '@', '$', '&'];

/// The keys that send the text of the clipboard. The chat line can start with the channel of the
/// last message, which a text with no channel must replace.
fn strokes(text: &ChatText) -> &'static [Stroke] {
    if text.as_str().starts_with(CHANNELS) {
        &[Stroke::Enter, Stroke::Paste, Stroke::Enter]
    } else {
        &[
            Stroke::Enter,
            Stroke::SelectAll,
            Stroke::Paste,
            Stroke::Enter,
        ]
    }
}

impl Overlay {
    /// Sends `text` as one chat message, and then restores the clipboard. `key` is the key that the
    /// user pressed.
    pub(super) fn send_chat(&mut self, key: OverlayKey, text: &ChatText, cx: &mut Context<Self>) {
        let saved = cx.read_from_clipboard();
        cx.write_to_clipboard(ClipboardItem::new_string(text.as_str().to_owned()));
        self.input.send(key.modifiers(), strokes(text));
        let sent = text.clone();
        self.work = Some(cx.spawn(async move |overlay, cx| {
            cx.background_executor().timer(PASTE_TIME).await;
            let _ = overlay.update(cx, |overlay, cx| {
                overlay.work = None;
                // The user can copy something in this time.
                let now = cx.read_from_clipboard().and_then(|item| item.text());
                if now.as_deref() == Some(sent.as_str()) {
                    let empty = || ClipboardItem::new_string(String::new());
                    cx.write_to_clipboard(saved.unwrap_or_else(empty));
                }
            });
        }));
    }
}
