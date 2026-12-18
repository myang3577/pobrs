//! The view box that each draw item can paint, so that a tile paints only its own items.

use pob_tree_model::draw::{DrawItem, Segment, Shape};
use pob_tree_model::geometry::{Point, Rect, Size};

/// A box from `min` to `max`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Bounds {
    pub(crate) min: Point,
    pub(crate) max: Point,
}

impl Bounds {
    fn around(center: Point, reach: f64) -> Self {
        Self {
            min: Point::new(center.x - reach, center.y - reach),
            max: Point::new(center.x + reach, center.y + reach),
        }
    }

    fn of_points(points: impl IntoIterator<Item = Point>) -> Option<Self> {
        let mut points = points.into_iter();
        let first = points.next()?;
        Some(points.fold(
            Self {
                min: first,
                max: first,
            },
            |bounds, point| Self {
                min: Point::new(bounds.min.x.min(point.x), bounds.min.y.min(point.y)),
                max: Point::new(bounds.max.x.max(point.x), bounds.max.y.max(point.y)),
            },
        ))
    }

    fn of_rect(rect: Rect) -> Self {
        Self {
            min: rect.origin,
            max: Point::new(
                rect.origin.x + rect.size.width,
                rect.origin.y + rect.size.height,
            ),
        }
    }

    fn union(self, other: Self) -> Self {
        Self {
            min: Point::new(self.min.x.min(other.min.x), self.min.y.min(other.min.y)),
            max: Point::new(self.max.x.max(other.max.x), self.max.y.max(other.max.y)),
        }
    }

    fn grown(self, by: f64) -> Self {
        Self {
            min: Point::new(self.min.x - by, self.min.y - by),
            max: Point::new(self.max.x + by, self.max.y + by),
        }
    }

    /// Whether the box meets the rectangle at `origin` of `size`.
    pub(crate) fn meets(self, origin: Point, size: Size) -> bool {
        self.max.x >= origin.x
            && self.max.y >= origin.y
            && self.min.x <= origin.x + size.width
            && self.min.y <= origin.y + size.height
    }
}

/// The box that `item` can paint, in view pixels. `None` for the items that paint the whole
/// view. `glow_reach` is the reach of a glow of blur 1 in view pixels.
pub(crate) fn item_bounds(item: &DrawItem, glow_reach: f64) -> Option<Bounds> {
    match item {
        DrawItem::Clear(_) | DrawItem::Tile(_) => None,
        DrawItem::Sprite(sprite) => {
            let rect = Bounds::of_rect(sprite.dest);
            if sprite.rotation == 0.0 {
                return Some(rect.grown(1.0));
            }
            let size = sprite.dest.size;
            Some(Bounds::around(
                sprite.dest.center(),
                size.width.hypot(size.height) / 2.0 + 1.0,
            ))
        }
        DrawItem::StraightConnector(connector) => Bounds::of_points([connector.from, connector.to])
            .map(|bounds| bounds.grown(connector.thickness / 2.0 + 1.0)),
        DrawItem::OrbitConnector(connector) => Some(Bounds::around(
            connector.center,
            connector.outer_radius * std::f64::consts::SQRT_2 + 1.0,
        )),
        DrawItem::Stroke(stroke) => {
            let reach = stroke.width / 2.0
                + 1.0
                + stroke.glow.map_or(0.0, |glow| glow.blur * glow_reach * 1.5);
            stroke
                .segments
                .iter()
                .map(segment_bounds)
                .reduce(Bounds::union)
                .map(|bounds| bounds.grown(reach))
        }
        DrawItem::Fill(fill) => shape_bounds(&fill.shape).map(|bounds| bounds.grown(1.0)),
        DrawItem::Text(label) => {
            let chars = f64::from(u32::try_from(label.text.chars().count()).unwrap_or(u32::MAX));
            let half = Size::new(chars * label.size * 0.4 + 2.0, label.size);
            Some(Bounds {
                min: Point::new(label.center.x - half.width, label.center.y - half.height),
                max: Point::new(label.center.x + half.width, label.center.y + half.height),
            })
        }
    }
}

fn segment_bounds(segment: &Segment) -> Bounds {
    match *segment {
        Segment::Line { from, to } => Bounds {
            min: Point::new(from.x.min(to.x), from.y.min(to.y)),
            max: Point::new(from.x.max(to.x), from.y.max(to.y)),
        },
        Segment::Arc { center, radius, .. } | Segment::Circle { center, radius } => {
            Bounds::around(center, radius)
        }
    }
}

fn shape_bounds(shape: &Shape) -> Option<Bounds> {
    match shape {
        Shape::Circle { center, radius } => Some(Bounds::around(*center, *radius)),
        Shape::Annulus { center, outer, .. } => Some(Bounds::around(*center, *outer)),
        Shape::Polygon(points) => Bounds::of_points(points.iter().copied()),
    }
}
