use gpui::{App, FocusHandle, StatefulInteractiveElement};

use super::focus_ring;
use crate::Theme;

/// Keyboard focus for a clickable row, cell, or header that is not a rubigo control.
///
/// The element becomes a tab stop with the focus ring of the controls. GPUI sends a click event
/// when the user presses Enter or Space on a focused element, so its click listener also handles
/// the keyboard.
pub trait FocusableRow: StatefulInteractiveElement {
    /// Make the element a tab stop. GPUI keeps its focus handle with the element ID.
    #[must_use]
    fn focusable_row(self, cx: &App) -> Self {
        let theme = Theme::get(cx);
        self.focusable()
            .tab_stop(true)
            .focus_visible(|style| focus_ring(style, theme))
    }

    /// Make the element a tab stop with `handle`, for an element whose focus the view reads or
    /// moves.
    #[must_use]
    fn focusable_row_with(self, handle: &FocusHandle, cx: &App) -> Self {
        let theme = Theme::get(cx);
        self.track_focus(&handle.clone().tab_stop(true))
            .focus_visible(|style| focus_ring(style, theme))
    }
}

impl<E: StatefulInteractiveElement> FocusableRow for E {}
