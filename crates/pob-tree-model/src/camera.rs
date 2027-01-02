//! The view of the tree: pan, zoom, fit, and the transforms between tree units and pixels.

use crate::geometry::{Point, Size};

/// The smallest zoom, in pixels per tree unit.
pub const MIN_SCALE: f64 = 0.01;
/// The largest zoom, in pixels per tree unit.
pub const MAX_SCALE: f64 = 2.0;
/// A fitted tree fills this share of the view.
const FIT_MARGIN: f64 = 0.95;

/// Maps tree units to view pixels: `screen = tree * scale + offset`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    /// Pixels per tree unit.
    pub scale: f64,
    /// The view position of the tree origin, in pixels.
    pub offset: Point,
}

impl Camera {
    /// The camera that centers `points` in a view of `size`, with `padding` tree units around.
    /// Without points, the tree origin is at the view center at scale 1.
    #[must_use]
    pub fn fit(points: impl IntoIterator<Item = Point>, size: Size, padding: f64) -> Self {
        let mut points = points.into_iter();
        let Some(first) = points.next() else {
            return Self {
                scale: 1.0,
                offset: Point::new(size.width / 2.0, size.height / 2.0),
            };
        };
        let (min, max) = points.fold((first, first), |(min, max), point| {
            (
                Point::new(min.x.min(point.x), min.y.min(point.y)),
                Point::new(max.x.max(point.x), max.y.max(point.y)),
            )
        });
        let span_x = (max.x - min.x + padding * 2.0).max(1.0);
        let span_y = (max.y - min.y + padding * 2.0).max(1.0);
        let scale = clamp_scale((size.width / span_x).min(size.height / span_y) * FIT_MARGIN);
        Self {
            scale,
            offset: Point::new(
                size.width / 2.0 - f64::midpoint(min.x, max.x) * scale,
                size.height / 2.0 - f64::midpoint(min.y, max.y) * scale,
            ),
        }
    }

    /// The view point of the tree point.
    #[must_use]
    pub fn project(self, tree: Point) -> Point {
        Point::new(
            tree.x.mul_add(self.scale, self.offset.x),
            tree.y.mul_add(self.scale, self.offset.y),
        )
    }

    /// The tree point at the view point.
    #[must_use]
    pub fn unproject(self, view: Point) -> Point {
        Point::new(
            (view.x - self.offset.x) / self.scale,
            (view.y - self.offset.y) / self.scale,
        )
    }

    /// The camera that draws each tree point where this one draws the point `offset` away.
    #[must_use]
    pub fn shifted(self, offset: Point) -> Self {
        Self {
            offset: self.project(offset),
            ..self
        }
    }

    /// Zooms by `factor` and keeps the tree point under the view `point` fixed.
    #[must_use]
    pub fn zoom_at(self, factor: f64, point: Point) -> Self {
        let scale = clamp_scale(self.scale * factor);
        let ratio = scale / self.scale;
        Self {
            scale,
            offset: Point::new(
                point.x - (point.x - self.offset.x) * ratio,
                point.y - (point.y - self.offset.y) * ratio,
            ),
        }
    }

    /// Pans by the pointer move from `from` to `to`, in view pixels.
    #[must_use]
    pub fn pan_by(self, from: Point, to: Point) -> Self {
        Self {
            offset: Point::new(self.offset.x + to.x - from.x, self.offset.y + to.y - from.y),
            ..self
        }
    }

    /// Pans so that the tree point `target` is at the center of a view of `size`. The zoom stays.
    #[must_use]
    pub fn center_on(self, target: Point, size: Size) -> Self {
        Self {
            offset: Point::new(
                size.width / 2.0 - target.x * self.scale,
                size.height / 2.0 - target.y * self.scale,
            ),
            ..self
        }
    }
}

fn clamp_scale(scale: f64) -> f64 {
    scale.clamp(MIN_SCALE, MAX_SCALE)
}

/// Pan and zoom steps that arrive faster than the view repaints, such as trackpad events. The
/// steps of one frame merge into one, and [`ViewSteps::apply`] applies them once.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ViewSteps {
    pan: Option<(Point, Point)>,
    zoom: Option<(f64, Point)>,
}

