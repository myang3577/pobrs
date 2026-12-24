//! The error and notice banners above a page, and the text while the game data loads.

use gpui::{App, Div, Entity, Hsla, IntoElement, div, prelude::*, px};
use rubigo::{Button, Theme};

use crate::session::SessionController;
use crate::widgets::colors;

/// Renders the error and notice banners above the active workspace content.
pub(super) fn render_banners(session: &Entity<SessionController>, cx: &App) -> Div {
    let theme = Theme::get(cx);
    let (error, notice) = {
        let s = session.read(cx);
        (s.error().map(str::to_owned), s.notice().map(str::to_owned))
    };
    let mut container = div().flex().flex_col();
    if let Some(message) = error {
        let target = session.clone();
        container = container.child(render_banner(
            "dismiss-error",
            message,
            colors::danger(),
            colors::danger(),
            move |cx| target.update(cx, SessionController::clear_error),
        ));
    }
    if let Some(message) = notice {
        let target = session.clone();
        container = container.child(render_banner(
            "dismiss-notice",
            message,
            theme.colors.hairline,
            theme.colors.text_muted,
            move |cx| target.update(cx, SessionController::clear_notice),
        ));
    }
    container
}

fn render_banner(
    button_id: &'static str,
    message: String,
    border_color: Hsla,
    text_color: Hsla,
    on_dismiss: impl Fn(&mut App) + 'static,
) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(8.))
        .px(px(12.))
        .py(px(6.))
        .border_b_1()
        .border_color(border_color)
        .text_size(px(14.))
        .text_color(text_color)
        .child(div().flex_1().child(message))
        .child(
            Button::new(button_id, "Dismiss")
                .compact()
                .on_click(move |_, _, cx| on_dismiss(cx)),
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
