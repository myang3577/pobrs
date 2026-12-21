//! Builds the graph of an Atlas passive tree from the Atlas tree data: the `PoE` 1 Atlas, and the
//! `PoE` 2 Atlas with its main tree and mechanic sub-trees in one world.

use std::sync::Arc;

use pob_data_gen::tree::atlas::AtlasTreeData;
use pob_data_gen::tree::{TreeGroup, TreeNode, node_position};
use rustc_hash::{FxHashMap, FxHashSet};

use super::backgrounds::group_backgrounds;
use super::build::{edge_arc, graph_node, linked_pairs};
use super::{Edge, GraphNode, OrbitArc, TreeArtLayout, TreeGraph};
use crate::geometry::Point;

/// The parts of the Atlas tree that a character tree does not have.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AtlasLayout {
    /// The start node of the main tree. It is always allocated.
    pub start_node: u32,
    /// The mechanic sub-trees (`PoE` 2), in data order.
    pub subtrees: Vec<AtlasSubtreeLayout>,
    /// The gateway pairs. A gateway links to its partner across the tree, without an edge.
    pub gateways: Vec<(u32, u32)>,
    /// The mastery markers. They show the icon of their region, but no one allocates them.
    pub decorative: FxHashSet<u32>,
    /// The start node of the tree of each node.
    roots: FxHashMap<u32, u32>,
}

/// A mechanic sub-tree of the `PoE` 2 Atlas and the art behind it.
#[derive(Debug, Clone, PartialEq)]
pub struct AtlasSubtreeLayout {
    /// The start node. It is always allocated.
    pub start_node: u32,
    /// The sprite of the background art in the `subtreeBackground` category.
    pub background: String,
    /// The center of the background art in tree units.
    pub background_center: Point,
    /// Tree units per pixel of the background art.
    pub background_scale: f64,
}

impl AtlasLayout {
    /// The gateway that `id` links to, when `id` is a gateway.
    #[must_use]
    pub fn gateway_partner(&self, id: u32) -> Option<u32> {
        self.gateways.iter().find_map(|&(from, to)| {
            if from == id {
                Some(to)
            } else if to == id {
                Some(from)
            } else {
                None
            }
        })
    }

    /// Whether `id` is a gateway.
    #[must_use]
    pub fn is_gateway(&self, id: u32) -> bool {
        self.gateway_partner(id).is_some()
    }

    /// The start nodes of the trees: the main tree first, then the sub-trees in data order.
    pub fn roots(&self) -> impl Iterator<Item = u32> + '_ {
        std::iter::once(self.start_node).chain(self.subtrees.iter().map(|tree| tree.start_node))
    }

    /// Whether `id` is the start node of a tree.
    #[must_use]
    pub fn is_root(&self, id: u32) -> bool {
        self.roots().any(|root| root == id)
    }

    /// The start node of the tree that holds node `id`. `None` for a node that the graph does
    /// not show.
    #[must_use]
    pub fn root_of(&self, id: u32) -> Option<u32> {
        self.roots.get(&id).copied()
    }

    /// Whether the pointer passes through `id`: a start node, which is always allocated, and
    /// the mastery markers.
    #[must_use]
    pub fn is_inert(&self, id: u32) -> bool {
        self.is_root(id) || self.decorative.contains(&id)
    }
}

/// The nodes in tree order with their positions. Nodes without a group are left out.
fn shown_nodes(tree: &AtlasTreeData) -> Vec<(&TreeNode, Point)> {
    let groups: FxHashMap<u32, &TreeGroup> = tree.tree.groups.iter().map(|g| (g.id, g)).collect();
    tree.tree
        .nodes
        .iter()
        .filter_map(|node| {
            let group = groups.get(&node.group_id?)?;
            let (x, y) = node_position(tree.tree.game, group, node);
            Some((node, Point::new(x, y)))
        })
        .collect()
}

