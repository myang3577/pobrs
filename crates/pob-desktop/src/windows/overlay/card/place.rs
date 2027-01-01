//! The place of a card on the screen.

use gpui::{Bounds, Pixels, Point, Size, point};

use crate::windows::overlay::input::Screen;
use crate::windows::overlay::stash::STASH_WIDTH;

/// The distance of a card from the cursor, in pixels with no zoom.
const CURSOR_DISTANCE: f64 = 24.0;

/// The smallest distance of a card from the edges of the game window, in pixels with no zoom.
const EDGE_DISTANCE: f64 = 12.0;

/// The distance from the cursor at which it is off the item, in pixels with no zoom.
const ITEM_DISTANCE: f64 = 40.0;

/// The part of a game window that is above the live notice.
const BOTTOM: f64 = 0.8;

/// What a card is at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CardSpot {
    /// Beside the cursor.
    Cursor,
    /// Beside the stash or the inventory when the cursor is in it, else beside the cursor. The card
    /// has the full height of the game and does not cover the item under the cursor.
    Panel,
    /// In the middle, near the bottom of the game window.
    Bottom,
}

/// Where the game shows a card.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct CardPlace {
    /// The window of the game, in units of `screen`.
    pub(super) game: Bounds<f64>,
    /// The cursor, in units of `screen`. For the price of an item, it is on the item.
    pub(super) cursor: Point<f64>,
    pub(super) screen: Screen,
    /// The zoom of the app.
    pub(super) zoom: f64,
    pub(super) spot: CardSpot,
}

impl CardPlace {
    /// The largest height of a card. A higher card scrolls.
    pub(super) fn max_height(&self) -> Pixels {
        let units = 2.0f64.mul_add(-self.edge(), self.game.size.height);
        Pixels::from(units / self.pixel())
    }

    /// The smallest distance from the edges of the game window, in units.
    fn edge(&self) -> f64 {
        match self.spot {
            CardSpot::Cursor | CardSpot::Bottom => EDGE_DISTANCE * self.screen.scale,
            CardSpot::Panel => 0.0,
        }
    }

    /// Whether a cursor at `at` is off the item that was under the cursor.
    pub(super) fn is_off_item(&self, at: Point<f64>) -> bool {
        let distance = (at.x - self.cursor.x).hypot(at.y - self.cursor.y);
        distance > ITEM_DISTANCE * self.screen.scale
    }

    /// The units in one pixel of a card.
    fn pixel(&self) -> f64 {
        self.screen.scale * self.zoom
    }

    /// The left and the right edge of what the card stays beside, with the distance from it, in
    /// units: the panel on the side of the cursor, or the cursor.
    fn beside(&self) -> (f64, f64, f64) {
        let Bounds { origin, size } = self.game;
        let panel = size.height * STASH_WIDTH;
        let x = self.cursor.x;
        let right = origin.x + size.width;
        match self.spot {
            CardSpot::Panel if x <= origin.x + panel => (origin.x, origin.x + panel, 0.0),
            CardSpot::Panel if x >= right - panel => (right - panel, right, 0.0),
            CardSpot::Panel | CardSpot::Cursor | CardSpot::Bottom => {
                let distance = CURSOR_DISTANCE * self.screen.scale;
                (x, x, distance)
            }
        }
    }

    /// Whether a card of the width `width` is on the left side of the cursor or of its panel.
    pub(super) fn is_on_left(&self, width: Pixels) -> bool {
        self.fits_left(self.units(width))
    }

    /// [`Self::is_on_left`] for a width in units. The card is on the right side when it has room
    /// there. Beside the left panel, a card that is too wide covers a part of the panel.
    fn fits_left(&self, width: f64) -> bool {
        let (left, right, distance) = self.beside();
        let Bounds { origin, size } = self.game;
        let has_room = right + distance + width <= origin.x + size.width - self.edge();
        !has_room && left > origin.x
    }

    /// `length` in whole units. A length that is a little too long by rounding does not need one
    /// more unit.
    fn units(&self, length: Pixels) -> f64 {
        (f64::from(length) * self.pixel() - 0.01).ceil()
    }

    /// The bounds of a card of the size `card`: on the right side of the cursor or of its panel, or
    /// on the left side when it has no room there. It is around the cursor, or it has the top edge
    /// `top`. It is always in the window of the game. Beside a panel, it has the full height.
    pub(super) fn bounds(&self, card: Size<Pixels>, top: Option<f64>) -> Bounds<f64> {
        let mut card = card.map(|length| self.units(length));
        if self.spot == CardSpot::Panel {
            card.height = self.game.size.height;
        }
        let (left, right, distance) = self.beside();
        let edge = self.edge();
        let inside = |start: f64, first: f64, length: f64, card: f64| {
            // The first edge wins in a window that is too small.
            start.min(first + length - edge - card).max(first + edge)
        };
        let Bounds { origin, size } = self.game;
        let x = if self.spot == CardSpot::Bottom {
            origin.x + (size.width - card.width) / 2.0
        } else if self.fits_left(card.width) {
            left - distance - card.width
        } else {
            right + distance
        };
        let y = top.unwrap_or(if self.spot == CardSpot::Bottom {
            size.height.mul_add(BOTTOM, origin.y) - card.height
        } else {
            self.cursor.y - card.height / 2.0
        });
        Bounds {
            origin: point(
                inside(x, origin.x, size.width, card.width),
                inside(y, origin.y, size.height, card.height),
            ),
            size: card,
        }
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Bounds, DisplayId, point, px, size};

