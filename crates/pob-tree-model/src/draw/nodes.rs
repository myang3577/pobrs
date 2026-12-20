//! The nodes: sprite icons and frames, or plain shapes, with their rings.

mod plain;
mod sprites;
#[cfg(test)]
mod tests;

use pob_core::Game;

use super::{frame::Frame, items::DrawItem, items::Segment, items::Stroke, palette};
use crate::color::Rgba;
use crate::geometry::Point;
use crate::layout::GraphNode;

/// The gap in pixels between a node and its path and hover rings.
const RING_GAP: f64 = 3.0;
/// The line width of the rings around a node.
const RING_WIDTH: f64 = 2.0;

/// Pushes the art behind the allocated masteries and notables. It draws under the edges.
pub(super) fn push_node_effects(out: &mut Vec<DrawItem>, frame: &Frame<'_>) {
    sprites::push_effects(out, frame);
}

/// Pushes one node, unless it is off the view: its sprites, else its plain shape when the art
/// has no sprite of the node or a sheet of it has not loaded.
pub(super) fn push_node(out: &mut Vec<DrawItem>, frame: &Frame<'_>, node: &GraphNode) {
    if let Some(art) = frame.art
        && sprites::push_sprite_node(out, frame, art, node)
    {
        return;
    }
    plain::push_plain_node(out, frame, node);
}

/// Pushes a compare-only node (outside the active graph) in green, with sprites if loaded else
/// a plain green shape.
pub(super) fn push_compare_only_node(
    out: &mut Vec<DrawItem>,
    frame: &Frame<'_>,
    node: &GraphNode,
    color: Rgba,
) {
    if let Some(art) = frame.art
        && sprites::push_compare_only_sprite(out, frame, art, node)
    {
        return;
    }
    plain::push_compare_only_plain(out, frame, node, color);
}

/// Pushes the hover ring around a compare-only node when it is hovered.
pub(super) fn push_compare_only_hover(
    out: &mut Vec<DrawItem>,
    frame: &Frame<'_>,
    node: &GraphNode,
) {
    let center = frame.project(node.position);
    let radius = frame.radii.of(node.kind) * frame.camera.scale + RING_GAP;
    out.push(ring(center, radius, palette::HOVER));
}

/// The `PoE` 2 nodes with the name of the hovered node. Their icons change with the hover.
pub(super) fn hovered_name_nodes(frame: &Frame<'_>) -> Vec<u32> {
    let graph = frame.graph;
    if graph.game() != Game::Poe2 {
        return Vec::new();
    }
    let Some(hovered) = frame.hover.and_then(|id| graph.node(id)) else {
        return Vec::new();
    };
    graph
        .nodes()
        .iter()
        .filter(|node| node.name == hovered.name)
        .map(|node| node.id)
        .collect()
}

/// A ring of `radius` pixels around `center`.
fn ring(center: Point, radius: f64, color: Rgba) -> DrawItem {
    DrawItem::Stroke(Stroke::solid(
        vec![Segment::Circle { center, radius }],
        color,
        RING_WIDTH,
    ))
}

/// Pushes the path ring and the hover ring of node `id`, at `radius` pixels.
fn push_path_and_hover(
    out: &mut Vec<DrawItem>,
    frame: &Frame<'_>,
    id: u32,
    center: Point,
    radius: f64,
) {
    if frame.path.contains(&id) {
        out.push(ring(center, radius, palette::PATH));
    }
    if frame.hover == Some(id) {
        out.push(ring(center, radius, palette::HOVER));
    }
}
