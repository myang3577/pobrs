//! The two diagonal lines of the corner grip of a resizable box, as a browser draws them.

use gpui::{Hsla, IntoElement, PathBuilder, Styled, canvas, point, px};

/// The grip lines, filling their parent. Put them in the bottom-right corner of the box.
#[must_use]
pub fn resize_grip_lines(color: Hsla) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, (), window, _| {
            for length in [px(4.), px(8.)] {
                let corner = bounds.bottom_right() - point(px(2.), px(2.));
                let mut stroke = PathBuilder::stroke(px(1.));
                stroke.move_to(corner - point(length, px(0.)));
                stroke.line_to(corner - point(px(0.), length));
                if let Ok(path) = stroke.build() {
                    window.paint_path(path, color);
                }
            }
        },
    )
    .size_full()
}
