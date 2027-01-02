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

/// The space between a price card and the preview of a listed item, in pixels with no zoom.
const PREVIEW_GAP: f64 = 4.0;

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

    /// The bounds of a listing preview of size `preview`, beside a price card of width `card_width`
    /// (with listings of width `listings_width`) at `card`, level with a row at `row_y` pixels from
    /// the top of the card.
    ///
    /// The preview stands on the side of the card that is away from the checked item, inside the
    /// window of the game. Without room there, it covers the related items panel and never the
    /// listings.
    pub(super) fn preview_bounds(
        &self,
        card: Bounds<f64>,
        card_width: Pixels,
        listings_width: Pixels,
        row_y: Pixels,
        preview: Size<Pixels>,
    ) -> Bounds<f64> {
        let preview_w = self.units(preview.width);
        let preview_h = self.units(preview.height).min(self.game.size.height);
        let gap = PREVIEW_GAP * self.screen.scale;
        let is_on_left = self.is_on_left(card_width);
        let listings_w = self.units(listings_width).min(card.size.width);
        let listings_left = if is_on_left {
            card.right() - listings_w
        } else {
            card.left()
        };
        let listings_right = listings_left + listings_w;
        let game_left = self.game.left();
        let game_right = self.game.right();
        let right_of_card = card.right() + gap;
        let left_of_card = card.left() - gap - preview_w;
        let right_of_listings = (listings_right + gap).min(game_right - preview_w);
        let left_of_listings = (listings_left - gap - preview_w).max(game_left);
        let x = if is_on_left {
            if left_of_card >= game_left {
                left_of_card
            } else if left_of_listings + preview_w <= listings_left {
                left_of_listings
            } else if right_of_listings >= listings_right {
                right_of_listings
            } else {
                left_of_card.min(game_right - preview_w).max(game_left)
            }
        } else if right_of_card + preview_w <= game_right {
            right_of_card
        } else if right_of_listings >= listings_right {
            right_of_listings
        } else if left_of_listings + preview_w <= listings_left {
            left_of_listings
        } else {
            right_of_card.min(game_right - preview_w).max(game_left)
        };
        let top = f64::from(row_y)
            .mul_add(self.pixel(), card.origin.y)
            .round();
        let y = top.min(self.game.bottom() - preview_h).max(self.game.top());
        Bounds {
            origin: point(x, y),
            size: gpui::size(preview_w, preview_h),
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

    fn price_place(game_size: gpui::Size<f64>, cursor_x: f64) -> CardPlace {
        CardPlace {
            game: Bounds::new(point(100.0, 0.0), game_size),
            cursor: point(100.0 + cursor_x, 450.0),
            screen: Screen {
                display: DisplayId::new(1),
                origin: point(0.0, 0.0),
                scale: 1.0,
            },
            zoom: 1.0,
            spot: CardSpot::Panel,
        }
    }

    #[test]
    fn preview_stands_beside_card_in_1920x1080_with_and_without_related() {
        let game = size(1920.0, 1080.0);
        let listings_w = px(400.0);
        let preview_size = size(px(340.0), px(300.0));
        for has_related in [false, true] {
            let card_w = px(if has_related { 700.0 } else { 400.0 });
            // Checked item in the stash (left): preview stands on the right of the card.
            let left_item = price_place(game, 200.0);
            let card = left_item.bounds(size(card_w, px(1080.0)), None);
            let preview =
                left_item.preview_bounds(card, card_w, listings_w, px(400.0), preview_size);
            assert!(preview.left() >= card.right(), "has_related={has_related}");
            assert!(preview.right() <= left_item.game.right());
            assert!((preview.top() - 400.0).abs() < 0.1);

            // Checked item in the inventory (right): preview stands on the left of the card.
            let right_item = price_place(game, 1700.0);
            let card = right_item.bounds(size(card_w, px(1080.0)), None);
            let preview =
                right_item.preview_bounds(card, card_w, listings_w, px(400.0), preview_size);
            assert!(preview.right() <= card.left(), "has_related={has_related}");
            assert!(preview.left() >= right_item.game.left());
            assert!((preview.top() - 400.0).abs() < 0.1);
        }
    }

    #[test]
    fn preview_covers_related_panel_in_1440x900_and_never_covers_listings() {
        let game = size(1440.0, 900.0);
        let listings_w = px(400.0);
        let preview_size = size(px(340.0), px(300.0));

        // Without related items, both sides fit outside the card.
        let card_w = px(400.0);
        let left_item = price_place(game, 200.0);
        let card = left_item.bounds(size(card_w, px(900.0)), None);
        let preview = left_item.preview_bounds(card, card_w, listings_w, px(300.0), preview_size);
        assert!(preview.left() >= card.right());
        assert!(preview.right() <= left_item.game.right());

        let right_item = price_place(game, 1200.0);
        let card = right_item.bounds(size(card_w, px(900.0)), None);
        let preview = right_item.preview_bounds(card, card_w, listings_w, px(300.0), preview_size);
        assert!(preview.right() <= card.left());
        assert!(preview.left() >= right_item.game.left());

        // With related items, there is no room outside the card, so the preview covers the related
        // panel and never the listings.
        let full_w = px(700.0);
        let card = left_item.bounds(size(full_w, px(900.0)), None);
        let listings_right = card.left() + 400.0;
        let preview = left_item.preview_bounds(card, full_w, listings_w, px(300.0), preview_size);
        assert!(preview.left() >= listings_right, "never covers listings");
        assert!(preview.left() < card.right(), "covers the related panel");
        assert!(preview.right() <= left_item.game.right());

        let card = right_item.bounds(size(full_w, px(900.0)), None);
        let listings_left = card.right() - 400.0;
        let preview = right_item.preview_bounds(card, full_w, listings_w, px(300.0), preview_size);
        assert!(preview.right() <= listings_left, "never covers listings");
        assert!(preview.right() > card.left(), "covers the related panel");
        assert!(preview.left() >= right_item.game.left());
    }

    #[test]
    fn preview_stays_inside_game_when_higher_than_the_space() {
        let place = price_place(size(1440.0, 900.0), 200.0);
        let card_w = px(400.0);
        let card = place.bounds(size(card_w, px(900.0)), None);

        // Higher than the space below the row: shifts up to fit inside the game window.
        let near_bottom =
            place.preview_bounds(card, card_w, card_w, px(700.0), size(px(340.0), px(400.0)));
        assert!((near_bottom.bottom() - 900.0).abs() < 0.1);
        assert!((near_bottom.top() - 500.0).abs() < 0.1);

        // Higher than the whole game window: fills from top to bottom without leaving the game.
        let taller =
            place.preview_bounds(card, card_w, card_w, px(300.0), size(px(340.0), px(1200.0)));
        assert!((taller.top() - 0.0).abs() < 0.1);
        assert!((taller.bottom() - 900.0).abs() < 0.1);
        assert!((taller.size.height - 900.0).abs() < 0.1);
    }
}
