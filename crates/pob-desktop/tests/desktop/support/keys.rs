//! Keys that act on the key-up event too.

use gpui::{KeyUpEvent, Keystroke, VisualTestContext};

/// Presses and releases `key`. GPUI clicks a focused element on the release of Enter or Space.
pub(crate) fn press(cx: &mut VisualTestContext, key: &str) {
    cx.simulate_keystrokes(key);
    let os = cx.read(|cx| cx.platform_info().os);
    let keystroke = Keystroke::parse_with_os(key, os);
    assert!(keystroke.is_ok(), "{key} is a keystroke");
    if let Ok(keystroke) = keystroke {
        cx.simulate_event(KeyUpEvent { keystroke });
    }
    cx.run_until_parked();
}
