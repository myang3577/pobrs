//! Tests of the node draw items: sprites, plain shapes, and rings.

mod plain;
mod sprites;

use pob_core::Game;

use super::{push_node, push_node_effects};
use crate::art::TreeArt;
use crate::camera::Camera;
use crate::draw::frame::Frame;
use crate::draw::items::{DrawItem, Fill, SpriteDraw};
use crate::draw::test_items::strokes;
use crate::geometry::Point;
use crate::layout::{GraphNode, NodeStyle, TreeGraph};
use crate::scene::{BuildMarks, PointerMarks};
use crate::test_support;

/// The view center: the projection of the tree origin.
const CENTER: Point = Point::new(400.0, 300.0);

/// A drawing of the nodes of a graph, with the tree origin at the view center.
struct Drawing {
    graph: TreeGraph,
    art: Option<TreeArt>,
    build: BuildMarks,
    pointer: PointerMarks,
    scale: f64,
}

impl Drawing {
    /// A drawing of `nodes` at scale 0.5, with nothing allocated.
    fn new(game: Game, nodes: Vec<GraphNode>, art: Option<TreeArt>) -> Self {
        Self {
            graph: test_support::graph(game, nodes, &[]),
            art,
            build: BuildMarks::default(),
            pointer: PointerMarks::default(),
            scale: 0.5,
        }
    }

    /// The drawing with the nodes `ids` allocated.
    fn allocated(mut self, ids: &[u32]) -> Self {
        self.build.allocated = ids.iter().copied().collect();
        self
    }

    /// The node effects, then each node that shows, as the base layer draws them.
    fn items(&self) -> Vec<DrawItem> {
        let mut scene =
            test_support::scene(&self.graph, self.art.as_ref(), &self.build, &self.pointer);
        scene.camera = Camera {
            scale: self.scale,
            offset: CENTER,
        };
        let frame = Frame::new(&scene, true);
        let mut out = Vec::new();
        push_node_effects(&mut out, &frame);
        for node in self.graph.nodes() {
            if frame.is_shown(node.id) {
                push_node(&mut out, &frame, node);
            }
        }
        out
    }

    /// The sheet paths of the sprites of `items`, in order.
    fn sheets<'a>(&'a self, items: &[DrawItem]) -> Vec<&'a str> {
        sprites(items)
            .iter()
            .filter_map(|draw| self.art.as_ref()?.image_path(draw.image))
            .collect()
    }
}

/// A node of `kind` at the tree origin, with `icon`.
fn icon_node(id: u32, kind: NodeStyle, icon: &str) -> GraphNode {
    let mut node = test_support::node(id, kind, 0.0, 0.0);
    node.icon = Some(icon.to_owned());
    node
}

fn sprites(items: &[DrawItem]) -> Vec<&SpriteDraw> {
    items
        .iter()
        .filter_map(|item| match item {
            DrawItem::Sprite(draw) => Some(draw),
            _ => None,
        })
        .collect()
}

fn fills(items: &[DrawItem]) -> Vec<&Fill> {
    items
        .iter()
        .filter_map(|item| match item {
            DrawItem::Fill(fill) => Some(fill),
            _ => None,
        })
        .collect()
}

/// Whether `left` and `right` differ by less than a millionth.
fn close(left: f64, right: f64) -> bool {
    (left - right).abs() < 1e-6
}
