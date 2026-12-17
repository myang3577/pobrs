//! The jewel radius rings: the art of socketed jewels and the radius preview of a hovered socket.

#[cfg(test)]
mod tests;

use super::frame::Frame;
use super::items::{DrawItem, Fill, Segment, Shape, Stroke};
use crate::color::Rgba;
use crate::geometry::{Point, is_offscreen};
use crate::overlay::{JewelRing, jewel_rings};
use crate::scene::TreeScene;

/// The ring art turns about 1.2 degrees a second, so a redraw each 100 milliseconds looks smooth.
pub const RING_FRAME_MS: f64 = 100.0;

/// The line width of a plain ring.
const PLAIN_RING_WIDTH: f64 = 1.5;
/// The edge and the fill of a plain ring of the radius preview.
const PREVIEW_STROKE: Rgba = Rgba::from_rgba8(255, 255, 255, 0.85);
const PREVIEW_FILL: Rgba = Rgba::from_rgba8(255, 255, 255, 0.07);
/// The edge and the fill of a plain ring of a socketed jewel.
const SOCKETED_STROKE: Rgba = Rgba::from_rgba8(232, 184, 74, 0.75);
const SOCKETED_FILL: Rgba = Rgba::from_rgba8(232, 184, 74, 0.05);

/// Whether the scene shows turning ring art of a socketed jewel. The view then redraws each
/// [`RING_FRAME_MS`] while it shows and the user allows motion.
#[must_use]
pub fn has_turning_rings(scene: &TreeScene<'_>) -> bool {
    let graph = scene.graph;
    let Some(art) = scene.art.filter(|art| art.game() == graph.game()) else {
        return false;
    };
    let build = scene.build;
    build.jewel_radii.iter().any(|&(id, radius)| {
        let visible = graph.node(id).is_some_and(|node| {
            let center = scene.camera.project(node.position);
            !is_offscreen(center, radius.outer * scene.camera.scale, scene.size)
        });
        visible && art.has_turning_ring(build.socket_jewels.get(&id).map(String::as_str))
    })
}

/// Pushes the radius preview of the hovered socket and the rings of the socketed jewels, above
/// the nodes, as upstream draws them after the nodes. The rings draw as upstream art. The rings
/// without art that is ready, and all rings without art, draw as plain rings after them.
pub(super) fn push_jewel_layer(out: &mut Vec<DrawItem>, frame: &Frame<'_>) {
    let scale = frame.camera.scale;
    let mut plain = Vec::new();
    for ring in jewel_rings(frame.graph, frame.build, frame.hover) {
        let Some(node) = frame.graph.node(ring.node_id) else {
            continue;
        };
        let center = frame.project(node.position);
        let (inner, outer) = (ring.inner * scale, ring.outer * scale);
        if outer <= 0.0 || is_offscreen(center, outer, frame.size) {
            continue;
        }
        let drawn = frame.art.is_some_and(|art| {
            if ring.hovered {
                art.push_preview_ring_art(out, center, outer, ring.color)
            } else {
                let text = frame.build.socket_jewels.get(&ring.node_id);
                let text = text.map(String::as_str);
                art.push_socket_ring_art(out, text, center, (inner, outer), frame.ring_clock)
            }
        });
        if !drawn {
            plain.push((ring, center));
        }
    }
    for (ring, center) in plain {
        push_plain_ring(out, &ring, center, scale);
    }
}

/// Fills the ring between its radii and strokes its edges.
fn push_plain_ring(out: &mut Vec<DrawItem>, ring: &JewelRing, center: Point, scale: f64) {
    let (inner, outer) = (ring.inner * scale, ring.outer * scale);
    let (stroke, fill) = if ring.hovered {
        (PREVIEW_STROKE, PREVIEW_FILL)
    } else {
        (SOCKETED_STROKE, SOCKETED_FILL)
    };
    let (shape, segments) = if inner > 0.0 {
        let shape = Shape::Annulus {
            center,
            inner,
            outer,
        };
        let edges = vec![
            Segment::Circle {
                center,
                radius: outer,
            },
            Segment::Circle {
                center,
                radius: inner,
            },
        ];
        (shape, edges)
    } else {
        let shape = Shape::Circle {
            center,
            radius: outer,
        };
        let edge = Segment::Circle {
            center,
            radius: outer,
        };
        (shape, vec![edge])
    };
    out.push(DrawItem::Fill(Fill { shape, color: fill }));
    out.push(DrawItem::Stroke(Stroke::solid(
        segments,
        stroke,
        PLAIN_RING_WIDTH,
    )));
}
