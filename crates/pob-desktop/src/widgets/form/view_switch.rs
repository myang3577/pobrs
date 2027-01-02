//! The control that chooses which view of a page shows: one row of buttons in a frame.

use gpui::{App, Div, div, prelude::*, transparent_black};
use rubigo::{Button, Theme};

/// The frame of a row of buttons that belong together.
#[must_use]
pub fn button_frame(cx: &App) -> Div {
    let theme = Theme::get(cx);
    div()
        .flex()
        .gap(theme.space.xxs)
        .p(theme.space.xxs)
        .rounded(theme.border.panel_radius)
        .border(theme.border.width)
        .border_color(theme.colors.hairline)
        .bg(theme.colors.background)
}

/// Draws `views` in one frame. Each view is a button and whether its view shows. The buttons go
/// to the next line where the page is narrow.
#[must_use]
pub fn view_switch(views: impl IntoIterator<Item = (Button, bool)>, cx: &App) -> Div {
    let theme = Theme::get(cx);
    button_frame(cx)
        .flex_wrap()
        .children(views.into_iter().map(|(button, shown)| {
            let button = button.compact().pressed(shown);
            if shown {
                button
            } else {
                button
                    .bg(transparent_black())
                    .text_color(theme.colors.text_muted)
            }
        }))
}
