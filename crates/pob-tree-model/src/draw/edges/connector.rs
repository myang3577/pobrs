//! Connector art along the edges: tiles of straight art, and quarters of orbit art.

use std::f64::consts::{FRAC_PI_2, PI};

use rustc_hash::FxHashMap;

use super::super::items::{DrawItem, OrbitConnector, StraightConnector};
use crate::art::{Sprite, Tint, TreeArt};
use crate::camera::Camera;
use crate::geometry::{Point, Size, arc_sweep};
use crate::layout::OrbitArc;

/// Straight connector art stays this thick in pixels at the smallest zoom, so the lines show.
const MIN_LINE_PX: f64 = 0.75;
/// The angle of the middle of the quarter in the orbit art. The orbit center is at the
/// bottom-right corner of the art, so the quarter runs clockwise from west to north.
const SPRITE_MID_ANGLE: f64 = PI * 1.25;
/// The smallest half width of the ring of orbit art that shows, in tree units. The `PoE` 1
/// sheet packs the quarters of several orbits into one square, so the inner limit cuts off the
/// smaller orbits, and the full thickness of the `PoE` 2 images stays.
const MIN_ORBIT_HALF_BAND: f64 = 20.0;

/// The upstream art state of a connector.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum ConnectorState {
    /// Not both ends are allocated.
    Normal,
    /// The edge of a previewed path.
    Intermediate,
    /// Both ends are allocated.
    Active,
}

impl ConnectorState {
    /// The state of an edge from whether its ends are allocated. `Intermediate` is only for the
    /// previewed path.
    pub(super) const fn of(from_allocated: bool, to_allocated: bool) -> Self {
        if from_allocated && to_allocated {
            Self::Active
        } else {
            Self::Normal
        }
    }

    /// The upstream name of the state in the art keys.
    const fn name(self) -> &'static str {
        match self {
            Self::Normal => "Normal",
            Self::Intermediate => "Intermediate",
            Self::Active => "Active",
        }
    }
}

/// An edge that draws with connector art, in view pixels.
#[derive(Debug, Clone, Copy)]
pub(super) struct ConnectorEdge<'a> {
    pub(super) from: Point,
    pub(super) to: Point,
    /// The orbit that the edge follows, in tree units. Straight when absent.
    pub(super) arc: Option<OrbitArc>,
    /// The connector art name.
    pub(super) art: &'a str,
    pub(super) state: ConnectorState,
    pub(super) tint: Option<Tint>,
}

/// The art and its size in tree units of one key: an art name, a state, and an orbit
/// number (`None` for straight art).
type ArtKey<'a> = (&'a str, ConnectorState, Option<usize>);

/// The connector art of one drawing. It looks up each key once, since all the edges of a tree
/// share a few keys.
pub(super) struct Connectors<'a> {
    art: &'a TreeArt,
    camera: Camera,
    found: FxHashMap<ArtKey<'a>, Option<(Sprite, Size)>>,
}

impl<'a> Connectors<'a> {
    pub(super) fn new(art: &'a TreeArt, camera: Camera) -> Self {
        Self {
            art,
            camera,
            found: FxHashMap::default(),
        }
    }

    /// Pushes the connector art of `edge`. False when the art is missing or has not loaded:
    /// the edge then draws as a stroke.
    pub(super) fn push(&mut self, out: &mut Vec<DrawItem>, edge: &ConnectorEdge<'a>) -> bool {
        match edge.arc {
            Some(arc) => self.push_orbit(out, edge, arc),
            None => self.push_straight(out, edge),
        }
    }

    fn lookup(&mut self, key: ArtKey<'a>) -> Option<(Sprite, Size)> {
        let art = self.art;
        *self.found.entry(key).or_insert_with(|| {
            let (name, state, orbit) = key;
            match orbit {
                Some(orbit) => art.orbit_connector(name, orbit, state.name()),
                None => art.straight_connector(name, state.name()),
            }
        })
    }

    /// Tiles of the straight art from one end to the other. Nothing draws for an edge of no
    /// length, but the edge does not fall back to a stroke.
    fn push_straight(&mut self, out: &mut Vec<DrawItem>, edge: &ConnectorEdge<'a>) -> bool {
        let Some((sprite, size)) = self.lookup((edge.art, edge.state, None)) else {
            return false;
        };
        let scale = self.camera.scale;
        let tile_length = size.width * scale;
        if edge.from.distance(edge.to) > 0.0 && tile_length > 0.0 {
            out.push(DrawItem::StraightConnector(StraightConnector {
                image: sprite.image,
                source: sprite.rect,
                from: edge.from,
                to: edge.to,
                tile_length,
                thickness: (size.height * scale).max(MIN_LINE_PX),
                tint: edge.tint,
            }));
        }
        true
    }

    /// The quarters of the orbit art that cover the arc, as upstream draws orbit connectors.
    /// The art of an orbit that is not in the tree constants is missing.
    fn push_orbit(
        &mut self,
        out: &mut Vec<DrawItem>,
        edge: &ConnectorEdge<'a>,
        arc: OrbitArc,
    ) -> bool {
        let Some(orbit) = self.art.orbit_index(arc.radius) else {
            return false;
        };
        let Some((sprite, size)) = self.lookup((edge.art, edge.state, Some(orbit))) else {
            return false;
        };
        let scale = self.camera.scale;
        let outer_radius = size.width * scale;
        if outer_radius <= 0.0 {
            return true;
        }
        let half_band = (size.width - arc.radius).max(MIN_ORBIT_HALF_BAND);
        let inner_radius = ((arc.radius - half_band) * scale).max(0.0);
        let center = self.camera.project(arc.center);
        for (start_angle, end_angle) in arc_segments(center, edge.from, edge.to) {
            out.push(DrawItem::OrbitConnector(OrbitConnector {
                image: sprite.image,
                source: sprite.rect,
                center,
                outer_radius,
                inner_radius,
                rotation: orbit_rotation(start_angle, end_angle),
                start_angle,
                end_angle,
                tint: edge.tint,
            }));
        }
        true
    }
}

/// The shorter arc from `from` to `to` around `center` as one or two clockwise parts of at most
/// a quarter turn, as the orbit art covers a quarter. Each part is its start and end angle.
pub(super) fn arc_segments(
    center: Point,
    from: Point,
    to: Point,
) -> impl Iterator<Item = (f64, f64)> {
    let sweep = arc_sweep(center, from, to);
    let (start, end) = if sweep.counterclockwise {
        (sweep.end, sweep.start)
    } else {
        (sweep.start, sweep.end)
    };
    let delta = end - start;
    let parts = if delta <= 0.0 {
        [None, None]
    } else if delta <= FRAC_PI_2 {
        [Some((start, end)), None]
    } else {
        let middle = start + delta / 2.0;
        [Some((start, middle)), Some((middle, end))]
    };
    parts.into_iter().flatten()
}

/// The clockwise turn that puts the middle of the quarter in the art on the middle of the part
/// from `start` to `end`.
pub(super) fn orbit_rotation(start: f64, end: f64) -> f64 {
    f64::midpoint(start, end) - SPRITE_MID_ANGLE
}
