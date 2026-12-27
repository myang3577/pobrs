//! The place of a card on the screen.

use gpui::{Bounds, Pixels, Point, Size, point};

use crate::windows::overlay::input::Screen;

/// The distance of a card from the cursor, in pixels with no zoom.
const CURSOR_DISTANCE: f64 = 24.0;

/// The smallest distance of a card from the edges of the game window, in pixels with no zoom.
const EDGE_DISTANCE: f64 = 12.0;

/// Where the game shows a card.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct CardPlace {
    /// The window of the game, in units of `screen`.
    pub(super) game: Bounds<f64>,
    /// The cursor, in units of `screen`.
    pub(super) cursor: Point<f64>,
    pub(super) screen: Screen,
    /// The zoom of the app.
    pub(super) zoom: f64,
}

impl CardPlace {
    /// The largest height of a card. A higher card scrolls.
    pub(super) fn max_height(&self) -> Pixels {
        let units = 2.0f64.mul_add(-EDGE_DISTANCE * self.screen.scale, self.game.size.height);
        Pixels::from(units / self.pixel())
    }

    /// The units in one pixel of a card.
    fn pixel(&self) -> f64 {
        self.screen.scale * self.zoom
    }

    /// The bounds of a card of the size `card`: on the right side of the cursor, or on the left
    /// side when it has no room there. It is always in the window of the game.
    pub(super) fn bounds(&self, card: Size<Pixels>) -> Bounds<f64> {
        // A length that is a little too long by rounding does not need one more unit.
        let card = card.map(|length| (f64::from(length) * self.pixel() - 0.01).ceil());
        let distance = CURSOR_DISTANCE * self.screen.scale;
        let edge = EDGE_DISTANCE * self.screen.scale;
        let inside = |start: f64, first: f64, length: f64, card: f64| {
            // The first edge wins in a window that is too small.
            start.min(first + length - edge - card).max(first + edge)
        };
        let Bounds { origin, size } = self.game;
        let right = self.cursor.x + distance;
        let has_room = right + card.width <= origin.x + size.width - edge;
        let x = if has_room {
            right
        } else {
            self.cursor.x - distance - card.width
        };
        let y = self.cursor.y - card.height / 2.0;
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

    use super::CardPlace;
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
        }
    }

    #[test]
    fn a_card_is_beside_the_cursor() {
        let card = size(px(400.0), px(200.0));
        assert_eq!(
            place(300.0, 450.0, 1.0).bounds(card),
            Bounds::new(point(324.0, 350.0), size(400.0, 200.0))
        );
        assert_eq!(
            place(1400.0, 450.0, 1.0).bounds(card),
            Bounds::new(point(976.0, 350.0), size(400.0, 200.0))
        );
    }

    #[test]
    fn a_card_stays_in_the_window_of_the_game() {
        let card = size(px(400.0), px(200.0));
        assert!((place(300.0, 5.0, 1.0).bounds(card).top() - 12.0).abs() < 0.1);
        assert!((place(300.0, 890.0, 1.0).bounds(card).bottom() - 888.0).abs() < 0.1);
        assert!((place(300.0, 5.0, 1.0).max_height() - px(876.0)).abs() < px(0.1));
    }

    #[test]
    fn a_card_has_whole_units() {
        let mut place = place(300.0, 450.0, 1.0);
        place.zoom = f64::from(1.1_f32);
        let bounds = place.bounds(size(px(400.0), px(49.6)));
        assert_eq!(bounds.size, size(440.0, 55.0));
    }

    #[test]
    fn a_card_is_larger_on_a_screen_with_more_pixels() {
        let bounds = place(300.0, 450.0, 1.5).bounds(size(px(400.0), px(200.0)));
        assert_eq!(bounds.size, size(600.0, 300.0));
        assert!((bounds.left() - 336.0).abs() < 0.1);
    }
}
