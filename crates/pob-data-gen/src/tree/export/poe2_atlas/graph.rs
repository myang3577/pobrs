//! The groups, node placements, links, and trees of the Atlas passive skill graph.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use pob_core::Game;
use pob_game_files::PassiveGraph;

use super::super::super::{TreeGroup, layout};

/// Where the graph places a node, and its links.
pub(super) struct Placement {
    pub(super) group_id: u32,
    pub(super) orbit: u32,
    pub(super) orbit_index: u32,
    pub(super) proxy: bool,
    /// The nodes that the node links to, in graph order.
    pub(super) out: Vec<u32>,
    /// The signed orbit of each link that is not 0 (an arc or `i32::MAX` for a straight line),
    /// keyed by the other node. The bundle keeps the values of the graph, as upstream
    /// `PassiveTree:BuildConnector` reads them.
    pub(super) connection_orbits: BTreeMap<u32, i32>,
}

/// The groups of the graph, with 1-based IDs in graph order, and the placement of each node.
pub(super) fn place_nodes(
    graph: &PassiveGraph,
) -> Result<(Vec<TreeGroup>, BTreeMap<u32, Placement>), String> {
    let (_, slots) = layout::orbit_tables(Game::Poe2);
    let same_orbits = graph.skills_per_orbit.len() == slots.len()
        && graph
            .skills_per_orbit
            .iter()
            .zip(slots)
            .all(|(&graph_slots, &slots)| u32::from(graph_slots) == slots);
    if !same_orbits {
        return Err(format!(
            "the atlas graph has the orbit slots {:?}, not those of the PoE 2 tree",
            graph.skills_per_orbit
        ));
    }
    let mut groups = Vec::with_capacity(graph.groups.len());
    let mut placements = BTreeMap::new();
    for (index, group) in graph.groups.iter().enumerate() {
        let group_id = u32::try_from(index + 1).map_err(|err| err.to_string())?;
        let mut orbits: Vec<u32> = group.nodes.iter().map(|node| node.orbit).collect();
        orbits.sort_unstable();
        orbits.dedup();
        for node in &group.nodes {
            let placement = Placement {
                group_id,
                orbit: node.orbit,
                orbit_index: node.orbit_index,
                proxy: group.is_proxy,
                out: node.connections.iter().map(|link| link.to).collect(),
                connection_orbits: node
                    .connections
                    .iter()
                    .filter(|link| link.orbit != 0)
                    .map(|link| (link.to, link.orbit))
                    .collect(),
            };
            if placements.insert(node.id, placement).is_some() {
                return Err(format!("the atlas graph places node {} twice", node.id));
            }
        }
        groups.push(TreeGroup {
            id: group_id,
            x: f64::from(group.x),
            y: f64::from(group.y),
            orbits,
            nodes: group.nodes.iter().map(|node| node.id).collect(),
            background: None,
        });
    }
    Ok((groups, placements))
}

/// The root of each node: the trees of the graph do not link to each other, so each node is
/// reachable from exactly one root.
pub(super) fn membership(graph: &PassiveGraph) -> Result<BTreeMap<u32, u32>, String> {
    let mut links: BTreeMap<u32, BTreeSet<u32>> = BTreeMap::new();
    for node in graph.groups.iter().flat_map(|group| &group.nodes) {
        links.entry(node.id).or_default();
        for link in &node.connections {
            links.entry(node.id).or_default().insert(link.to);
            links.entry(link.to).or_default().insert(node.id);
        }
    }
    let mut roots = BTreeMap::new();
    for &root in &graph.roots {
        if !links.contains_key(&root) {
            return Err(format!("atlas graph root {root} is not a node"));
        }
        walk_tree(root, &links, &mut roots)?;
    }
    if let Some(node) = links.keys().find(|node| !roots.contains_key(node)) {
        return Err(format!("atlas node {node} is not linked to a root"));
    }
    Ok(roots)
}

/// Records `root` as the root of each node that it reaches. A node that another root reaches
/// too is an error.
fn walk_tree(
    root: u32,
    links: &BTreeMap<u32, BTreeSet<u32>>,
    roots: &mut BTreeMap<u32, u32>,
) -> Result<(), String> {
    let mut queue = VecDeque::from([root]);
    while let Some(current) = queue.pop_front() {
        match roots.insert(current, root) {
            Some(other) if other == root => {}
            Some(other) => {
                return Err(format!(
                    "atlas node {current} links the trees of roots {other} and {root}"
                ));
            }
            None => queue.extend(links.get(&current).into_iter().flatten().copied()),
        }
    }
    Ok(())
}
