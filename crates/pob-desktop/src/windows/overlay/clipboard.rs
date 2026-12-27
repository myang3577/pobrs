//! The clipboard of the user, which the overlay borrows to give a text to the game or to get one
//! from it. The system can refuse to open the clipboard while another app has it, and GPUI does not
//! report that, so each write is read again.

use std::time::Duration;

use gpui::{ClipboardItem, Context, WeakEntity};

use super::Overlay;

/// The time between two tries to restore the clipboard.
pub(super) const RESTORE_INTERVAL: Duration = Duration::from_millis(25);

/// The number of tries to restore the clipboard.
const RESTORE_TRIES: u32 = 8;

impl Overlay {
    /// The text of the clipboard, which is empty when it has none. `None` when the system refuses
    /// to open the clipboard.
    pub(super) fn clipboard_text(&self, cx: &Context<Self>) -> Option<String> {
        let item = self.input.read_clipboard(cx)?;
        Some(item.text().unwrap_or_default())
    }

    /// Writes `item` to the clipboard. Returns whether the clipboard has its text.
    fn write_clipboard(&self, item: ClipboardItem, cx: &Context<Self>) -> bool {
        let text = item.text().unwrap_or_default();
        self.input.write_clipboard(item, cx);
        self.clipboard_text(cx) == Some(text)
    }

    /// Puts `text` in the clipboard and returns what the clipboard had. `None` when the system
    /// refuses to open the clipboard.
    pub(super) fn borrow_clipboard(&self, text: &str, cx: &Context<Self>) -> Option<ClipboardItem> {
        let saved = self.input.read_clipboard(cx)?;
        if self.write_clipboard(ClipboardItem::new_string(text.to_owned()), cx) {
            return Some(saved);
        }
        // The write can work although the look after it does not.
        self.input.write_clipboard(saved, cx);
        None
    }

    /// Writes `saved` to the clipboard while it has no text or a text that `is_borrowed` knows:
    /// another text is something that the user copied. Returns whether the work is done.
    fn try_restore(
        &self,
        saved: &ClipboardItem,
        is_borrowed: impl Fn(&str) -> bool,
        cx: &Context<Self>,
    ) -> bool {
        self.clipboard_text(cx).is_some_and(|now| {
            !(now.is_empty() || is_borrowed(&now)) || self.write_clipboard(saved.clone(), cx)
        })
    }
}

/// Restores the clipboard, with more tries while another app has it.
pub(super) async fn restore_clipboard(
    overlay: &WeakEntity<Overlay>,
    saved: ClipboardItem,
    is_borrowed: impl Fn(&str) -> bool,
    cx: &mut gpui::AsyncApp,
) {
    for _ in 0..RESTORE_TRIES {
        let done = overlay.update(cx, |overlay, cx| {
            overlay.try_restore(&saved, &is_borrowed, cx)
        });
        if done.unwrap_or(true) {
            return;
        }
        cx.background_executor().timer(RESTORE_INTERVAL).await;
    }
}
