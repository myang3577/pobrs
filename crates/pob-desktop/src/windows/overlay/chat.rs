//! Sends a text to the chat of the game. The clipboard carries the text, because the game reads a
//! paste as one step and the user cannot type between its characters.

use std::time::Duration;

use gpui::Context;
use pob_session::settings::overlay::ChatText;

use super::Overlay;
use super::clipboard::restore_clipboard;
use super::input::Stroke;

/// The time that the game gets to read the clipboard before the overlay restores it.
pub(super) const PASTE_TIME: Duration = Duration::from_millis(120);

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
    /// Sends `text` as one chat message, and then restores the clipboard. It sends nothing when the
    /// clipboard refuses the text, because the paste would send what the user copied before.
    pub(super) fn send_chat(&mut self, text: ChatText, cx: &mut Context<Self>) {
        let Some(saved) = self.borrow_clipboard(text.as_str(), cx) else {
            return;
        };
        self.input.send(strokes(&text));
        self.work = Some(cx.spawn(async move |overlay, cx| {
            cx.background_executor().timer(PASTE_TIME).await;
            restore_clipboard(&overlay, saved, |now| now == text.as_str(), cx).await;
            let _ = overlay.update(cx, |overlay, _| overlay.work = None);
        }));
    }
}
