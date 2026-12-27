//! The focus after the control that had it goes away.

use gpui::{App, FocusHandle, Window};

/// Without focus, no key context matches and the keys do nothing. Focus the nearest drawn ancestor
/// of the lost focus, which keeps an open dialog focused, else `default`. A popup that a later
/// frame draws keeps its focus. Call it in a listener for the lost focus.
pub(crate) fn restore_lost_focus(
    default: impl FnOnce(&App) -> FocusHandle,
    window: &mut Window,
    cx: &mut App,
) {
    if window.focused(cx).is_some() {
        return;
    }
    let target = window
        .focus_lost_restore_target(cx)
        .unwrap_or_else(|| default(cx));
    // GPUI does not redraw for a focus change in this listener; without a redraw, the drawn frame
    // keeps no focus and misses the next loss.
    window.defer(cx, move |window, cx| window.focus(&target, cx));
}
