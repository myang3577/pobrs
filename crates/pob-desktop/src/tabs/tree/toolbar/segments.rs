//! A row of buttons of which one is pressed.

use gpui::{App, Div, Stateful, div, prelude::*, px};
use rubigo::{Button, Theme};

/// Buttons of which one is pressed, in one frame.
pub(crate) fn segments(
    id: &'static str,
    buttons: impl IntoIterator<Item = Button>,
    cx: &App,
) -> Stateful<Div> {
    let theme = Theme::get(cx);
    div()
        .id(id)
        .debug_selector(move || id.to_owned())
        .flex()
        .gap(px(2.))
        .p(px(2.))
        .bg(theme.colors.background)
        .border(theme.border.width)
        .border_color(theme.colors.hairline)
        .rounded(theme.border.radius)
        .children(buttons.into_iter().map(Button::compact))
}
