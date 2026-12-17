//! Placement of a floating card next to the element that opens it.

use gpui::{
    Anchor, AnyElement, Bounds, InteractiveElement, IntoElement, ParentElement, Pixels, Point,
    Window, anchored, deferred, div, point, px,
};
use rubigo::layers;

/// Gap between an anchor and the card beside it, as upstream tooltips.
const BESIDE_GAP: f32 = 5.;
/// Margin between the card and the window edges.
const WINDOW_MARGIN: f32 = 4.;
/// Widest card, to decide on which side of its anchor it fits.
const CARD_WIDTH: f32 = 362.;

/// Where a floating card goes relative to its anchor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Placement {
    /// Right of the anchor, or left of it when the right side has no room, as upstream tooltips.
    Beside,
    /// Left of the anchor.
    Left,
    /// Above the anchor, from its left edge.
    Above,
}

/// The point of the card at `anchor`, and the corner of the card at that point.
fn origin(anchor: Bounds<Pixels>, placement: Placement, width: Pixels) -> (Point<Pixels>, Anchor) {
    let right = anchor.right() + px(BESIDE_GAP);
    let left = (
        point(anchor.left() - px(BESIDE_GAP), anchor.top()),
        Anchor::TopRight,
    );
    let fits_right = right + px(CARD_WIDTH) <= width - px(WINDOW_MARGIN);
    match placement {
        Placement::Above => (anchor.origin, Anchor::BottomLeft),
        Placement::Beside if fits_right => (point(right, anchor.top()), Anchor::TopLeft),
        Placement::Beside | Placement::Left => left,
    }
}

/// `card`, floating at `anchor` by `placement` and kept inside the window.
pub(crate) fn floating_at(
    anchor: Bounds<Pixels>,
    placement: Placement,
    card: impl IntoElement,
    window: &Window,
) -> AnyElement {
    let (position, corner) = origin(anchor, placement, window.viewport_size().width);
    deferred(
        anchored()
            .position(position)
            .anchor(corner)
            .snap_to_window_with_margin(px(WINDOW_MARGIN))
            .child(div().occlude().child(card)),
    )
    .with_priority(layers::TOOLTIP)
    .into_any_element()
}

/// The card `card`, floating beside `anchor` and kept inside the window: right of the anchor when
/// it fits, else left of it.
pub(crate) fn floating_card(
    anchor: Bounds<Pixels>,
    card: impl IntoElement,
    window: &Window,
) -> AnyElement {
    floating_at(anchor, Placement::Beside, card, window)
}

#[cfg(test)]
mod tests {
    use gpui::{Anchor, Bounds, point, px, size};

    use super::{Placement, origin};

    #[test]
    fn a_card_floats_beside_left_of_or_above_its_anchor() {
        let anchor = Bounds::new(point(px(300.), px(200.)), size(px(100.), px(20.)));
        let wide = px(1000.);
        assert_eq!(
            origin(anchor, Placement::Beside, wide),
            (point(px(405.), px(200.)), Anchor::TopLeft)
        );
        assert_eq!(
            origin(anchor, Placement::Left, wide),
            (point(px(295.), px(200.)), Anchor::TopRight)
        );
        assert_eq!(
            origin(anchor, Placement::Above, wide),
            (point(px(300.), px(200.)), Anchor::BottomLeft)
        );
        assert_eq!(
            origin(anchor, Placement::Beside, px(700.)),
            (point(px(295.), px(200.)), Anchor::TopRight),
            "a card without room on the right goes left"
        );
    }
}
