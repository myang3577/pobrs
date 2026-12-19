//! Builds the graph of a passive tree from the tree data.

use std::sync::Arc;

use pob_build::{expansion_socket_max_size, is_child_expansion_socket};
use pob_core::Game;
use pob_data_gen::tree::{
    NodeKind as DataKind, PassiveTreeData, TreeGroup, TreeNode, node_position, orbit_radius,
};
use rustc_hash::{FxHashMap, FxHashSet};

use super::ascendancies::ascendancies;
use super::backgrounds::{class_backgrounds, group_backgrounds, image_nodes};
use super::{Edge, GraphNode, GraphVariant, MasteryEffect, OrbitArc, TreeArtLayout, TreeGraph};
use crate::geometry::Point;

/// Upstream leaves ascendancies disconnected from the class start that they hang off.
fn is_class_to_ascendancy_edge(first: &TreeNode, second: &TreeNode) -> bool {
    (first.kind == DataKind::ClassStart && second.ascendancy_name.is_some())
        || (second.kind == DataKind::ClassStart && first.ascendancy_name.is_some())
}

/// The arc of an edge whose nodes share a group and an orbit around it. Upstream draws those
/// edges along the orbit. Edges that link an ascendancy to the main tree stay straight.
fn edge_arc(tree: &PassiveTreeData, first: &TreeNode, second: &TreeNode) -> Option<OrbitArc> {
    let (group_id, orbit) = (first.group_id?, first.orbit?);
    if second.group_id != Some(group_id)
        || second.orbit != Some(orbit)
        || first.ascendancy_name != second.ascendancy_name
    {
        return None;
    }
    let radius = orbit_radius(tree.game, orbit);
    if radius <= 0.0 {
        return None;
    }
    let group = tree.groups.iter().find(|group| group.id == group_id)?;
    Some(OrbitArc {
        center: Point::new(group.x, group.y),
        radius,
    })
}

fn graph_node(tree: &PassiveTreeData, node: &TreeNode, (x, y): (f64, f64)) -> GraphNode {
    let mastery_effects = node
        .mastery_effect_ids
        .iter()
        .filter_map(|&id| {
            let stats = tree.mastery_effect_stats(id)?;
            Some(MasteryEffect {
                id,
                stats: stats.to_vec(),
            })
        })
        .collect();
    GraphNode {
        id: node.id,
        kind: node.kind.into(),
        position: Point::new(x, y),
        ascendancy_name: node.ascendancy_name.clone(),
        variant_requirement: node.variant_requirement,
        unlock_nodes: node.unlock_nodes.clone(),
        contain_jewel_socket: node.contain_jewel_socket,
        is_expansion_socket: tree.game == Game::Poe1
            && expansion_socket_max_size(node.id).is_some(),
        // The text that the search reads.
        name: node.name.clone(),
        stats: node.stats.clone(),
        mastery_effects,
        variants: node
            .variants
            .iter()
            .map(|variant| GraphVariant {
                name: variant.name.clone(),
                stats: variant.stats.clone(),
            })
            .collect(),
        recipe: node.recipe.clone(),
        // The art.
        icon: node.icon.clone(),
        active_icon: node.active_icon.clone(),
        inactive_icon: node.inactive_icon.clone(),
        active_effect_image: node.active_effect_image.clone(),
        connection_art: node.connection_art.clone(),
        node_overlay: node.node_overlay.clone(),
    }
}

/// The edges between shown nodes, sorted by their ends, each pair once.
fn edges(tree: &PassiveTreeData, shown: &FxHashSet<u32>) -> Vec<Edge> {
    let by_id: FxHashMap<u32, &TreeNode> = tree.nodes.iter().map(|n| (n.id, n)).collect();
    let mut pairs: Vec<(u32, u32)> = tree
        .nodes
        .iter()
        .flat_map(|node| {
            let id = node.id;
            let outgoing = node.out_edges.iter().map(move |&to| (id, to));
            let incoming = node.in_edges.iter().map(move |&from| (from, id));
            outgoing.chain(incoming)
        })
        .filter(|(a, b)| shown.contains(a) && shown.contains(b))
        .map(|(a, b)| (a.min(b), a.max(b)))
        .collect();
    pairs.sort_unstable();
    pairs.dedup();
    pairs
        .into_iter()
        .filter_map(|(from, to)| {
            let (first, second) = (by_id.get(&from)?, by_id.get(&to)?);
            if is_class_to_ascendancy_edge(first, second) {
                return None;
            }
            Some(Edge {
                from,
                to,
                arc: edge_arc(tree, first, second),
            })
        })
        .collect()
}

/// The nodes that the tree shows, in tree order, with their positions. Nodes without a group
/// (proxy nodes) are left out, and so are the `PoE` 1 child expansion sockets, which show only
/// with a mounted cluster jewel.
fn shown_nodes(tree: &PassiveTreeData) -> Vec<(&TreeNode, (f64, f64))> {
    let groups: FxHashMap<u32, &TreeGroup> = tree.groups.iter().map(|g| (g.id, g)).collect();
    tree.nodes
        .iter()
        .filter(|node| !(tree.game == Game::Poe1 && is_child_expansion_socket(node.id)))
        .filter_map(|node| {
            let group = groups.get(&node.group_id?)?;
            Some((node, node_position(tree.game, group, node)))
        })
        .collect()
}

impl TreeGraph {
    /// The graph of `tree`. Nodes without a group (proxy nodes) and `PoE` 1 child expansion
    /// sockets are left out, with their edges. Edges from a class start directly into an
    /// ascendancy are left out too, as upstream leaves ascendancies disconnected.
    #[must_use]
    pub fn from_tree(tree: &PassiveTreeData) -> Self {
        let shown = shown_nodes(tree);
        let ids: FxHashSet<u32> = shown.iter().map(|(node, _)| node.id).collect();
        let visible_groups: FxHashSet<u32> =
            shown.iter().filter_map(|(node, _)| node.group_id).collect();
        let nodes = shown
            .into_iter()
            .map(|(node, position)| graph_node(tree, node, position))
            .collect();
        let art = TreeArtLayout {
            version: tree.tree_version.clone(),
            group_backgrounds: group_backgrounds(tree, &visible_groups),
            class_backgrounds: class_backgrounds(tree),
            image_nodes: image_nodes(tree),
            ascendancies: ascendancies(tree),
        };
        Self::with_parts(tree.game, nodes, edges(tree, &ids), Arc::new(art))
    }
}
