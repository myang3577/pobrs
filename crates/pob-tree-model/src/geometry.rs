//! Points, sizes, and arcs in tree units or screen pixels.

use std::f64::consts::{PI, TAU};

/// A point. Y grows downward, in tree units and in screen pixels.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Point {
    /// Horizontal coordinate.
    pub x: f64,
    /// Vertical coordinate.
    pub y: f64,
}

impl Point {
    /// The point at `x`, `y`.
    #[must_use]
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    /// The distance to `other`.
    #[must_use]
    pub fn distance(self, other: Self) -> f64 {
        (self.x - other.x).hypot(self.y - other.y)
    }
}

/// A width and a height.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Size {
    /// Horizontal extent.
    pub width: f64,
    /// Vertical extent.
    pub height: f64,
}

impl Size {
    /// The size `width` by `height`.
    #[must_use]
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }

    /// The size multiplied by `factor`.
    #[must_use]
    pub fn scaled(self, factor: f64) -> Self {
        Self::new(self.width * factor, self.height * factor)
    }

    /// Whether the size has no area.
    #[must_use]
    pub fn is_empty(self) -> bool {
        self.width <= 0.0 || self.height <= 0.0
    }
}

/// An axis-aligned rectangle.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    /// The top-left corner.
    pub origin: Point,
    /// The extent.
    pub size: Size,
}

impl Rect {
    /// The rectangle of `size` centered on `center`.
    #[must_use]
    pub fn centered(center: Point, size: Size) -> Self {
        Self {
            origin: Point::new(center.x - size.width / 2.0, center.y - size.height / 2.0),
            size,
        }
    }

    /// The center of the rectangle.
    #[must_use]
    pub fn center(self) -> Point {
        Point::new(
            self.origin.x + self.size.width / 2.0,
            self.origin.y + self.size.height / 2.0,
        )
    }
}

/// The angles of a circular arc, in radians from the positive X axis, clockwise on screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArcSweep {
    /// The angle of the start point.
    pub start: f64,
    /// The angle of the end point. It is below `start` for an counterclockwise sweep.
    pub end: f64,
    /// Whether the arc runs counterclockwise from `start` to `end`.
    pub counterclockwise: bool,
}

/// The sweep from `from` to `to` around `center`, on the shorter side of the circle.
#[must_use]
pub fn arc_sweep(center: Point, from: Point, to: Point) -> ArcSweep {
    let start = (from.y - center.y).atan2(from.x - center.x);
    let end = (to.y - center.y).atan2(to.x - center.x);
    // Wraps the difference into [-PI, PI), so that the sweep never exceeds half a circle.
    let delta = (end - start + PI).rem_euclid(TAU) - PI;
    ArcSweep {
        start,
        end: start + delta,
        counterclockwise: delta < 0.0,
    }
}

/// Whether a disc of `radius` around `center` is fully outside a view of `size`.
#[must_use]
pub fn is_offscreen(center: Point, radius: f64, size: Size) -> bool {
    center.x < -radius
        || center.y < -radius
        || center.x > size.width + radius
        || center.y > size.height + radius
}

/// Whether a box of `extent` centered on `center` misses a view of `size`.
#[must_use]
pub fn is_box_offscreen(center: Point, extent: Size, size: Size) -> bool {
    let half_width = extent.width / 2.0;
    let half_height = extent.height / 2.0;
    center.x + half_width < 0.0
        || center.y + half_height < 0.0
        || center.x - half_width > size.width
        || center.y - half_height > size.height
}

#[cfg(test)]
mod tests {
    use std::f64::consts::{FRAC_PI_2, PI};

    use super::{Point, Size, arc_sweep, is_box_offscreen, is_offscreen};

    #[test]
    fn sweeps_the_shorter_side_of_the_circle() {
        let center = Point::new(0.0, 0.0);
        let sweep = arc_sweep(center, Point::new(1.0, 0.0), Point::new(0.0, 1.0));
        assert!(!sweep.counterclockwise);
        assert!((sweep.end - sweep.start - FRAC_PI_2).abs() < 1e-9);
        let back = arc_sweep(center, Point::new(0.0, 1.0), Point::new(1.0, 0.0));
        assert!(back.counterclockwise);
        // Across the negative X axis, the sweep wraps instead of turning the long way.
        let wrap = arc_sweep(center, Point::new(-1.0, -0.1), Point::new(-1.0, 0.1));
        assert!(wrap.counterclockwise);
        assert!((wrap.start - wrap.end).abs() < PI / 4.0);
    }

    #[test]
    fn culls_discs_and_boxes_outside_the_view() {
        let size = Size::new(100.0, 50.0);
        assert!(!is_offscreen(Point::new(-5.0, 10.0), 6.0, size));
        assert!(is_offscreen(Point::new(-5.0, 10.0), 4.0, size));
        assert!(!is_box_offscreen(
            Point::new(105.0, 10.0),
            Size::new(12.0, 2.0),
            size
        ));
        assert!(is_box_offscreen(
            Point::new(105.0, 10.0),
            Size::new(8.0, 2.0),
            size
        ));
    }
}
