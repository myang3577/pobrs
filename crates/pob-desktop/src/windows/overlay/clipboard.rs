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

/// The text of `item`, which is empty when it has none.
fn text_of(item: Option<&ClipboardItem>) -> String {
    item.and_then(ClipboardItem::text).unwrap_or_default()
}

impl Overlay {
    /// The text of the clipboard.
    pub(super) fn clipboard_text(&self, cx: &Context<Self>) -> String {
        text_of(self.input.read_clipboard(cx).as_ref())
    }

    /// Writes `item` to the clipboard. Returns whether the clipboard has its text.
    fn write_clipboard(&self, item: ClipboardItem, cx: &Context<Self>) -> bool {
        let text = text_of(Some(&item));
        self.input.write_clipboard(item, cx);
        self.clipboard_text(cx) == text
    }

    /// Puts `text` in the clipboard and returns what the clipboard had. `None` when the clipboard
    /// does not have `text` after that.
    pub(super) fn borrow_clipboard(&self, text: &str, cx: &Context<Self>) -> Option<ClipboardItem> {
        let saved = self
            .input
            .read_clipboard(cx)
            .unwrap_or_else(|| ClipboardItem::new_string(String::new()));
        self.write_clipboard(ClipboardItem::new_string(text.to_owned()), cx)
            .then_some(saved)
    }

    /// Writes `saved` to the clipboard while it has no text or a text that `is_borrowed` knows:
    /// another text is something that the user copied. Returns whether the work is done.
    fn try_restore(
        &self,
        saved: &ClipboardItem,
        is_borrowed: impl Fn(&str) -> bool,
        cx: &Context<Self>,
    ) -> bool {
        let now = self.clipboard_text(cx);
        !(now.is_empty() || is_borrowed(&now)) || self.write_clipboard(saved.clone(), cx)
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
