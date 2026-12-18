//! `PoE` 2 allocation mode banner rendered at the bottom edge of the tree stage.

use gpui::{App, InteractiveElement, IntoElement, ParentElement, Styled, div, px, rgba, white};
use rubigo::Theme;

/// Renders the `PoE` 2 weapon-set allocation band when `alloc_mode` is `1..=3`.
pub(crate) fn render_alloc_mode_band(alloc_mode: u32, cx: &App) -> Option<impl IntoElement> {
    if alloc_mode == 0 {
        return None;
    }
    let theme = Theme::get(cx);
    // Weapon set colors at 40% alpha (`0x66`), matching upstream.
    let bg = match alloc_mode {
        1 => rgba(0xe86a_4a66),
        2 => rgba(0x4ad6_9d66),
        _ => rgba(0x40a0_ff66),
    };
    Some(
        div()
            .id("tree-alloc-mode-band")
            .absolute()
            .left_0()
            .right_0()
            .bottom_0()
            .px(px(3.))
            .py(px(2.))
            .bg(bg)
            .text_size(theme.text.size)
            .text_color(white())
            .child(format!("Allocating Weapon set {alloc_mode} Mode")),
    )
}
