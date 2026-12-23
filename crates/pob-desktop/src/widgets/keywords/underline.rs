//! The dotted underline of a keyword, as the game draws it.

use gpui::{Bounds, Pixels, Point, point, px, size};

/// The length of a dot of the underline.
const DOT: f32 = 2.;
/// The space after each dot.
const GAP: f32 = 2.;
/// The thickness of the underline.
const THICKNESS: f32 = 1.;

/// The dots of an underline from `origin` that is `width` long. The last dot ends at the end of
/// the underline.
pub(super) fn dots(origin: Point<Pixels>, width: Pixels) -> impl Iterator<Item = Bounds<Pixels>> {
    let step = px(DOT + GAP);
    let mut x = Pixels::ZERO;
    std::iter::from_fn(move || {
        if x >= width {
            return None;
        }
        let length = if width - x < px(DOT) {
            width - x
        } else {
            px(DOT)
        };
        let dot = Bounds::new(point(origin.x + x, origin.y), size(length, px(THICKNESS)));
        x += step;
        Some(dot)
    })
}

#[cfg(test)]
mod tests {
    use gpui::{Bounds, point, px, size};

    use super::dots;

    #[test]
    fn dots_repeat_along_the_underline_and_stop_at_its_end() {
        let dots: Vec<_> = dots(point(px(10.), px(20.)), px(9.)).collect();
        let dot =
            |x: f32, length: f32| Bounds::new(point(px(x), px(20.)), size(px(length), px(1.)));
        assert_eq!(dots, [dot(10., 2.), dot(14., 2.), dot(18., 1.)]);
    }

    #[test]
    fn an_empty_underline_has_no_dots() {
        assert_eq!(dots(point(px(0.), px(0.)), px(0.)).count(), 0);
    }
}
