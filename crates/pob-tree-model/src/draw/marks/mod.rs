//! The marks of the build, the search, and the pointer: annotations, spec comparison,
//! refunds, search matches, and the power focus.

mod annotations;
mod power;
mod refund;
#[cfg(test)]
mod tests;

pub(super) use self::annotations::{push_annotations, push_hover_annotations};
pub(super) use self::power::{push_matches, push_power_focus};
pub(super) use self::refund::{push_refund_edges, push_refund_rings, push_spec_compare};
use super::frame::Frame;
use super::items::{DrawItem, Glow, Segment, Stroke};
use crate::color::Rgba;
use crate::geometry::{Point, is_offscreen};

/// The style of the ring strokes of one mark.
#[derive(Debug, Clone, Copy)]
struct RingStyle<'a> {
    color: Rgba,
    width: f64,
    dash: &'a [f64],
    glow: Option<Glow>,
}

impl RingStyle<'_> {
    /// A solid ring style without glow.
    const fn solid(color: Rgba, width: f64) -> Self {
        Self {
            color,
            width,
            dash: &[],
            glow: None,
        }
    }

    /// Pushes a circle of `radius` around `center` in the style.
    fn push(&self, out: &mut Vec<DrawItem>, (center, radius): (Point, f64)) {
        out.push(DrawItem::Stroke(Stroke {
            segments: vec![Segment::Circle { center, radius }],
            color: self.color,
            width: self.width,
            dash: self.dash.to_vec(),
            glow: self.glow,
        }));
    }
}

/// The center and the radius of a ring at `max(min, node radius + gap)` pixels around node
/// `id`, unless the frame does not draw the node or the ring is off the view.
fn ring_around(frame: &Frame<'_>, id: u32, gap: f64, min: f64) -> Option<(Point, f64)> {
    let node = frame.graph.node(id).filter(|_| frame.has_node(id))?;
    let center = frame.project(node.position);
    let radius = (frame.node_radius(node) * frame.camera.scale + gap).max(min);
    (!is_offscreen(center, radius, frame.size)).then_some((center, radius))
}

/// The ring `gap` pixels outside node `id`, as [`Frame::halo`], unless the ring is off the view.
fn halo_of(frame: &Frame<'_>, id: u32, gap: f64) -> Option<(Point, f64)> {
    frame.halo(frame.graph.node(id)?, gap)
}