/// The arc of the edge between `first` and `second`: around the center of the `PoE` 1
/// connection of the export when it has one (straight for orbit 0), else the arc of the
/// connection orbit of a `PoE` 2 node, else along the orbit of the two nodes when they share one.
fn atlas_arc(
    tree: &AtlasTreeData,
    (first, from): (&TreeNode, Point),
    (second, to): (&TreeNode, Point),
) -> Option<OrbitArc> {
    match tree.connection(first.id, second.id) {
        Some(connection) => {
            let [x, y] = connection.center?;
            let center = Point::new(x, y);
            // The `orbit` of an export connection is one below the orbit that its arc follows,
            // so the radius comes from the center and the nodes.
            Some(OrbitArc {
                center,
                radius: from.distance(center),
            })
        }
        None => edge_arc(&tree.tree, (first, from), (second, to)),
    }
}

/// The edges between shown nodes, sorted by their ends, each pair once. The link of a gateway
/// pair is left out: it crosses the whole tree.
fn atlas_edges(tree: &AtlasTreeData, shown: &FxHashMap<u32, Point>) -> Vec<Edge> {
    let keep = |a, b| {
        shown.contains_key(&a) && shown.contains_key(&b) && tree.gateway_partner(a) != Some(b)
    };
    linked_pairs(&tree.tree, keep)
        .into_iter()
        .filter_map(|(from, to)| {
            let first = (tree.tree.node(from)?, *shown.get(&from)?);
            let second = (tree.tree.node(to)?, *shown.get(&to)?);
            let arc = atlas_arc(tree, first, second);
            Some(Edge { from, to, arc })
        })
        .collect()
}

/// The sub-trees of `tree` with their background art, centered at its offset from the start
/// node.
fn subtree_layouts(tree: &AtlasTreeData, shown: &FxHashMap<u32, Point>) -> Vec<AtlasSubtreeLayout> {
    tree.subtrees
        .iter()
        .filter_map(|subtree| {
            let start = shown.get(&subtree.start_node)?;
            let [dx, dy] = subtree.illustration_offset;
            Some(AtlasSubtreeLayout {
                start_node: subtree.start_node,
                background: subtree.background.clone(),
                background_center: Point::new(start.x + dx, start.y + dy),
                background_scale: subtree.background_scale,
            })
        })
        .collect()
}

impl TreeGraph {
    /// The graph of the Atlas tree `tree`. Nodes without a group are left out. Gateway pairs
    /// have no edge, and group backgrounds move by the offsets of the export.
    #[must_use]
    pub fn from_atlas(tree: &AtlasTreeData) -> Self {
        let shown = shown_nodes(tree);
        let positions: FxHashMap<u32, Point> =
            shown.iter().map(|&(node, at)| (node.id, at)).collect();
        let visible_groups: FxHashSet<u32> =
            shown.iter().filter_map(|(node, _)| node.group_id).collect();
        let nodes: Vec<GraphNode> = shown
            .iter()
            .map(|&(node, at)| GraphNode {
                // The ids of the character expansion sockets mean nothing on the Atlas.
                is_expansion_socket: false,
                ..graph_node(&tree.tree, node, (at.x, at.y))
            })
            .collect();
        let atlas = AtlasLayout {
            start_node: tree.start_node,
            subtrees: subtree_layouts(tree, &positions),
            gateways: tree
                .gateways
                .iter()
                .map(|pair| (pair.from, pair.to))
                .collect(),
            decorative: positions
                .keys()
                .copied()
                .filter(|&id| tree.is_decorative_mastery(id))
                .collect(),
            roots: positions
                .keys()
                .filter_map(|&id| Some((id, tree.root_of(id)?)))
                .collect(),
        };
        let offset = |group: u32| {
            tree.group_background_offset(group)
                .map_or_else(Point::default, |offset| Point::new(offset.x, offset.y))
        };
        let art = TreeArtLayout {
            version: tree.tree.tree_version.clone(),
            group_backgrounds: group_backgrounds(&tree.tree, &visible_groups, offset),
            atlas: Some(atlas),
            ..TreeArtLayout::default()
        };
        Self::with_parts(
            tree.tree.game,
            nodes,
            atlas_edges(tree, &positions),
            Arc::new(art),
        )
    }

    /// The positions of the nodes of the Atlas tree that starts at `root`. Empty for a
    /// character tree or a node that starts no tree.
    pub fn atlas_tree_positions(&self, root: u32) -> impl Iterator<Item = Point> + '_ {
        let atlas = self.atlas();
        self.nodes
            .iter()
            .filter(move |node| atlas.is_some_and(|atlas| atlas.root_of(node.id) == Some(root)))
            .map(|node| node.position)
    }
}
