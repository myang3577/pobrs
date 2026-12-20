//! PoB-specific widgets shared across the desktop shell and tabs.

pub mod breakdown;
pub mod colors;
pub(crate) mod context_menu;
pub mod document_list;
pub mod form;
pub mod gem_tooltip;
pub mod import_code;
pub mod input;
pub mod item_card;
pub mod passive_tooltip;
pub mod sets;
pub mod slot_icon;
pub mod stat_deltas;
pub mod toggle_button;

use gpui::{App, Div, Styled, div, px, relative};
use rubigo::Theme;

/// Renders the framed surface container shared by dropdown and tree spec hover tooltips.
#[must_use]
pub fn tooltip_box(cx: &App) -> Div {
    let theme = Theme::get(cx);
    div()
        .min_w(px(224.))
        .px(px(9.))
        .py(px(6.))
        .bg(theme.colors.surface)
        .border_1()
        .border_color(theme.colors.border_strong)
        .text_size(theme.text.small)
        .line_height(relative(1.3))
        .text_color(theme.colors.text)
}
