//! The cells of a document list around the names: the header row of the detail columns and the
//! badge of a row.

use gpui::{
    App, Div, FontWeight, ParentElement, SharedString, Styled, div, prelude::*, px, rgb, white,
};
use rubigo::Theme;

use super::{DocumentListLabels, ListColumn};
use crate::widgets::colors;

/// Border color of an unselected `PoE 2` badge.
const POE2_BADGE_BORDER: u32 = 0x003d_5a80;
/// Text color of an unselected `PoE 2` badge.
const POE2_BADGE_TEXT: u32 = 0x008a_b4f8;

/// The header row of the titled detail columns: `Name`, optional badge column, then each column
/// title.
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
        .when_some(labels.badge_column, |el, column| {
            el.child(div().flex_none().w(px(column.width)).child(column.title))
        })
        .children(
            labels
                .columns
                .iter()
                .map(|column| div().flex_none().w(px(column.width)).child(column.title)),
        )
}

/// Renders the row's badge either inside a fixed-width column cell (when `badge_column` is set)
/// or inline before the details.
pub(super) fn render_badge_cell(
    badge_column: Option<ListColumn>,
    badge: Option<SharedString>,
    is_selected: bool,
    cx: &App,
) -> Option<Div> {
    let badge = badge.filter(|b| !b.is_empty());
    match badge_column {
        Some(column) => Some(
            div()
                .flex_none()
                .flex()
                .items_center()
                .w(px(column.width))
                .when_some(badge, |cell, badge| {
                    cell.child(render_badge(badge, is_selected, cx))
                }),
        ),
        None => badge.map(|badge| render_badge(badge, is_selected, cx)),
    }
}

/// Renders a compact pill badge on a document row (e.g. `PoE 1` or `PoE 2`).
fn render_badge(badge: SharedString, is_selected: bool, cx: &App) -> Div {
    let is_poe2 = badge.as_ref() == "PoE 2";
    let (border, text) = if is_selected {
        (colors::border(), white())
    } else if is_poe2 {
        (rgb(POE2_BADGE_BORDER).into(), rgb(POE2_BADGE_TEXT).into())
    } else {
        (colors::border(), Theme::get(cx).colors.text_muted)
    };
    div()
        .flex_none()
        .px(px(4.))
        .border_1()
        .border_color(border)
        .text_color(text)
        .child(badge)
}