    use super::{CardPlace, CardSpot};
    use crate::windows::overlay::input::Screen;

    fn place(x: f64, y: f64, scale: f64) -> CardPlace {
        CardPlace {
            game: Bounds::new(point(100.0, 0.0), size(1440.0, 900.0)),
            cursor: point(x, y),
            screen: Screen {
                display: DisplayId::new(1),
                origin: point(0.0, 0.0),
                scale,
            },
            zoom: 1.0,
            spot: CardSpot::Cursor,
        }
    }

    #[test]
    fn a_card_is_beside_the_cursor() {
        let card = size(px(400.0), px(200.0));
        assert_eq!(
            place(300.0, 450.0, 1.0).bounds(card, None),
            Bounds::new(point(324.0, 350.0), size(400.0, 200.0))
        );
        assert_eq!(
            place(1400.0, 450.0, 1.0).bounds(card, None),
            Bounds::new(point(976.0, 350.0), size(400.0, 200.0))
        );
    }

    #[test]
    fn a_price_has_the_full_height_beside_the_panel_of_the_cursor() {
        let card = size(px(400.0), px(900.0));
        let bounds = |x: f64, scale: f64| {
            let mut place = place(x, 450.0, scale);
            place.spot = CardSpot::Panel;
            assert!((f64::from(place.max_height()) * scale - 900.0).abs() < 0.1);
            let bounds = place.bounds(card, None);
            assert!((bounds.top() - 0.0).abs() < 0.1);
            assert!((bounds.size.height - 900.0).abs() < 0.1);
            bounds
        };
        // Each panel of this window is 555 units wide.
        assert!((bounds(300.0, 1.0).left() - 655.0).abs() < 0.1);
        assert!((bounds(1400.0, 1.0).right() - 985.0).abs() < 0.1);
        assert!((bounds(1400.0, 1.5).right() - 985.0).abs() < 0.1);
    }

    #[test]
    fn a_price_does_not_cover_a_cursor_that_is_in_no_panel() {
        let mut place = place(800.0, 450.0, 1.0);
        place.spot = CardSpot::Panel;
        let card = size(px(400.0), px(900.0));
        assert!((place.bounds(card, None).left() - 824.0).abs() < 0.1);
        place.game.size.width = 1100.0;
        place.game.size.height = 400.0;
        assert!((place.bounds(card, None).right() - 776.0).abs() < 0.1);
    }

    #[test]
    fn a_price_that_is_too_wide_covers_only_a_part_of_the_panel() {
        let card = size(px(930.0), px(900.0));
        let left = |x: f64| {
            let mut place = place(x, 450.0, 1.0);
            place.spot = CardSpot::Panel;
            place.bounds(card, None).left()
        };
        // The panels end at 655 and 985, and the window ends at 1540.
        assert!((left(300.0) - 610.0).abs() < 0.1);
        assert!((left(1400.0) - 100.0).abs() < 0.1);
    }

    #[test]
    fn the_live_notice_is_in_the_middle_near_the_bottom() {
        let mut place = place(300.0, 450.0, 1.0);
        place.spot = CardSpot::Bottom;
        assert_eq!(
            place.bounds(size(px(400.0), px(60.0)), None),
            Bounds::new(point(620.0, 660.0), size(400.0, 60.0))
        );
    }

    #[test]
    fn a_card_with_a_new_size_keeps_its_top_edge() {
        let place = place(300.0, 450.0, 1.0);
        let top = |height: f32| {
            let bounds = place.bounds(size(px(400.0), px(height)), Some(350.0));
            bounds.top()
        };
        assert!((top(400.0) - 350.0).abs() < 0.1);
        assert!((top(700.0) - 188.0).abs() < 0.1, "it stays in the window");
    }

    #[test]
    fn a_card_stays_in_the_window_of_the_game() {
        let card = size(px(400.0), px(200.0));
        assert!((place(300.0, 5.0, 1.0).bounds(card, None).top() - 12.0).abs() < 0.1);
        assert!((place(300.0, 890.0, 1.0).bounds(card, None).bottom() - 888.0).abs() < 0.1);
        assert!((place(300.0, 5.0, 1.0).max_height() - px(876.0)).abs() < px(0.1));
    }

    #[test]
    fn a_card_has_whole_units() {
        let mut place = place(300.0, 450.0, 1.0);
        place.zoom = f64::from(1.1_f32);
        let bounds = place.bounds(size(px(400.0), px(49.6)), None);
        assert_eq!(bounds.size, size(440.0, 55.0));
    }

    #[test]
    fn a_cursor_near_the_item_is_still_on_it() {
        let is_off = |scale: f64, x: f64, y: f64| {
            let place = place(300.0, 450.0, scale);
            place.is_off_item(point(300.0 + x, 450.0 + y))
        };
        assert!(!is_off(1.0, -24.0, 24.0));
        assert!(is_off(1.0, -30.0, 30.0));
        assert!(!is_off(2.0, -30.0, 30.0));
    }

    #[test]
    fn a_card_is_larger_on_a_screen_with_more_pixels() {
        let bounds = place(300.0, 450.0, 1.5).bounds(size(px(400.0), px(200.0)), None);
        assert_eq!(bounds.size, size(600.0, 300.0));
        assert!((bounds.left() - 336.0).abs() < 0.1);
    }
}
