//! The passive tree preview of a breakdown table cell (`CalcBreakdownControl.lua:633-652`): the
//! nodes and connections within 1200 units of a passive node, on a 300 by 300 picture.

use std::collections::{HashMap, HashSet};

use pob_build::is_child_expansion_socket;
use pob_core::Game;
use pob_data_gen::tree::{NodeKind, PassiveTreeData, TreeGroup, TreeNode, node_position};

use crate::{BuildSession, SessionError};

/// Side of the square picture in pixels.
pub const NODE_PREVIEW_SIZE: f64 = 300.0;
/// Radius in pixels of the ring around the centered node.
pub const NODE_PREVIEW_RING_RADIUS: f64 = 15.0;
const VIEW_RADIUS: f64 = 1200.0;
const CULL_RADIUS: f64 = VIEW_RADIUS * 1.25;

/// A passive node on the picture.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PreviewNode {
    /// Center on the picture.
    pub center: (f64, f64),
    /// Radius in pixels: larger for notables and keystones.
    pub radius: f64,
    /// Whether the build allocates the node.
    pub allocated: bool,
}

/// A connection on the picture.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PreviewEdge {
    /// One end on the picture.
    pub from: (f64, f64),
    /// The other end on the picture.
    pub to: (f64, f64),
    /// Whether the build allocates both ends.
    pub allocated: bool,
}

/// The picture around a passive node.
#[derive(Debug, Clone, PartialEq)]
pub struct NodePreview {
    /// Name of the centered node.
    pub name: String,
    /// Connections, drawn below the nodes.
    pub edges: Vec<PreviewEdge>,
    /// Nodes.
    pub nodes: Vec<PreviewNode>,
}

impl BuildSession {
    /// The picture of the passive tree of the active build of `game` around `node_id`. `None`
    /// without the tree or the node.
    ///
    /// # Errors
    ///
    /// Returns an error if the session is unavailable.
    pub fn passive_node_preview(
        &self,
        game: Game,
        node_id: u32,
        allocated: &[u32],
    ) -> Result<Option<NodePreview>, SessionError> {
        let allocated: HashSet<u32> = allocated.iter().copied().collect();
        Ok(self
            .with_game_tree(game, |_, tree| node_preview(tree, node_id, &allocated))?
            .flatten())
    }
}

fn node_radius(kind: NodeKind) -> f64 {
    match kind {
        NodeKind::Keystone => 6.0,
        NodeKind::Notable => 4.5,
        _ => 3.0,
    }
}

/// The tree draws no edges to a class start.
fn is_class_start_edge(first: &TreeNode, second: &TreeNode) -> bool {
    first.kind == NodeKind::ClassStart || second.kind == NodeKind::ClassStart
}

/// Positions of the nodes that the tree draws: nodes in a group, without the child sockets of
/// cluster jewels.
fn positioned_nodes(tree: &PassiveTreeData) -> HashMap<u32, (&TreeNode, (f64, f64))> {
    let groups: HashMap<u32, &TreeGroup> = tree.groups.iter().map(|g| (g.id, g)).collect();
    let mut positions = HashMap::new();
    for node in &tree.nodes {
        if tree.game == Game::Poe1 && is_child_expansion_socket(node.id) {
            continue;
        }
        if let Some(group) = node.group_id.and_then(|id| groups.get(&id)) {
            positions.insert(node.id, (node, node_position(tree.game, group, node)));
        }
    }
    positions
}

fn node_preview(
    tree: &PassiveTreeData,
    node_id: u32,
    allocated: &HashSet<u32>,
) -> Option<NodePreview> {
    let nodes = positioned_nodes(tree);
    let &(target, (center_x, center_y)) = nodes.get(&node_id)?;
    let half = NODE_PREVIEW_SIZE / 2.0;
    let scale = half / VIEW_RADIUS;
    let to_picture = |(x, y): (f64, f64)| {
        (
            (x - center_x).mul_add(scale, half),
            (y - center_y).mul_add(scale, half),
        )
    };
    let in_range = |(x, y): (f64, f64)| {
        (x - center_x).abs() <= CULL_RADIUS && (y - center_y).abs() <= CULL_RADIUS
    };

    let mut edge_ids: Vec<(u32, u32)> = tree
        .nodes
        .iter()
        .flat_map(|node| node.out_edges.iter().map(move |&to| (node.id, to)))
        .chain(
            tree.nodes
                .iter()
                .flat_map(|node| node.in_edges.iter().map(move |&from| (from, node.id))),
        )
        .map(|(a, b)| (a.min(b), a.max(b)))
        .collect();
    edge_ids.sort_unstable();
    edge_ids.dedup();
    let edges = edge_ids
        .into_iter()
        .filter_map(|(a, b)| {
            let &(first, from) = nodes.get(&a)?;
            let &(second, to) = nodes.get(&b)?;
            let shown = !is_class_start_edge(first, second) && (in_range(from) || in_range(to));
            shown.then(|| PreviewEdge {
                from: to_picture(from),
                to: to_picture(to),
                allocated: allocated.contains(&a) && allocated.contains(&b),
            })
        })
        .collect();

    let mut shown: Vec<_> = nodes
        .values()
        .filter(|(_, position)| in_range(*position))
        .collect();
    shown.sort_unstable_by_key(|(node, _)| node.id);
    let nodes = shown
        .into_iter()
        .map(|&(node, position)| PreviewNode {
            center: to_picture(position),
            radius: node_radius(node.kind),
            allocated: allocated.contains(&node.id),
        })
        .collect();
    Some(NodePreview {
        name: target.name.clone(),
        edges,
        nodes,
    })
}

#[cfg(test)]
mod tests {
    use super::{NODE_PREVIEW_SIZE, NodeKind, node_preview};

    #[test]
    fn centers_the_node_and_marks_allocated_nodes() -> Result<(), Box<dyn std::error::Error>> {
        let tree = pob_fixtures::desktop_mastery_tree()?;
        let node = tree
            .nodes
            .iter()
            .find(|node| {
                node.kind != NodeKind::ClassStart
                    && node.group_id.is_some()
                    && !node.out_edges.is_empty()
            })
            .ok_or("fixture tree has no connected node")?;
        let allocated = [node.id].into_iter().collect();
        let preview = node_preview(&tree, node.id, &allocated).ok_or("missing preview")?;
        assert_eq!(preview.name, node.name);
        let half = NODE_PREVIEW_SIZE / 2.0;
        assert!(preview.nodes.iter().any(|shown| shown.allocated
            && (shown.center.0 - half).abs() < 1e-9
            && (shown.center.1 - half).abs() < 1e-9));
        // The edge to the mastery shows, and the edge to the class start does not.
        assert_eq!(preview.edges.len(), 1);
        assert!(preview.edges.iter().all(|edge| !edge.allocated));
        assert!(node_preview(&tree, u32::MAX, &allocated).is_none());
        Ok(())
    }
}
