//! The refund marks of the hovered node and the rings of the spec comparison.

use rustc_hash::FxHashSet;

use super::{RingStyle, halo_of, ring_around};
use crate::color::Rgba;
use crate::draw::frame::Frame;
use crate::draw::items::{DrawItem, Segment, Stroke};
use crate::draw::nodes::push_compare_only_node;
use crate::geometry::arc_sweep;
use crate::layout::Edge;
use crate::overlay::SpecCompare;
use crate::scene::NodeSet;

const REFUND: Rgba = Rgba::rgb(0xff, 0x4d, 0x4f);
const REFUND_EDGE_WIDTH: f64 = 3.0;
const REFUND_RING_GAP: f64 = 4.0;
const REFUND_RING_WIDTH: f64 = 2.5;

const COMPARE_RING_GAP: f64 = 6.0;
const COMPARE_MIN_RADIUS: f64 = 8.0;
const COMPARE_RING_WIDTH: f64 = 2.5;
/// Green dashes mark the nodes that only the compared spec allocates.
const COMPARE_ADDED: (Rgba, &[f64]) = (Rgba::rgb(0x3f, 0xd0, 0x7a), &[5.0, 3.0]);
/// Orange marks the nodes that only the active spec allocates.
const COMPARE_REMOVED: (Rgba, &[f64]) = (Rgba::rgb(0xf9, 0x73, 0x16), &[]);
/// Blue dots mark the nodes in another weapon set.
const COMPARE_MOVED: (Rgba, &[f64]) = (Rgba::rgb(0x4f, 0x8d, 0xff), &[2.0, 3.0]);
/// Upstream draws a node blue when both specs allocate it with another mastery effect or jewel.
const COMPARE_CHANGED: (Rgba, &[f64]) = (Rgba::rgb(0x2f, 0x6b, 0xff), &[]);

/// The segment that draws `edge` in view pixels: along its orbit arc, else straight.
fn edge_segment(frame: &Frame<'_>, edge: &Edge) -> Option<Segment> {
    let (graph, scale) = (frame.graph, frame.camera.scale);
    let (from, to) = (graph.node(edge.from)?, graph.node(edge.to)?);
    // Upstream leaves the ascendancies apart from the main tree and from each other.
    if from.ascendancy_name != to.ascendancy_name {
        return None;
    }
    let (start, end) = (frame.project(from.position), frame.project(to.position));
    Some(match edge.arc {
        Some(arc) => {
            let center = frame.project(arc.center);
            let sweep = arc_sweep(center, start, end);
            Segment::Arc {
                center,
                radius: arc.radius * scale,
                start: sweep.start,
                end: sweep.end,
                counterclockwise: sweep.counterclockwise,
            }
        }
        None => Segment::Line {
            from: start,
            to: end,
        },
    })
}

/// The allocated edges of the refunded nodes, in graph order, and the nodes at their ends. Edges
/// of locked nodes, which do not show, are left out.
fn refund_edges(frame: &Frame<'_>, refund: &NodeSet) -> (Vec<Segment>, FxHashSet<u32>) {
    let graph = frame.graph;
    let mut positions: Vec<usize> = refund
        .iter()
        .flat_map(|&id| graph.edges_of(id).iter().copied())
        .collect();
    positions.sort_unstable();
    positions.dedup();
    let marked = |id: u32| frame.is_allocated(id) && frame.is_shown(id);
    let mut ends = FxHashSet::default();
    let segments = positions
        .into_iter()
        .filter_map(|position| graph.edges().get(position))
        .filter(|edge| marked(edge.from) && marked(edge.to))
        .filter_map(|edge| {
            let segment = edge_segment(frame, edge)?;
            ends.extend([edge.from, edge.to]);
            Some(segment)
        })
        .collect();
    (segments, ends)
}

/// Pushes the edges of the allocated nodes that a click on the hovered node would refund, and
/// returns the nodes at their ends. They go below the nodes, as upstream colors these
/// connectors red, so a renderer draws the end nodes over them.
pub(in crate::draw) fn push_refund_edges(
    out: &mut Vec<DrawItem>,
    frame: &Frame<'_>,
) -> FxHashSet<u32> {
    let (edges, ends) = refund_edges(frame, frame.refund);
    if !edges.is_empty() {
        out.push(DrawItem::Stroke(Stroke::solid(
            edges,
            REFUND,
            REFUND_EDGE_WIDTH,
        )));
    }
    ends
}

/// Pushes the rings of the allocated nodes that a click on the hovered node would refund.
pub(in crate::draw) fn push_refund_rings(out: &mut Vec<DrawItem>, frame: &Frame<'_>) {
    let style = RingStyle::solid(REFUND, REFUND_RING_WIDTH);
    for &id in frame.refund {
        if !frame.is_shown(id) {
            continue;
        }
        if let Some(halo) = halo_of(frame, id, REFUND_RING_GAP) {
            style.push(out, halo);
        }
    }
}

/// Pushes the edges, nodes, and rings of the nodes that only the tree of a compared spec has.
fn push_compare_only(out: &mut Vec<DrawItem>, frame: &Frame<'_>, compare: &SpecCompare) {
    if !compare.compare_only_edges.is_empty() {
        let node_pos = |id: u32| {
            frame
                .graph
                .node(id)
                .or_else(|| compare.compare_only_node(id))
                .map(|node| frame.project(node.position))
        };
        let segments: Vec<Segment> = compare
            .compare_only_edges
            .iter()
            .filter_map(|&(from, to)| {
                Some(Segment::Line {
                    from: node_pos(from)?,
                    to: node_pos(to)?,
                })
            })
            .collect();
        if !segments.is_empty() {
            out.push(DrawItem::Stroke(Stroke::solid(
                segments,
                COMPARE_ADDED.0,
                COMPARE_RING_WIDTH,
            )));
        }
    }
    if !compare.compare_only_nodes.is_empty() {
        let style = RingStyle {
            dash: COMPARE_ADDED.1,
            ..RingStyle::solid(COMPARE_ADDED.0, COMPARE_RING_WIDTH)
        };
        for node in &compare.compare_only_nodes {
            push_compare_only_node(out, frame, node, COMPARE_ADDED.0);
            let center = frame.project(node.position);
            let radius = (frame.radii.of(node.kind) * frame.camera.scale + COMPARE_RING_GAP)
                .max(COMPARE_MIN_RADIUS);
            style.push(out, (center, radius));
        }
    }
}

/// Pushes the edges, nodes, and rings of the nodes that differ from a compared spec:
/// compare-only subgraph edges and nodes first, then added, removed, moved, and changed rings.
pub(in crate::draw) fn push_spec_compare(out: &mut Vec<DrawItem>, frame: &Frame<'_>) {
    let Some(compare) = &frame.build.spec_compare else {
        return;
    };
    if frame.only.is_none() {
        push_compare_only(out, frame, compare);
    }
    let groups = [
        (&compare.added, COMPARE_ADDED),
        (&compare.removed, COMPARE_REMOVED),
        (&compare.moved, COMPARE_MOVED),
        (&compare.changed, COMPARE_CHANGED),
    ];
    for (ids, (color, dash)) in groups {
        let style = RingStyle {
            dash,
            ..RingStyle::solid(color, COMPARE_RING_WIDTH)
        };
        for &id in ids {
            if let Some(ring) = ring_around(frame, id, COMPARE_RING_GAP, COMPARE_MIN_RADIUS) {
                style.push(out, ring);
            }
        }
    }
}

#[cfg(test)]
mod tests;
