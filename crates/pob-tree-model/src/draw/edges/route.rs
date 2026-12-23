//! Which edges draw, which bucket each edge goes to, and the tints of their connector art.

use super::super::frame::Frame;
use super::super::items::Segment;
use crate::art::Tint;
use crate::camera::Camera;
use crate::geometry::{Point, Size, arc_sweep};
use crate::layout::{GraphNode, NodeStyle, OrbitArc, TreeKind};
use crate::overlay::WeaponSet;
use crate::path::locked::is_unlocked_by_unseen_path;

/// Edges stroke up to this wide in pixels, so an edge on the border of the view still shows.
const STROKE_MARGIN: f64 = 3.0;

/// Where an edge draws besides the art of its allocation state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Overlay {
    /// An edge of the previewed path.
    Path,
    /// An allocated edge of a `PoE` 2 weapon set.
    WeaponSet(WeaponSet),
    /// The connector art of the allocation state.
    None,
}

/// Whether the edge draws. Upstream draws no edge when either end has `isHideConnection`
/// (`PassiveTreeView.lua:742`), no edge to a class start, between the main tree and an ascendancy,
/// or between two ascendancies (`PassiveTree.lua`), and no connector to a node whose unlock
/// constraint is unmet.
pub(super) fn is_shown(frame: &Frame<'_>, from: &GraphNode, to: &GraphNode) -> bool {
    !from.hide_connection
        && !to.hide_connection
        && !is_class_start(frame, from)
        && !is_class_start(frame, to)
        && from.ascendancy_name == to.ascendancy_name
        && frame.is_shown(from.id)
        && frame.is_shown(to.id)
}

/// Whether `node` is the start of a class, which only its class art shows. The starts of
/// ascendancies and of Atlas trees draw as nodes, with their edges.
fn is_class_start(frame: &Frame<'_>, node: &GraphNode) -> bool {
    node.kind == NodeStyle::Start
        && node.ascendancy_name.is_none()
        && frame.graph.kind() == TreeKind::Character
}

/// Whether the edge joins the previewed path to the allocated nodes. Other edges of the first
/// path node do not.
pub(super) fn joins_path_start(frame: &Frame<'_>, from: u32, to: u32) -> bool {
    frame.path_start.is_some_and(|start| {
        (from == start && frame.is_allocated(to)) || (to == start && frame.is_allocated(from))
    })
}

/// The overlay of the edge. `joined` tells that an earlier edge joined the path to the
/// allocated nodes: only the first such edge is a part of the path.
pub(super) fn overlay(frame: &Frame<'_>, from: u32, to: u32, joined: bool) -> Overlay {
    let path = &frame.path;
    if (path.contains(&from) && path.contains(&to))
        || (!joined && joins_path_start(frame, from, to))
    {
        return Overlay::Path;
    }
    if frame.is_allocated(from)
        && frame.is_allocated(to)
        && let Some(set) = frame.build.weapon_sets.edge_set(from, to)
    {
        return Overlay::WeaponSet(set);
    }
    Overlay::None
}

/// Whether an edge draws as a plain stroke even with art: an allocated edge that a click on the
/// hovered node refunds, or an edge of a node that differs from the compared spec.
pub(super) fn must_stroke(frame: &Frame<'_>, from: u32, to: u32) -> bool {
    let refund = frame.refund;
    let refunded = frame.is_allocated(from)
        && frame.is_allocated(to)
        && (refund.contains(&from) || refund.contains(&to));
    refunded
        || frame
            .build
            .spec_compare
            .as_ref()
            .is_some_and(|compare| compare.touches(from) || compare.touches(to))
}

/// Whether the edge from `from` to `to` (view pixels) can reach a view of `size`. A straight
/// edge tests the box of its ends. An arc tests the box of its whole orbit circle, because the
/// middle of a large arc can cross the view while both ends are far outside it.
pub(super) fn is_visible(
    camera: Camera,
    size: Size,
    (from, to): (Point, Point),
    arc: Option<OrbitArc>,
) -> bool {
    let (min, max) = match arc {
        Some(arc) => {
            let center = camera.project(arc.center);
            let radius = arc.radius * camera.scale;
            (
                Point::new(center.x - radius, center.y - radius),
                Point::new(center.x + radius, center.y + radius),
            )
        }
        None => (
            Point::new(from.x.min(to.x), from.y.min(to.y)),
            Point::new(from.x.max(to.x), from.y.max(to.y)),
        ),
    };
    max.x >= -STROKE_MARGIN
        && max.y >= -STROKE_MARGIN
        && min.x <= size.width + STROKE_MARGIN
        && min.y <= size.height + STROKE_MARGIN
}

/// The stroke of the edge from `from` to `to` (view pixels): a line, or the shorter arc of its
/// orbit.
pub(super) fn segment(
    camera: Camera,
    (from, to): (Point, Point),
    arc: Option<OrbitArc>,
) -> Segment {
    match arc {
        Some(arc) => {
            let center = camera.project(arc.center);
            let sweep = arc_sweep(center, from, to);
            Segment::Arc {
                center,
                radius: arc.radius * camera.scale,
                start: sweep.start,
                end: sweep.end,
                counterclockwise: sweep.counterclockwise,
            }
        }
        None => Segment::Line { from, to },
    }
}

/// The tints of the connector art, as upstream `renderConnector`: green next to a node that the
/// hovered Unseen Path unlocks, and gray in an ascendancy that is not the build's own.
pub(super) struct Tints<'a> {
    /// The `ascendancy_name` of the nodes of the build's ascendancy (`curAscendClassBaseName`).
    own: Option<&'a str>,
    /// Whether the nodes that the hovered Unseen Path unlocks draw green.
    green: bool,
}

impl<'a> Tints<'a> {
    pub(super) fn new(frame: &Frame<'a>) -> Self {
        let name = frame.build.ascendancy_name.as_deref();
        // The nodes of an ascendancy that replaces another, such as Abyssal Lich, have the name
        // of the other.
        let own = frame
            .graph
            .ascendancies()
            .iter()
            .find(|ascendancy| Some(ascendancy.name.as_str()) == name)
            .map_or(name, |ascendancy| Some(ascendancy.node_name.as_str()));
        Self {
            own,
            green: frame.unseen_path_tint,
        }
    }

    /// The tint of the connector between `from` and `to`. The ends of a drawn edge share their
    /// ascendancy.
    pub(super) fn of(&self, from: &GraphNode, to: &GraphNode) -> Option<Tint> {
        match from.ascendancy_name.as_deref() {
            Some(ascendancy) if Some(ascendancy) == self.own => None,
            Some(_) => Some(Tint::InactiveGray),
            None if self.green
                && (is_unlocked_by_unseen_path(from) || is_unlocked_by_unseen_path(to)) =>
            {
                Some(Tint::BrightGreen)
            }
            None => None,
        }
    }
}
