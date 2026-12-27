//! Changes the stash tab with `Ctrl` and the mouse wheel.

use gpui::{Bounds, Point};

use super::Overlay;
use super::input::{Stroke, WheelTurn};

/// The width of the stash panel, and of the inventory on the other side, for each unit of the
/// height of the game.
pub(super) const STASH_WIDTH: f64 = 370.0 / 600.0;

/// The top and the bottom of the stash for each unit of the height of the game.
const STASH_ROWS: std::ops::Range<f64> = 154.0 / 1600.0..1192.0 / 1600.0;

/// Whether `at` is on the place of the stash in the game `window`. The game itself changes the tab
/// there.
fn is_on_stash(window: Bounds<f64>, at: Point<f64>) -> bool {
    let x = at.x - window.origin.x;
    let row = (at.y - window.origin.y) / window.size.height;
    x <= window.size.height * STASH_WIDTH && STASH_ROWS.contains(&row)
}

impl Overlay {
    /// Goes to the previous or the next stash tab for a turn of the wheel at `at`.
    pub(super) fn turn_wheel(&self, turn: WheelTurn, at: Point<f64>) {
        if self.ready_game().is_none() {
            return;
        }
        let in_game = |window: Bounds<f64>| window.contains(&at) && !is_on_stash(window, at);
        if self.input.game_window().is_some_and(in_game) {
            self.input.send(&[match turn {
                WheelTurn::Up => Stroke::PreviousTab,
                WheelTurn::Down => Stroke::NextTab,
            }]);
        }
    }
}
