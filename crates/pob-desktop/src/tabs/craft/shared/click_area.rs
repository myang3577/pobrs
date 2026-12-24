//! A row or card that takes a click or the Enter key.

use gpui::{App, Hsla, SharedString, Stateful, Styled, div, prelude::*};
use rubigo::{FocusableRow, Theme};

/// An empty button element that shows `hover` under the pointer. Its debug selector is
/// `<name>-<at>`, and `label` is what a screen reader says.
pub(in crate::tabs::craft) fn click_area(
    (name, at): (&'static str, usize),
    label: impl Into<SharedString>,
    hover: Hsla,
    cx: &App,
) -> Stateful<gpui::Div> {
    let theme = Theme::get(cx);
    div()
        .id((name, at))
        .debug_selector(move || format!("{name}-{at}"))
        .role(gpui::Role::Button)
        .aria_label(label)
        .focusable_row(theme)
        .rounded(theme.border.radius)
        .cursor_pointer()
        .hover(move |style| style.bg(hover))
}
