//! Helpers of the tests of the passes: run a pass on a scene and pick items of one kind.

use pob_core::Game;

use crate::camera::Camera;
use crate::color::Rgba;
use crate::draw::frame::Frame;
use crate::draw::items::{DrawItem, Segment, SpriteDraw, Stroke};
use crate::geometry::Point;
use crate::layout::{NodeStyle, TreeGraph};
use crate::scene::TreeScene;
use crate::test_support::{graph, node};

/// The camera with `scale` and the tree origin at `offset`.
pub(in crate::draw) fn camera(scale: f64, (x, y): (f64, f64)) -> Camera {
    Camera {
        scale,
        offset: Point::new(x, y),
    }
}

/// `PoE` 1 nodes 1, 2 (of kind `middle`), and 3 at X 0, 100, and 200, with `edges`. Node 3 is
/// locked: it unlocks with node 99, which no build allocates.
pub(in crate::draw) fn line_with_locked_end(middle: NodeStyle, edges: &[(u32, u32)]) -> TreeGraph {
    let mut locked = node(3, NodeStyle::Normal, 200.0, 0.0);
    locked.unlock_nodes = vec![99];
    let nodes = vec![
        node(1, NodeStyle::Normal, 0.0, 0.0),
        node(2, middle, 100.0, 0.0),
        locked,
    ];
    graph(Game::Poe1, nodes, edges)
}

/// `PoE` 1 nodes 1, 2, and 3 in a row, and socket 4 below node 1.
pub(in crate::draw) fn row() -> TreeGraph {
    let nodes = vec![
        node(1, NodeStyle::Normal, 0.0, 0.0),
        node(2, NodeStyle::Normal, 100.0, 0.0),
        node(3, NodeStyle::Normal, 200.0, 0.0),
        node(4, NodeStyle::Socket, 0.0, 100.0),
    ];
    graph(Game::Poe1, nodes, &[(1, 2), (2, 3), (1, 4)])
}

/// The items that `pass` pushes for `scene`, with the marks of the pointer.
pub(in crate::draw) fn run(
    scene: &TreeScene<'_>,
    pass: impl Fn(&mut Vec<DrawItem>, &Frame<'_>),
) -> Vec<DrawItem> {
    let mut items = Vec::new();
    pass(&mut items, &Frame::new(scene, true));
    items
}

/// The strokes of `items`.
pub(in crate::draw) fn strokes(items: &[DrawItem]) -> Vec<&Stroke> {
    items
        .iter()
        .filter_map(|item| match item {
            DrawItem::Stroke(stroke) => Some(stroke),
            _ => None,
        })
        .collect()
}

/// The sprites of `items`.
pub(in crate::draw) fn sprites(items: &[DrawItem]) -> Vec<&SpriteDraw> {
    items
        .iter()
        .filter_map(|item| match item {
            DrawItem::Sprite(sprite) => Some(sprite),
            _ => None,
        })
        .collect()
}

/// The center X and the radius of each circle that `items` stroke in `color`.
pub(in crate::draw) fn circles_in(items: &[DrawItem], color: Rgba) -> Vec<(f64, f64)> {
    strokes(items)
        .into_iter()
        .filter(|stroke| stroke.color == color)
        .flat_map(|stroke| &stroke.segments)
        .filter_map(|segment| match *segment {
            Segment::Circle { center, radius } => Some((center.x, radius)),
            _ => None,
        })
        .collect()
}
