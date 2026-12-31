//! The art behind the header of a card: a stretched middle with an ornament at each edge.

use gpui::{
    Bounds, Corners, Div, ImgResourceLoader, IntoElement, ObjectFit, ParentElement, Pixels,
    Resource, SharedString, Size, Styled, StyledImage, canvas, div, img, point, size,
};

/// The three slices of a header: the left ornament, the stretched middle, and the right ornament.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct HeaderArt {
    pub(crate) left: SharedString,
    pub(crate) middle: SharedString,
    pub(crate) right: SharedString,
}

#[derive(Clone, Copy)]
enum Edge {
    Left,
    Right,
}

impl HeaderArt {
    /// The art over the whole header, which must be `relative`.
    pub(crate) fn render(&self) -> Div {
        div()
            .absolute()
            .inset_0()
            .child(
                img(self.middle.clone())
                    .absolute()
                    .inset_0()
                    .size_full()
                    .object_fit(ObjectFit::Fill),
            )
            .child(ornament(self.left.clone(), Edge::Left))
            .child(ornament(self.right.clone(), Edge::Right))
    }
}

/// The ornament at `edge`. An `img` keeps the width of its file at each height, which leaves a gap
/// between the ornament and the edge.
fn ornament(path: SharedString, edge: Edge) -> impl IntoElement {
    canvas(
        move |_, window, cx| {
            let image = window.use_asset::<ImgResourceLoader>(&Resource::Embedded(path), cx)?;
            image.ok()
        },
        move |header, image, window, _| {
            let Some(image) = image else {
                return;
            };
            let art = image.size(0).map(|side| Pixels::from(u32::from(side)));
            let bounds = ornament_bounds(header, art, edge);
            let _ = window.paint_image(bounds, bounds, Corners::default(), image, 0, false);
        },
    )
    .absolute()
    .inset_0()
}

/// The place of an ornament of the size `art` at `edge` of `header`, as high as the header.
fn ornament_bounds(header: Bounds<Pixels>, art: Size<Pixels>, edge: Edge) -> Bounds<Pixels> {
    let width = header.size.height * (art.width / art.height);
    let x = match edge {
        Edge::Left => header.left(),
        Edge::Right => header.right() - width,
    };
    Bounds::new(point(x, header.top()), size(width, header.size.height))
}

#[cfg(test)]
mod tests {
    use gpui::{Bounds, point, px, size};

    use super::{Edge, ornament_bounds};

    #[test]
    fn the_ornaments_touch_the_edges_of_a_header_of_any_height() {
        let art = size(px(71.), px(88.));
        for height in [30., 58., 88., 120.] {
            let header = Bounds::new(point(px(10.), px(5.)), size(px(360.), px(height)));
            let left = ornament_bounds(header, art, Edge::Left);
            let right = ornament_bounds(header, art, Edge::Right);
            assert_eq!(left.origin, header.origin);
            assert!((right.right() - header.right()).abs() < px(0.01));
            for bounds in [left, right] {
                assert_eq!(bounds.size.height, header.size.height);
                let ratio = bounds.size.width / bounds.size.height;
                assert!((ratio - 71. / 88.).abs() < 0.001, "the art keeps its shape");
            }
        }
    }
}
