//! The state of one drawing, derived once from the scene.

use crate::art::TreeArt;
use crate::camera::Camera;
use crate::geometry::{Point, Size, is_offscreen};
use crate::layout::{GraphNode, TreeGraph};
use crate::overlay::CenterAscendancy;
use crate::path::locked::{is_unseen_path_hover, is_unseen_path_tint, locked_nodes};
use crate::radii::NodeRadii;
use crate::scene::{BuildMarks, NodeSet, TreeScene};

/// The smallest radius in pixels of a node, a ring, or a halo.
pub(crate) const MIN_DRAW_RADIUS: f64 = 1.5;

/// The marks of the pointer that the base layer reads. A renderer that keeps the base layer
/// across hovers draws it again when this changes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct BasePointer {
    /// The pointer is on the unallocated Unseen Path, which shows the nodes that it unlocks.
    pub unseen_path_hover: bool,
    /// The pointer is on the unallocated Unseen Path and a path reaches it, which draws green
    /// the nodes and connectors that it unlocks.
    pub unseen_path_tint: bool,
}

impl BasePointer {
    /// The marks of the pointer of `scene` that the base layer reads.
    #[must_use]
    pub fn of(scene: &TreeScene<'_>) -> Self {
        let marks = scene.pointer;
        let unseen_path_hover = is_unseen_path_hover(marks.hover, &scene.build.allocated);
        Self {
            unseen_path_hover,
            unseen_path_tint: is_unseen_path_tint(unseen_path_hover, &marks.path, marks.tracing),
        }
    }
}

/// What the passes of one drawing read: the scene and the state derived from it.
#[derive(Clone)]
pub(crate) struct Frame<'a> {
    pub(crate) graph: &'a TreeGraph,
    /// The art. `None` draws plain shapes.
    pub(crate) art: Option<&'a TreeArt>,
    pub(crate) camera: Camera,
    pub(crate) size: Size,
    pub(crate) build: &'a BuildMarks,
    pub(crate) hover: Option<u32>,
    /// The unallocated nodes of the previewed path.
    pub(crate) path: NodeSet,
    /// The first node of the path. It is next to an allocated node.
    pub(crate) path_start: Option<u32>,
    /// Allocated nodes that a click on the hovered node would refund.
    pub(crate) refund: &'a NodeSet,
    /// The nodes whose unlock constraint is unmet.
    pub(crate) locked: NodeSet,
    /// The pointer is on the unallocated Unseen Path, which shows the nodes that it unlocks.
    pub(crate) unseen_path_hover: bool,
    /// The pointer is on the unallocated Unseen Path and a path reaches it.
    pub(crate) unseen_path_tint: bool,
    /// The ring radii of each node kind: larger for sprites.
    pub(crate) radii: NodeRadii,
    /// The time in milliseconds that turns the ring art.
    pub(crate) ring_clock: f64,
    /// Whether the search matches and the power focus draw.
    pub(crate) marks: bool,
    /// The only nodes that draw. `None` draws all nodes.
    pub(crate) only: Option<NodeSet>,
}

impl<'a> Frame<'a> {
    /// The frame of `scene`. `pointer` false leaves out the hover, the path, the refund, the
    /// search, and the power focus, as the base layer does. The nodes that the hovered Unseen
    /// Path shows stay, as they are part of the base layer.
    pub(crate) fn new(scene: &TreeScene<'a>, pointer: bool) -> Self {
        static NO_NODES: std::sync::LazyLock<NodeSet> = std::sync::LazyLock::new(NodeSet::default);
        let build = scene.build;
        let marks = scene.pointer;
        let hover = marks.hover.filter(|_| pointer);
        let path: &[u32] = if pointer { &marks.path } else { &[] };
        let base = BasePointer::of(scene);
        let graph = scene.graph;
        let art = scene
            .art
            .filter(|art| art.game() == graph.game() && art.kind() == graph.kind());
        Self {
            graph: scene.graph,
            art,
            camera: scene.camera,
            size: scene.size,
            build,
            hover,
            path: path.iter().copied().collect(),
            path_start: path.first().copied(),
            refund: if pointer { &marks.refund } else { &NO_NODES },
            locked: locked_nodes(scene.graph, &build.allocated, base.unseen_path_hover),
            unseen_path_hover: base.unseen_path_hover,
            unseen_path_tint: base.unseen_path_tint,
            radii: art.map_or(NodeRadii::PLAIN, |art| {
                NodeRadii::sprites(art.game(), art.kind())
            }),
            ring_clock: scene.ring_clock,
            marks: pointer,
            only: None,
        }
    }

    /// The frame that draws the nodes of the ascendancy of the build in the center of the tree.
    pub(crate) fn center(&self) -> Option<Self> {
        let center = CenterAscendancy::of(self.graph, self.build)?;
        Some(Self {
            camera: self.camera.shifted(center.offset),
            only: Some(center.nodes),
            ..self.clone()
        })
    }

    /// The view point of the tree point.
    pub(crate) fn project(&self, tree: Point) -> Point {
        self.camera.project(tree)
    }

    /// Whether the node is allocated.
    pub(crate) fn is_allocated(&self, id: u32) -> bool {
        self.build.allocated.contains(&id)
    }

    /// Whether this frame draws the node and its marks.
    pub(crate) fn has_node(&self, id: u32) -> bool {
        self.only.as_ref().is_none_or(|only| only.contains(&id))
    }

    /// Whether the node shows: this frame draws it, and its unlock constraint is met.
    pub(crate) fn is_shown(&self, id: u32) -> bool {
        self.has_node(id) && !self.locked.contains(&id)
    }

    /// The ring radius of the node, in tree units.
    pub(crate) fn node_radius(&self, node: &GraphNode) -> f64 {
        self.graph.node_radius(&self.radii, node)
    }

    /// The center and the ring radius of the node plus `gap`, in pixels, unless the frame does
    /// not draw the node or the ring is off the view.
    pub(crate) fn halo(&self, node: &GraphNode, gap: f64) -> Option<(Point, f64)> {
        if !self.has_node(node.id) {
            return None;
        }
        let center = self.project(node.position);
        let radius = (self.node_radius(node) * self.camera.scale).max(MIN_DRAW_RADIUS) + gap;
        (!is_offscreen(center, radius, self.size)).then_some((center, radius))
    }
}
