//! Sockets as colored dots, with a line between linked sockets.

use gpui::{App, Div, Styled, div, prelude::*, px};
use rubigo::Theme;

use crate::widgets::colors;

const SOCKET_PX: f32 = 10.0;
const LINK_PX: f32 = 5.0;

/// The dots of one link, from the gem colors of its sockets. A socket without a color takes no
/// skill gem.
pub(super) fn socket_dots<'a>(sockets: impl IntoIterator<Item = Option<&'a str>>, cx: &App) -> Div {
    let theme = Theme::get(cx);
    let mut dots = div().flex().flex_none().items_center();
    for (index, color) in sockets.into_iter().enumerate() {
        if index > 0 {
            dots = dots.child(div().w(px(LINK_PX)).h(px(2.)).bg(theme.colors.text_dim));
        }
        let fill = colors::gem_color(color, theme.colors.text);
        let dot = div().size(px(SOCKET_PX)).rounded_full();
        dots = dots.child(if color.is_some() {
            dot.bg(fill)
        } else {
            dot.border_1().border_color(theme.colors.text_muted)
        });
    }
    dots
}
