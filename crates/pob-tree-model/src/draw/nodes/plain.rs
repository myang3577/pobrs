//! The nodes as plain shapes, without art. The shapes use fills only, so that a tree of
//! thousands of nodes stays cheap to draw.

use std::f64::consts::{FRAC_PI_2, TAU};

use super::{RING_GAP, push_path_and_hover};
use crate::color::Rgba;
use crate::draw::frame::{Frame, MIN_DRAW_RADIUS};
use crate::draw::items::{DrawItem, Fill, Shape};
use crate::draw::palette;
use crate::geometry::{Point, is_offscreen};
use crate::layout::{GraphNode, NodeStyle};
use crate::radii::NodeRadii;

/// An allocated node, or a node on the path, draws this much larger.
const ALLOCATED_GROWTH: f64 = 1.2;
/// Below this radius in pixels a frame is not visible, so the node draws as a plain disc.
const MIN_FRAME_RADIUS: f64 = 4.0;

/// The colors of a plain node.
#[derive(Debug, Clone, Copy)]
struct PlainNodeColors {
    /// The disc and the inner parts.
    fill: Rgba,
    /// The frame around the disc.
    frame: Rgba,
}

/// A part of a plain node shape, by the color that it takes.
#[derive(Debug, Clone, Copy)]
enum Paint {
    Fill,
    Frame,
    /// The view background, which shows the gaps between the rings.
    Gap,
}

impl PlainNodeColors {
    const fn color(self, paint: Paint) -> Rgba {
        match paint {
            Paint::Fill => self.fill,
            Paint::Frame => self.frame,
            Paint::Gap => palette::BACKGROUND,
        }
    }
}

/// A notable: an outer frame ring, a gap, and the inner disc.
const NOTABLE_DISCS: [(f64, Paint); 3] =
    [(1.0, Paint::Frame), (0.78, Paint::Gap), (0.62, Paint::Fill)];
/// A socket: an open ring with a small jewel dot.
const SOCKET_DISCS: [(f64, Paint); 3] =
    [(1.0, Paint::Frame), (0.68, Paint::Gap), (0.32, Paint::Fill)];
/// A start: two rings around a center dot.
const START_DISCS: [(f64, Paint); 5] = [
    (1.0, Paint::Frame),
    (0.82, Paint::Gap),
    (0.66, Paint::Fill),
    (0.4, Paint::Gap),
    (0.22, Paint::Frame),
];
/// The vertex radii of the four-point star of a mastery: long and short in turn.
const STAR_SHARES: [f64; 8] = [0.9, 0.3, 0.9, 0.3, 0.9, 0.3, 0.9, 0.3];

fn plain_node_geom(frame: &Frame<'_>, node: &GraphNode) -> Option<(Point, f64)> {
    let center = frame.project(node.position);
    let radius = (NodeRadii::PLAIN.of(node.kind) * frame.camera.scale).max(MIN_DRAW_RADIUS);
    (!is_offscreen(center, radius, frame.size)).then_some((center, radius))
}

/// Pushes the plain shape of the node and its path and hover rings, unless it is off the view.
pub(super) fn push_plain_node(out: &mut Vec<DrawItem>, frame: &Frame<'_>, node: &GraphNode) {
    let Some((center, radius)) = plain_node_geom(frame, node) else {
        return;
    };
    let on_path = frame.path.contains(&node.id);
    let allocated = frame.is_allocated(node.id);
    let drawn = if on_path || allocated {
        radius * ALLOCATED_GROWTH
    } else {
        radius
    };
    let colors = node_colors(frame, node, on_path, allocated);
    push_shape(out, node.kind, center, drawn, colors);
    push_path_and_hover(out, frame, node.id, center, radius + RING_GAP);
}

/// Pushes a plain green shape for a compare-only node outside the active graph.
pub(super) fn push_compare_only_plain(
    out: &mut Vec<DrawItem>,
    frame: &Frame<'_>,
    node: &GraphNode,
    color: Rgba,
) {
    let Some((center, radius)) = plain_node_geom(frame, node) else {
        return;
    };
    let colors = PlainNodeColors {
        fill: color,
        frame: color,
    };
    push_shape(out, node.kind, center, radius * ALLOCATED_GROWTH, colors);
}

fn node_colors(
    frame: &Frame<'_>,
    node: &GraphNode,
    on_path: bool,
    allocated: bool,
) -> PlainNodeColors {
    if let Some(color) = frame.build.power_color(node) {
        return PlainNodeColors {
            fill: color,
            frame: color,
        };
    }
    if on_path {
        return PlainNodeColors {
            fill: palette::PATH,
            frame: palette::PATH,
        };
    }
    if !allocated {
        return PlainNodeColors {
            fill: palette::kind_color(node.kind),
            frame: palette::frame_color(node.kind),
        };
    }
    match frame.build.weapon_sets.set_of(node.id) {
        Some(set) => PlainNodeColors {
            fill: set.node_color(),
            frame: set.edge_color(),
        },
        None => PlainNodeColors {
            fill: palette::ALLOCATED_NODE,
            frame: palette::ALLOCATED_EDGE,
        },
    }
}

/// Pushes the shape of `kind` at `radius` pixels. Small nodes draw as plain discs.
fn push_shape(
    out: &mut Vec<DrawItem>,
    kind: NodeStyle,
    center: Point,
    radius: f64,
    colors: PlainNodeColors,
) {
    let disc = |share: f64, paint: Paint| {
        fill(
            Shape::Circle {
                center,
                radius: radius * share,
            },
            colors.color(paint),
        )
    };
    let discs = |out: &mut Vec<DrawItem>, layers: &[(f64, Paint)]| {
        out.extend(layers.iter().map(|&(share, paint)| disc(share, paint)));
    };
    if radius < MIN_FRAME_RADIUS {
        out.push(disc(1.0, Paint::Fill));
        return;
    }
    match kind {
        NodeStyle::Normal => out.push(disc(1.0, Paint::Fill)),
        NodeStyle::Notable => discs(out, &NOTABLE_DISCS),
        NodeStyle::Socket => discs(out, &SOCKET_DISCS),
        NodeStyle::Start => discs(out, &START_DISCS),
        // A large diamond frame around a disc.
        NodeStyle::Keystone => {
            out.push(fill(polygon(center, &[radius * 1.3; 4]), colors.frame));
            out.push(fill(
                polygon(center, &[radius * 1.05; 4]),
                palette::BACKGROUND,
            ));
            out.push(disc(0.7, Paint::Fill));
        }
        // A disc with a four-point star emblem in the center.
        NodeStyle::Mastery => {
            out.push(disc(1.0, Paint::Fill));
            let star = STAR_SHARES.map(|share| radius * share);
            out.push(fill(polygon(center, &star), colors.frame));
        }
    }
}

fn fill(shape: Shape, color: Rgba) -> DrawItem {
    DrawItem::Fill(Fill { shape, color })
}

/// A closed polygon. Vertex `i` of `radii` is at `i / radii.len()` of a turn, from the top.
fn polygon(center: Point, radii: &[f64]) -> Shape {
    let count = f64::from(u32::try_from(radii.len()).unwrap_or(u32::MAX));
    let points = (0_u32..)
        .zip(radii)
        .map(|(index, radius)| {
            let angle = -FRAC_PI_2 + f64::from(index) * TAU / count;
            Point::new(
                center.x + angle.cos() * radius,
                center.y + angle.sin() * radius,
            )
        })
        .collect();
    Shape::Polygon(points)
}
