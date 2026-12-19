//! Paths of the draw list shapes: lines, arcs, circles, and annular wedges.

use std::f64::consts::FRAC_PI_2;

use pob_tree_model::draw::{Segment, Shape};
use pob_tree_model::geometry::Point;
use tiny_skia::{Path, PathBuilder};

/// A pixel count of a pixmap as a coordinate.
#[expect(
    clippy::cast_precision_loss,
    reason = "pixmap sides are far below 2^24 pixels"
)]
pub(crate) const fn side(pixels: u32) -> f32 {
    pixels as f32
}

/// A view coordinate as a path coordinate.
#[expect(
    clippy::cast_possible_truncation,
    reason = "view pixels fit f32 with room to spare"
)]
pub(crate) const fn f(value: f64) -> f32 {
    value as f32
}

fn point_on(center: Point, radius: f64, angle: f64) -> (f32, f32) {
    let (sin, cos) = angle.sin_cos();
    (
        f(radius.mul_add(cos, center.x)),
        f(radius.mul_add(sin, center.y)),
    )
}

/// Adds the arc from `start` to `end` (radians, clockwise in the view) as cubic curves of at
/// most a quarter turn. The arc starts with a line from the current point, or a move when
/// `move_to` is set.
pub(super) fn push_arc(
    builder: &mut PathBuilder,
    (center, radius): (Point, f64),
    (start, end): (f64, f64),
    move_to: bool,
) {
    let (x, y) = point_on(center, radius, start);
    if move_to {
        builder.move_to(x, y);
    } else {
        builder.line_to(x, y);
    }
    let sweep = end - start;
    if sweep == 0.0 || radius <= 0.0 {
        return;
    }
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a few quarter turns at most"
    )]
    let parts = (sweep.abs() / FRAC_PI_2).ceil().clamp(1.0, 64.0) as u32;
    let step = sweep / f64::from(parts);
    let handle = 4.0 / 3.0 * (step / 4.0).tan() * radius;
    let mut angle = start;
    for _ in 0..parts {
        let next = angle + step;
        let (sin_a, cos_a) = angle.sin_cos();
        let (sin_b, cos_b) = next.sin_cos();
        let (x2, y2) = point_on(center, radius, next);
        builder.cubic_to(
            f(center.x + radius * cos_a - handle * sin_a),
            f(center.y + radius * sin_a + handle * cos_a),
            f(center.x + radius * cos_b + handle * sin_b),
            f(center.y + radius * sin_b - handle * cos_b),
            x2,
            y2,
        );
        angle = next;
    }
}

/// The end angle of a canvas `arc` from `start` to `end`: canvas arcs always run one way, and
/// a full turn or more draws a circle.
fn arc_end(start: f64, end: f64, counterclockwise: bool) -> f64 {
    let turn = std::f64::consts::TAU;
    if counterclockwise {
        if start - end >= turn {
            return start - turn;
        }
        start - (start - end).rem_euclid(turn)
    } else {
        if end - start >= turn {
            return start + turn;
        }
        start + (end - start).rem_euclid(turn)
    }
}

/// The path of stroked segments, each its own subpath.
pub(super) fn segments_path(segments: &[Segment]) -> Option<Path> {
    let mut builder = PathBuilder::new();
    for segment in segments {
        match *segment {
            Segment::Line { from, to } => {
                builder.move_to(f(from.x), f(from.y));
                builder.line_to(f(to.x), f(to.y));
            }
            Segment::Arc {
                center,
                radius,
                start,
                end,
                counterclockwise,
            } => {
                let end = arc_end(start, end, counterclockwise);
                push_arc(&mut builder, (center, radius), (start, end), true);
            }
            Segment::Circle { center, radius } => {
                builder.push_circle(f(center.x), f(center.y), f(radius));
            }
        }
    }
    builder.finish()
}

/// The path of a filled shape. An annulus fills with the even-odd rule.
pub(super) fn shape_path(shape: &Shape) -> Option<Path> {
    let mut builder = PathBuilder::new();
    match shape {
        Shape::Circle { center, radius } => {
            builder.push_circle(f(center.x), f(center.y), f(*radius));
        }
        Shape::Annulus {
            center,
            inner,
            outer,
        } => {
            builder.push_circle(f(center.x), f(center.y), f(*outer));
            builder.push_circle(f(center.x), f(center.y), f(*inner));
        }
        Shape::Polygon(points) => {
            let mut points = points.iter();
            let first = points.next()?;
            builder.move_to(f(first.x), f(first.y));
            for point in points {
                builder.line_to(f(point.x), f(point.y));
            }
            builder.close();
        }
    }
    builder.finish()
}

/// The part of the ring between `inner` and `outer` around `center`, from `start` to `end`.
pub(super) fn wedge_path(
    center: Point,
    (inner, outer): (f64, f64),
    (start, end): (f64, f64),
) -> Option<Path> {
    let mut builder = PathBuilder::new();
    push_arc(&mut builder, (center, outer), (start, end), true);
    push_arc(&mut builder, (center, inner.max(0.0)), (end, start), false);
    builder.close();
    builder.finish()
}

#[cfg(test)]
mod tests {
    use std::f64::consts::{FRAC_PI_2, PI, TAU};

    use super::arc_end;

    #[test]
    fn runs_canvas_arcs_one_way() {
        assert!((arc_end(0.0, FRAC_PI_2, false) - FRAC_PI_2).abs() < 1e-12);
        assert!((arc_end(FRAC_PI_2, 0.0, false) - TAU).abs() < 1e-12);
        assert!((arc_end(0.0, FRAC_PI_2, true) - (FRAC_PI_2 - TAU)).abs() < 1e-12);
        assert!((arc_end(0.0, 3.0 * TAU, false) - TAU).abs() < 1e-12);
        assert!((arc_end(PI, 0.0, true) - 0.0).abs() < 1e-12);
    }
}