impl ViewSteps {
    /// Adds a drag from `from` to `to`. Drags of one frame join from the first start point.
    pub fn pan(&mut self, from: Point, to: Point) {
        let start = self.pan.map_or(from, |(start, _)| start);
        self.pan = Some((start, to));
    }

    /// Adds a zoom by `factor` about `point`. Zooms of one frame multiply, about the last point.
    pub fn zoom(&mut self, factor: f64, point: Point) {
        let total = self.zoom.map_or(factor, |(older, _)| older * factor);
        self.zoom = Some((total, point));
    }

    /// Whether a step waits.
    #[must_use]
    pub fn is_pending(&self) -> bool {
        self.pan.is_some() || self.zoom.is_some()
    }

    /// Applies the waiting steps to `camera`, the pan first, and clears them.
    #[must_use]
    pub fn apply(&mut self, camera: Camera) -> Camera {
        let mut next = camera;
        if let Some((from, to)) = self.pan.take() {
            next = next.pan_by(from, to);
        }
        if let Some((factor, point)) = self.zoom.take() {
            next = next.zoom_at(factor, point);
        }
        next
    }
}

#[cfg(test)]
mod tests {
    use super::{Camera, ViewSteps};
    use crate::geometry::{Point, Size};

    const SIZE: Size = Size::new(400.0, 400.0);

    fn nodes() -> [Point; 2] {
        [Point::new(-1000.0, -500.0), Point::new(1000.0, 500.0)]
    }

    #[test]
    fn fits_all_points_inside_the_view() {
        let camera = Camera::fit(nodes(), SIZE, 0.0);
        for node in nodes() {
            let at = camera.project(node);
            assert!((0.0..=SIZE.width).contains(&at.x));
            assert!((0.0..=SIZE.height).contains(&at.y));
        }
    }

    #[test]
    fn keeps_the_point_under_the_cursor_fixed_while_zooming() {
        let camera = Camera::fit(nodes(), SIZE, 0.0);
        let cursor = Point::new(120.0, 80.0);
        let zoomed = camera.zoom_at(1.5, cursor);
        let before = camera.unproject(cursor);
        let after = zoomed.unproject(cursor);
        assert!(before.distance(after) < 1e-9);
    }

    #[test]
    fn limits_the_zoom_range() {
        let camera = Camera::fit(nodes(), SIZE, 0.0);
        let origin = Point::default();
        assert!((camera.zoom_at(1e9, origin).scale - 2.0).abs() < f64::EPSILON);
        assert!((camera.zoom_at(1e-9, origin).scale - 0.01).abs() < f64::EPSILON);
    }

    #[test]
    fn pans_by_the_pointer_move() {
        let camera = Camera {
            scale: 1.0,
            offset: Point::new(5.0, 6.0),
        };
        let panned = camera.pan_by(Point::new(10.0, 10.0), Point::new(20.0, 8.0));
        assert_eq!(panned.offset, Point::new(15.0, 4.0));
    }

    #[test]
    fn centers_a_tree_point_and_keeps_the_zoom() {
        let camera = Camera {
            scale: 0.5,
            offset: Point::default(),
        };
        let centered = camera.center_on(Point::new(100.0, -40.0), SIZE);
        assert_eq!(
            centered.project(Point::new(100.0, -40.0)),
            Point::new(200.0, 200.0)
        );
        assert!((centered.scale - 0.5).abs() < f64::EPSILON);
    }

    #[test]
    fn merges_the_steps_of_one_frame() {
        let camera = Camera {
            scale: 1.0,
            offset: Point::default(),
        };
        let mut steps = ViewSteps::default();
        steps.pan(Point::new(0.0, 0.0), Point::new(3.0, 0.0));
        steps.pan(Point::new(3.0, 0.0), Point::new(5.0, 1.0));
        steps.zoom(1.25, Point::new(10.0, 10.0));
        steps.zoom(1.6, Point::new(20.0, 20.0));
        assert!(steps.is_pending());
        let next = steps.apply(camera);
        let expected = camera
            .pan_by(Point::new(0.0, 0.0), Point::new(5.0, 1.0))
            .zoom_at(2.0, Point::new(20.0, 20.0));
        assert!((next.scale - expected.scale).abs() < 1e-12);
        assert!(next.offset.distance(expected.offset) < 1e-9);
        assert!(!steps.is_pending());
    }
}
