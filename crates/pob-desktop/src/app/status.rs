//! The error banner above a page, and the text while the game data loads.

use gpui::{App, Div, Entity, IntoElement, div, prelude::*, px};
use rubigo::{Button, Theme};

use crate::session::SessionController;
use crate::widgets::colors;

/// Renders the error of the last operation above the active workspace content.
pub(super) fn render_error(
    session: &Entity<SessionController>,
    cx: &App,
) -> Option<impl IntoElement + use<>> {
    let message = session.read(cx).error()?.to_owned();
    let session = session.clone();
    Some(
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.))
            .px(px(12.))
            .py(px(6.))
            .border_b_1()
            .border_color(colors::danger())
            .text_size(px(14.))
            .text_color(colors::danger())
            .child(div().flex_1().child(message))
            .child(
                Button::new("dismiss-error", "Dismiss")
                    .compact()
                    .on_click(move |_, _, cx| session.update(cx, SessionController::clear_error)),
            ),
    )
}

/// What shows in place of a page until the game data is loaded.
pub(super) fn render_loading(session: &Entity<SessionController>, cx: &App) -> Div {
    let theme = Theme::get(cx);
    let message = if session.read(cx).status().is_none() {
        "Loading game data..."
    } else {
        "The game data is not loaded. The Builds page shows the reason."
    };
    div()
        .flex_1()
        .p(px(16.))
        .font_family(theme.text.family.clone())
        .text_size(theme.text.size)
        .text_color(theme.colors.text_muted)
        .child(message)
}
