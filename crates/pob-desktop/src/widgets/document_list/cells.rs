//! The cells of a document list around the names: the header row of the detail columns and the
//! badge of a row.

use gpui::{App, Div, FontWeight, ParentElement, SharedString, Styled, div, prelude::*, px, white};
use rubigo::Theme;

use super::DocumentListLabels;
use crate::widgets::colors;

/// The header row of the titled detail columns: `Name`, then each column title.
pub(super) fn render_column_header(labels: DocumentListLabels, cx: &App) -> Div {
    let theme = Theme::get(cx);
    let prefix = labels.id_prefix;
    div()
        .debug_selector(move || format!("{prefix}-list-header"))
        .flex()
        .items_center()
        .gap(px(8.))
        .px(px(7.))
        .py(px(3.))
        .text_size(theme.text.compact)
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(theme.colors.text_muted)
        .child(div().flex_1().min_w_0().child("Name"))
        .children(
            labels
                .columns
                .iter()
                .map(|column| div().flex_none().w(px(column.width)).child(column.title)),
        )
}

/// Renders a compact pill badge on a document row (e.g. `PoE 1` or `PoE 2`).
pub(super) fn render_badge(badge: SharedString, is_selected: bool, cx: &App) -> Div {
    div()
        .flex_none()
        .px(px(4.))
        .border_1()
        .border_color(colors::border())
        .text_color(if is_selected {
            white()
        } else {
            Theme::get(cx).colors.text_muted
        })
        .child(badge)
}
