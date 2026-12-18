//! Usage Tips block shown below the Socket Groups list.

use gpui::{App, Div, ParentElement, Styled, div, px};
use rubigo::Theme;

const TIPS: &[&str] = &[
    "- You can copy/paste socket groups using Ctrl+C and Ctrl+V.",
    "- Ctrl + Click to enable/disable socket groups.",
    "- Ctrl + Right click to include/exclude in FullDPS calculations.",
    "- Right click to set as the Main skill group.",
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
