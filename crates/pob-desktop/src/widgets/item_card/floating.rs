//! Placement of a floating item card beside the element that opens it.

use gpui::{
    Anchor, AnyElement, Bounds, InteractiveElement, IntoElement, ParentElement, Pixels, Window,
    anchored, deferred, div, point, px,
};
use rubigo::layers;

/// Gap between an anchor and the card beside it, as upstream tooltips.
const BESIDE_GAP: f32 = 5.;
/// Margin between the card and the window edges.
const WINDOW_MARGIN: f32 = 4.;
/// Widest card, to decide on which side of its anchor it fits.
const CARD_WIDTH: f32 = 362.;

/// The card `card`, floating beside `anchor` and kept inside the window: right of the anchor when
/// it fits, else left of it.
pub(crate) fn floating_card(
    anchor: Bounds<Pixels>,
    card: impl IntoElement,
    window: &Window,
) -> AnyElement {
    let viewport = window.viewport_size();
    let right = anchor.right() + px(BESIDE_GAP);
    let fits_right = right + px(CARD_WIDTH) <= viewport.width - px(WINDOW_MARGIN);
    let (position, corner) = if fits_right {
        (point(right, anchor.top()), Anchor::TopLeft)
    } else {
        (
            point(anchor.left() - px(BESIDE_GAP), anchor.top()),
            Anchor::TopRight,
        )
    };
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
