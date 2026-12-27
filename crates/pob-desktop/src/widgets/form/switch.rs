//! A switch for a setting that applies at once.

use gpui::{App, ElementId, Role, SharedString, Styled, Toggled, Window, div, prelude::*, px};
use rubigo::{FocusableRow, Theme};

const WIDTH: f32 = 52.;
const HEIGHT: f32 = 30.;
/// The space around the knob.
const INSET: f32 = 3.;

/// Draws a switch that screen readers call `label`. A click calls `on_change` with the other state.
#[must_use]
pub fn switch(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    is_on: bool,
    on_change: impl Fn(bool, &mut Window, &mut App) + 'static,
    cx: &App,
) -> impl IntoElement {
    let theme = Theme::get(cx);
    let id = id.into();
    let selector = id.clone();
    let (track, toggled) = if is_on {
        (theme.colors.accent, Toggled::True)
    } else {
        (theme.colors.border_strong, Toggled::False)
    };
    div()
        .id(id)
        .debug_selector(move || selector.to_string())
        .role(Role::Switch)
        .aria_label(label.into())
        .aria_toggled(toggled)
        .flex()
        .flex_none()
        .w(px(WIDTH))
        .h(px(HEIGHT))
        .p(px(INSET))
        .rounded_full()
        .bg(track)
        .when(is_on, Styled::justify_end)
        .cursor_pointer()
        .focusable_row(theme)
        .on_click(move |_, window, cx| on_change(!is_on, window, cx))
        .child(
            div()
                .size(px(HEIGHT - 2. * INSET))
                .rounded_full()
                .bg(theme.colors.text),
        )
}
