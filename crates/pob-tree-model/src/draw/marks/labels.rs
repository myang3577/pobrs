//! The names of the ascendancies, under the nodes.

use crate::color::Rgba;
use crate::draw::frame::Frame;
use crate::draw::items::{DrawItem, TextLabel};
use crate::overlay::ascendancy_labels;

const LABEL_COLOR: Rgba = Rgba::from_rgba8(200, 205, 214, 0.35);
/// The font size in tree units, so that the name scales with the ascendancy.
const LABEL_TREE_SIZE: f64 = 90.0;
/// Below this pixel size the name is unreadable, so it does not draw.
const MIN_LABEL_PX: f64 = 9.0;
const MAX_LABEL_PX: f64 = 28.0;
const LABEL_WEIGHT: u16 = 600;

/// Pushes the names of the ascendancies at the centroids of their nodes. A name whose center
/// is off the view does not draw.
pub(in crate::draw) fn push_ascendancy_labels(out: &mut Vec<DrawItem>, frame: &Frame<'_>) {
    let size = (LABEL_TREE_SIZE * frame.camera.scale).min(MAX_LABEL_PX);
    if size < MIN_LABEL_PX {
        return;
    }
    let view = frame.size;
    for label in ascendancy_labels(frame.graph, &frame.active_ascendancies()) {
        let center = frame.project(label.position);
        let inside =
            (0.0..=view.width).contains(&center.x) && (0.0..=view.height).contains(&center.y);
        if inside {
            out.push(DrawItem::Text(TextLabel {
                text: label.name.to_owned(),
                center,
                size,
                weight: LABEL_WEIGHT,
                color: LABEL_COLOR,
            }));
        }
    }
}
