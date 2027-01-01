//! Places on the screen: the cursor, the displays, and the windows of the game and the overlay.

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "windows")]
mod windows;

use gpui::{Bounds, DisplayId, Pixels, Point, point};

#[cfg(target_os = "macos")]
pub(super) use macos::{
    cursor, frontmost_window, hide_window, move_window, pass_mouse, screen_at, show_window,
};
#[cfg(target_os = "windows")]
pub(super) use windows::{
    cursor, frontmost_window, hide_window, move_window, pass_mouse, screen_at, show_window,
};

/// A display. The system gives places on it in units: points on macOS, and pixels on Windows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Screen {
    /// The display for a new window.
    pub display: DisplayId,
    /// The place in units from which GPUI counts the place of a new window.
    pub origin: Point<f64>,
    /// The units in one pixel of a window with no zoom.
    pub scale: f64,
}

impl Screen {
    /// The bounds of a new window at the place `units`.
    #[must_use]
    pub fn window_bounds(&self, units: Bounds<f64>) -> Bounds<Pixels> {
        let origin = point(
            units.origin.x - self.origin.x,
            units.origin.y - self.origin.y,
        );
        Bounds {
            origin: origin.map(|length| Pixels::from(length / self.scale)),
            size: units.size.map(|length| Pixels::from(length / self.scale)),
        }
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Bounds, DisplayId, point, px, size};

    use super::Screen;

    #[test]
    fn a_new_window_has_its_place_from_the_origin_of_the_screen() {
        let screen = Screen {
            display: DisplayId::new(2),
            origin: point(1000.0, 0.0),
            scale: 2.0,
        };
        let units = Bounds::new(point(1200.0, 50.0), size(800.0, 600.0));
        assert_eq!(
            screen.window_bounds(units),
            Bounds::new(point(px(100.0), px(25.0)), size(px(400.0), px(300.0)))
        );
    }
}
