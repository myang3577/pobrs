mod metrics;
mod scrollbar;

use gpui::{App, Div, ElementId, Stateful, div, prelude::*};

use crate::Theme;

pub use scrollbar::{ScrollAxis, Scrollbar, ScrollbarHandle};

/// Create a horizontal scroll viewport. Give it a width and add nonshrinking children.
pub fn scroll_x(id: impl Into<ElementId>, cx: &App) -> Stateful<Div> {
    viewport(id, cx).flex().overflow_x_scroll()
}

/// Create a vertical scroll viewport. Give it a height and add nonshrinking children.
pub fn scroll_y(id: impl Into<ElementId>, cx: &App) -> Stateful<Div> {
    viewport(id, cx).flex().flex_col().overflow_y_scroll()
}

fn viewport(id: impl Into<ElementId>, cx: &App) -> Stateful<Div> {
    let theme = Theme::get(cx);
    div()
        .id(id)
        .min_w_0()
        .min_h_0()
        .bg(theme.colors.surface)
        .border(theme.border.width)
        .border_color(theme.colors.hairline)
}
