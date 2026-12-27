//! Layout pieces of the form tabs: headings, labeled fields, banners, tooltips, resize grips,
//! switches, toggle buttons, and view switches.

pub mod resize_grip;
pub mod switch;
pub mod toggle_button;
pub mod view_switch;

use gpui::{
    App, AppContext, Div, ElementId, FontWeight, Hsla, IntoElement, SharedString, Stateful, div,
    prelude::*, px,
};
use rubigo::Theme;

use crate::widgets::colors;
use rubigo::TextTooltip;

/// Width of a text field without a set width (an HTML input of 20 characters).
pub const FIELD_WIDTH: f32 = 183.;
/// Margin of a paragraph (`1em`).
pub const PARAGRAPH_MARGIN: f32 = 14.;

/// A section heading of a tab (`h2`).
#[must_use]
pub fn heading(text: impl Into<SharedString>) -> Div {
    div()
        .mt(px(8.))
        .text_size(px(17.))
        .font_weight(FontWeight::BOLD)
        .child(text.into())
}

/// A row of controls that wraps, with the gap of the tab forms.
#[must_use]
pub fn actions_row() -> Div {
    div().flex().flex_wrap().items_center().gap(px(8.))
}

/// A muted label above its control.
#[must_use]
pub fn labeled(label: impl Into<SharedString>, control: impl IntoElement, cx: &App) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(4.))
        .text_color(Theme::get(cx).colors.text_muted)
        .child(label.into())
        .child(control)
}

/// Muted text.
#[must_use]
pub fn muted(text: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .text_color(Theme::get(cx).colors.text_muted)
        .child(text.into())
}

fn banner(text: impl Into<SharedString>, color: Hsla) -> Div {
    div()
        .px(px(12.))
        .py(px(8.))
        .border_1()
        .border_color(color)
        .text_color(color)
        .child(text.into())
}

/// An error banner of a tab.
#[must_use]
pub fn error_banner(text: impl Into<SharedString>) -> Div {
    banner(text, colors::danger())
}

/// An information banner of a tab.
#[must_use]
pub fn info_banner(text: impl Into<SharedString>) -> Div {
    banner(text, colors::ok())
}

/// Wraps `child` so that hovering it shows `text`, as an HTML `title` does.
#[must_use]
pub fn with_tooltip(
    id: impl Into<ElementId>,
    text: &'static str,
    child: impl IntoElement,
) -> Stateful<Div> {
    div()
        .id(id)
        .tooltip(move |_, cx| cx.new(|_| TextTooltip(text.into())).into())
        .child(child)
}
