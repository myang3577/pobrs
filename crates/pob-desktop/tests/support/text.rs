//! Typing in the focused text field of the shell.

use gpui::{ClipboardItem, VisualTestContext};

/// Replaces the text of the focused field in one change: select all, then paste or delete.
pub(crate) fn replace_text(cx: &mut VisualTestContext, text: &str) {
    cx.simulate_keystrokes("secondary-a");
    if text.is_empty() {
        cx.simulate_keystrokes("backspace");
    } else {
        cx.write_to_clipboard(ClipboardItem::new_string(text.to_owned()));
        cx.simulate_keystrokes("secondary-v");
    }
    cx.run_until_parked();
}
