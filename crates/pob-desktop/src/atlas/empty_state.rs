//! The page of the Atlas tool while `PoE` 2 is the game of the window.

use gpui::{
    AnyElement, App, Entity, FontWeight, IntoElement, ParentElement, Styled, Window, div,
    prelude::*, px,
};
use rubigo::{Button, Icon, IconName, Select, Theme};

use crate::widgets::colors;

/// The empty state for `PoE` 2: the game select, a compass, why no atlas tree shows, and
/// `Switch to PoE 1`, which runs `on_switch`.
pub(crate) fn render_poe2_empty_state(
    game_select: &Entity<Select>,
    on_switch: impl Fn(&mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    let theme = Theme::get(cx);
    div()
        .debug_selector(|| "atlas-poe2-empty".to_owned())
        .flex()
        .flex_1()
        .flex_col()
        .min_w_0()
        .min_h_0()
        .bg(theme.colors.background)
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(12.))
                .px(px(6.))
                .py(px(6.))
                .bg(theme.colors.surface)
                .border_b_1()
                .border_color(theme.colors.hairline)
                .child(div().flex_none().w(px(66.)).child(game_select.clone()))
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.colors.text)
                        .child("Atlas trees"),
                ),
        )
        .child(
            div()
                .flex()
                .flex_1()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(10.))
                .p(px(24.))
                .child(
                    Icon::new(IconName::Compass)
                        .size(px(48.))
                        .color(colors::warn()),
                )
                .child(
                    div()
                        .text_size(theme.text.title)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.colors.text)
                        .child("PoE 2 atlas trees are not here yet"),
                )
                .child(
                    div()
                        .max_w(px(460.))
                        .text_center()
                        .text_color(theme.colors.text_muted)
                        .child(
                            "GGG publishes the atlas tree data for PoE 1 only. For PoE 2, pobrs \
                             must read it from the game files first.",
                        ),
                )
                .child(
                    div()
                        .debug_selector(|| "atlas-switch-poe1".to_owned())
                        .child(
                            Button::new("atlas-switch-poe1", "Switch to PoE 1")
                                .on_click(move |_, window, cx| on_switch(window, cx)),
                        ),
                ),
        )
        .into_any_element()
}
