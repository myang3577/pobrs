//! The draw list: what a renderer paints for a scene, in order, culled to the view.

mod background;
mod edges;
mod frame;
mod items;
mod marks;
mod nodes;
mod palette;
mod rings;
#[cfg(test)]
mod test_items;
#[cfg(test)]
mod tests;

use rustc_hash::FxHashSet;

pub use self::background::{FlavourText, flavour_texts};
pub use self::frame::BasePointer;
use self::frame::Frame;
pub use self::items::{
    DrawItem, Fill, Glow, OrbitConnector, Segment, Shape, SpriteDraw, StraightConnector, Stroke,
    TileFill,
};
pub use self::rings::{RING_FRAME_MS, has_turning_rings};
use crate::scene::TreeScene;

/// The items that draw a scene, in painting order.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DrawList {
    /// The items. Each paints over the ones before it.
    pub items: Vec<DrawItem>,
}

impl DrawList {
    /// The whole tree: the art, the edges, the nodes, the marks of the build, the jewel rings,
    /// and the marks of the pointer, the search, and the power report.
    #[must_use]
    pub fn tree(scene: &TreeScene<'_>) -> Self {
        let frame = Frame::new(scene, true);
        let mut list = Self::default();
        list.push_body(&frame);
        list.push_top(&frame);
        list
    }

    /// The base layer: the tree without the jewel rings, which turn, and without the hover,
    /// the path, the refund, the search, and the power focus. It changes only with the tree,
    /// the build, the camera, the loaded art, and the [`BasePointer`] of the scene, so a
    /// renderer can keep it across hovers that keep the same [`BasePointer`].
    #[must_use]
    pub fn base(scene: &TreeScene<'_>) -> Self {
        let mut list = Self::default();
        list.push_body(&Frame::new(scene, false));
        list
    }

    /// The layer above [`Self::base`]: the edges of the previewed path and of the refund, the
    /// nodes that the pointer changes, the jewel rings, and the marks of the pointer, the search,
    /// and the power focus. A hover or a turn of the rings draws only this layer again.
    #[must_use]
    pub fn overlay(scene: &TreeScene<'_>) -> Self {
        let frame = Frame::new(scene, true);
        let center = frame.center();
        let mut list = Self::default();
        list.push_interactive(&frame);
        if let Some(center) = &center {
            list.push_interactive(center);
        }
        if let Some(hover_id) = frame.hover
            && !frame.graph.contains(hover_id)
            && let Some(node) = frame
                .build
                .spec_compare
                .as_ref()
                .and_then(|compare| compare.compare_only_node(hover_id))
        {
            nodes::push_compare_only_hover(&mut list.items, &frame, node);
        }
        rings::push_jewel_layer(&mut list.items, &frame);
        for frame in std::iter::once(&frame).chain(&center) {
            marks::push_hover_annotations(&mut list.items, frame);
            list.push_marks(frame);
        }
        list
    }

    /// The edges of the previewed path and of the refund, and the nodes that the pointer changes.
    fn push_interactive(&mut self, frame: &Frame<'_>) {
        let out = &mut self.items;
        let mut ends = edges::push_path_edges(out, frame);
        ends.extend(marks::push_refund_edges(out, frame));
        for id in interactive_nodes(frame, &ends) {
            if let Some(node) = frame.graph.node(id) {
                nodes::push_node(out, frame, node);
            }
        }
    }

    /// The background art, the edges, the nodes, and the marks of the build.
    fn push_body(&mut self, frame: &Frame<'_>) {
        self.items.push(DrawItem::Clear(palette::BACKGROUND));
        background::push_background(&mut self.items, frame);
        self.push_nodes(frame);
        if let Some(center) = frame.center() {
            self.push_nodes(&center);
        }
    }

    /// The edges, the nodes, and the marks of the build on them.
    fn push_nodes(&mut self, frame: &Frame<'_>) {
        let out = &mut self.items;
        nodes::push_node_effects(out, frame);
        edges::push_edges(out, frame);
        edges::push_class_start_path(out, frame);
        marks::push_refund_edges(out, frame);
        for node in frame.graph.nodes() {
            if frame.is_shown(node.id) {
                nodes::push_node(out, frame, node);
            }
        }
        marks::push_annotations(out, frame);
        marks::push_spec_compare(out, frame);
    }

    /// The jewel rings and the marks above them.
    fn push_top(&mut self, frame: &Frame<'_>) {
        rings::push_jewel_layer(&mut self.items, frame);
        self.push_marks(frame);
        if let Some(center) = frame.center() {
            self.push_marks(&center);
        }
    }

    /// The refund rings, the search matches, and the power focus.
    fn push_marks(&mut self, frame: &Frame<'_>) {
        let out = &mut self.items;
        marks::push_refund_rings(out, frame);
        marks::push_matches(out, frame);
        marks::push_power_focus(out, frame);
    }
}

/// The nodes that the overlay draws again: the path, the ends of its edges and of the refund
/// edges, the hover, and the nodes whose icons the hover changes. Locked nodes stay hidden.
fn interactive_nodes(frame: &Frame<'_>, ends: &FxHashSet<u32>) -> Vec<u32> {
    let mut ids: Vec<u32> = frame.path.iter().chain(ends).copied().collect();
    ids.extend(nodes::hovered_name_nodes(frame));
    ids.extend(frame.hover);
    let mut seen = FxHashSet::default();
    ids.retain(|&id| frame.is_shown(id) && seen.insert(id));
    ids
}
