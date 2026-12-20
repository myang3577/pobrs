//! Usage Tips block shown below the Socket Groups list.

use gpui::{App, Div, ParentElement, Styled, div, px};
use rubigo::Theme;

const TIPS: &[&str] = &[
    "- You can copy/paste socket groups using Ctrl+C and Ctrl+V.",
    "- Right click a socket group to set it as the Main skill group, to enable or disable it,",
    "  or to include it in FullDPS calculations.",
];

/// Renders the upstream Skills tab Usage Tips block.
#[must_use]
pub(crate) fn render_usage_tips(cx: &App) -> Div {
    let theme = Theme::get(cx);
    div()
        .flex()
        .flex_col()
        .gap(px(2.))
        .text_size(theme.text.small)
        .text_color(theme.colors.text)
        .child(div().child("Usage Tips:"))
        .children(TIPS.iter().map(|&line| div().child(line)))
}
