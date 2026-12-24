//! The groups of controls that float over a tree canvas: the tools at the top left and the zoom
//! buttons at the bottom left. The passive trees and the atlas trees share them.

use gpui::{AnyElement, App, Div, Pixels, Stateful, div, prelude::*, px};
use rubigo::{Button, IconName, Theme};

use super::panel;

/// The distance of the groups from the edges of the canvas and from each other.
const INSET: Pixels = px(12.);
/// The space inside a group and between its controls.
const GROUP_GAP: Pixels = px(6.);
/// The opacity of a group, so that the tree shows under it.
const GROUP_OPACITY: f32 = 0.94;

/// A group of controls over the canvas. The canvas gets no pointer events under it.
pub(crate) fn float_group(id: &'static str, cx: &App) -> Stateful<Div> {
    let theme = Theme::get(cx);
    div()
        .id(id)
        .debug_selector(move || id.to_owned())
        .occlude()
        .flex()
        .flex_wrap()
        .items_center()
        .min_w_0()
        .max_w_full()
        .gap(GROUP_GAP)
        .p(GROUP_GAP)
        .bg(theme.colors.surface.opacity(GROUP_OPACITY))
        .border(theme.border.width)
        .border_color(theme.colors.hairline)
        .rounded(theme.border.panel_radius)
        .text_size(theme.text.compact)
        .text_color(theme.colors.text)
}

/// The groups at the top left of the canvas, and the button that opens a closed side panel at the
/// top right.
pub(crate) fn tools_layer(groups: impl IntoIterator<Item = AnyElement>, cx: &App) -> Div {
    div()
        .absolute()
        .top(INSET)
        .left(INSET)
        .right(INSET)
        .flex()
        .items_start()
        .justify_between()
        .gap(INSET)
        .child(
            div()
                .flex()
                .flex_col()
                .items_start()
                .flex_1()
                .min_w_0()
                .gap(INSET)
                .children(groups),
        )
        .when(!panel::is_open(cx), |layer| {
            layer.child(
                float_group("tree-panel-closed", cx)
                    .flex_none()
                    .child(panel::toggle_button(cx)),
            )
        })
}

/// The groups at the bottom left of the canvas.
pub(crate) fn status_layer(groups: impl IntoIterator<Item = AnyElement>) -> Div {
    div()
        .absolute()
        .bottom(INSET)
        .left(INSET)
        .right(INSET)
        .flex()
        .flex_col()
        .items_start()
        .gap(INSET)
        .children(groups)
}

/// A button of a group that shows only `icon`. Its label is its tooltip.
pub(crate) fn icon_tool(id: &'static str, label: &'static str, icon: IconName) -> Button {
    Button::new(id, label).icon_only(icon)
}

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
