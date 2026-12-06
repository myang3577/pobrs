//! Compact passive tree graph for the UI canvas.

use std::collections::{HashMap, HashSet};
use std::f64::consts::TAU;

use pob_app::is_child_expansion_socket;
use pob_core::Game;
use pob_data_gen::tree::{NodeKind, PassiveTreeData, TreeGroup, TreeNode};
use serde::Serialize;
use tauri::State;

use crate::{DesktopState, run_blocking};

/// Orbit radii in tree units, by orbit number. Upstream `constants.orbitRadii`.
const POE1_ORBIT_RADII: [f64; 7] = [0.0, 82.0, 162.0, 335.0, 493.0, 662.0, 846.0];
/// Node slots per orbit. Upstream `constants.skillsPerOrbit`.
const POE1_SKILLS_PER_ORBIT: [u32; 7] = [1, 6, 16, 16, 40, 72, 72];
const POE2_ORBIT_RADII: [f64; 10] = [
    0.0, 82.0, 162.0, 335.0, 493.0, 662.0, 846.0, 251.0, 1080.0, 1322.0,
];
const POE2_SKILLS_PER_ORBIT: [u32; 10] = [1, 12, 24, 24, 72, 72, 72, 24, 72, 144];

/// Upstream `orbitAnglesByOrbit` for 16 slots, in degrees. Nodes bunch toward the cardinals.
const ANGLES_16: [f64; 16] = [
    0.0, 30.0, 45.0, 60.0, 90.0, 120.0, 135.0, 150.0, 180.0, 210.0, 225.0, 240.0, 270.0, 300.0,
    315.0, 330.0,
];
/// Upstream `orbitAnglesByOrbit` for 40 slots, in degrees.
const ANGLES_40: [f64; 40] = [
    0.0, 10.0, 20.0, 30.0, 40.0, 45.0, 50.0, 60.0, 70.0, 80.0, 90.0, 100.0, 110.0, 120.0, 130.0,
    135.0, 140.0, 150.0, 160.0, 170.0, 180.0, 190.0, 200.0, 210.0, 220.0, 225.0, 230.0, 240.0,
    250.0, 260.0, 270.0, 280.0, 290.0, 300.0, 310.0, 315.0, 320.0, 330.0, 340.0, 350.0,
];

/// Node class for rendering.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TreeNodeKind {
    /// Ordinary small passive.
    Normal,
    /// Notable passive.
    Notable,
    /// Keystone passive.
    Keystone,
    /// Mastery passive.
    Mastery,
    /// Jewel socket.
    Socket,
    /// Class or ascendancy start.
    Start,
}

impl From<NodeKind> for TreeNodeKind {
    fn from(kind: NodeKind) -> Self {
        match kind {
            NodeKind::Normal => Self::Normal,
            NodeKind::Notable => Self::Notable,
            NodeKind::Keystone => Self::Keystone,
            NodeKind::Mastery => Self::Mastery,
            NodeKind::JewelSocket => Self::Socket,
            NodeKind::ClassStart | NodeKind::AscendancyStart => Self::Start,
        }
    }
}

/// An effect offered by a mastery passive node.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MasteryEffectView {
    /// Mastery effect id.
    pub id: u32,
    /// Stat lines granted when this effect is active.
    pub stats: Vec<String>,
}

/// A positioned passive node.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TreeNodeView {
    /// Node id.
    pub id: u32,
    /// Display name.
    pub name: String,
    /// X coordinate in tree units.
    pub x: f64,
    /// Y coordinate in tree units. It grows downward.
    pub y: f64,
    /// Node class.
    pub kind: TreeNodeKind,
    /// Whether the node belongs to an ascendancy.
    pub ascendancy: bool,
    /// Name of the ascendancy that the node belongs to.
    pub ascendancy_name: Option<String>,
    /// Stat lines.
    pub stats: Vec<String>,
    /// Mastery effects offered by this node. Empty for non-mastery nodes and `PoE` 2.
    pub mastery_effects: Vec<MasteryEffectView>,
    /// Blight oil (`PoE` 1) or Distilled Emotion (`PoE` 2) recipe names for anointing or
    /// instilling this node. Empty when the node has no recipe.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub recipe: Vec<String>,
}

/// A circular arc that draws an edge between two nodes of the same group and orbit. The arc
/// follows the orbit circle, around the group centre, instead of the straight chord.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TreeArcView {
    /// Lower node id of the edge.
    pub from: u32,
    /// Higher node id of the edge.
    pub to: u32,
    /// X coordinate of the group centre in tree units.
    pub x: f64,
    /// Y coordinate of the group centre in tree units.
    pub y: f64,
    /// Orbit radius in tree units.
    pub radius: f64,
}

/// Passive tree graph.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TreeGraphView {
    /// Tree version, for example `3_30`.
    pub version: String,
    /// Nodes that have a position.
    pub nodes: Vec<TreeNodeView>,
    /// Edges as `[from_id, to_id]`. Each pair appears once.
    pub edges: Vec<[u32; 2]>,
    /// Edges that draw as orbit arcs. Each one matches an entry of `edges`.
    pub arcs: Vec<TreeArcView>,
}

fn orbit_angle(slots: u32, index: u32) -> f64 {
    let degrees = match slots {
        16 => ANGLES_16.get(index as usize).copied(),
        40 => ANGLES_40.get(index as usize).copied(),
        _ => None,
    };
    degrees.map_or_else(
        || TAU * f64::from(index) / f64::from(slots.max(1)),
        f64::to_radians,
    )
}

fn orbit_tables(game: Game) -> (&'static [f64], &'static [u32]) {
    match game {
        Game::Poe1 => (&POE1_ORBIT_RADII, &POE1_SKILLS_PER_ORBIT),
        Game::Poe2 => (&POE2_ORBIT_RADII, &POE2_SKILLS_PER_ORBIT),
    }
}

fn orbit_radius(game: Game, orbit: u32) -> f64 {
    orbit_tables(game)
        .0
        .get(orbit as usize)
        .copied()
        .unwrap_or(0.0)
}

pub(crate) fn node_position(game: Game, group: &TreeGroup, node: &TreeNode) -> (f64, f64) {
    let orbit = node.orbit.unwrap_or(0) as usize;
    let (radii, slots) = orbit_tables(game);
    let radius = radii.get(orbit).copied().unwrap_or(0.0);
    let slot_count = slots.get(orbit).copied().unwrap_or(1);
    let angle = orbit_angle(slot_count, node.orbit_index.unwrap_or(0));
    (
        radius.mul_add(angle.sin(), group.x),
        radius.mul_add(-angle.cos(), group.y),
    )
}

/// The arc of an edge, when both nodes share a group and an orbit around it. Upstream draws
/// those edges along the orbit. Edges that link an ascendancy to the main tree stay straight.
fn edge_arc(
    game: Game,
    groups: &HashMap<u32, &TreeGroup>,
    first: &TreeNode,
    second: &TreeNode,
) -> Option<TreeArcView> {
    let (group_id, orbit) = (first.group_id?, first.orbit?);
    if second.group_id != Some(group_id)
        || second.orbit != Some(orbit)
        || first.ascendancy_name != second.ascendancy_name
    {
        return None;
    }
    let radius = orbit_radius(game, orbit);
    if radius <= 0.0 {
        return None;
    }
    let group = groups.get(&group_id)?;
    Some(TreeArcView {
        from: first.id.min(second.id),
        to: first.id.max(second.id),
        x: group.x,
        y: group.y,
        radius,
    })
}

/// Builds the graph. Nodes without a group (proxy nodes) are left out, with their edges.
#[must_use]
pub(crate) fn tree_graph_view(tree: &PassiveTreeData) -> TreeGraphView {
    let groups: HashMap<u32, &TreeGroup> = tree.groups.iter().map(|g| (g.id, g)).collect();
    let nodes: Vec<TreeNodeView> = tree
        .nodes
        .iter()
        .filter_map(|node| {
            if tree.game == Game::Poe1 && is_child_expansion_socket(node.id) {
                return None;
            }
            let group = groups.get(&node.group_id?)?;
            let (x, y) = node_position(tree.game, group, node);
            let mastery_effects = node
                .mastery_effect_ids
                .iter()
                .filter_map(|&effect_id| {
                    tree.mastery_effect_stats(effect_id)
                        .map(|stats| MasteryEffectView {
                            id: effect_id,
                            stats: stats.to_vec(),
                        })
                })
                .collect();
            Some(TreeNodeView {
                id: node.id,
                name: node.name.clone(),
                x,
                y,
                kind: node.kind.into(),
                ascendancy: node.ascendancy_name.is_some(),
                ascendancy_name: node.ascendancy_name.clone(),
                stats: node.stats.clone(),
                mastery_effects,
                recipe: node.recipe.clone(),
            })
        })
        .collect();
    let positioned: HashSet<u32> = nodes.iter().map(|n| n.id).collect();
    let mut edges: Vec<[u32; 2]> = tree
        .nodes
        .iter()
        .flat_map(|node| {
            let id = node.id;
            let outgoing = node.out_edges.iter().map(move |&to| (id, to));
            let incoming = node.in_edges.iter().map(move |&from| (from, id));
            outgoing.chain(incoming)
        })
        .filter(|(a, b)| positioned.contains(a) && positioned.contains(b))
        .map(|(a, b)| [a.min(b), a.max(b)])
        .collect();
    edges.sort_unstable();
    edges.dedup();
    let by_id: HashMap<u32, &TreeNode> = tree.nodes.iter().map(|n| (n.id, n)).collect();
    let arcs = edges
        .iter()
        .filter_map(|[a, b]| edge_arc(tree.game, &groups, by_id.get(a)?, by_id.get(b)?))
        .collect();
    TreeGraphView {
        version: tree.tree_version.clone(),
        nodes,
        edges,
        arcs,
    }
}

impl DesktopState {
    pub(crate) fn tree_viewport_data(&self, game: Game) -> Result<Option<TreeGraphView>, String> {
        let state = self.lock()?;
        let spec_version = state
            .active_build()
            .filter(|doc| doc.game == game)
            .and_then(|doc| {
                let index = usize::try_from(doc.active_spec.saturating_sub(1)).unwrap_or(0);
                doc.specs.get(index).or_else(|| doc.specs.first())
            })
            .and_then(|spec| spec.tree_version.as_deref());
        Ok(state
            .bundle(game)
            .map(|bundle| tree_graph_view(bundle.tree_for_version(spec_version))))
    }
}

#[tauri::command]
pub(crate) async fn get_tree_viewport_data(
    game: Game,
    state: State<'_, DesktopState>,
) -> Result<Option<TreeGraphView>, String> {
    run_blocking(state, move |desktop| desktop.tree_viewport_data(game)).await
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn node(
        id: u32,
        group: Option<u32>,
        orbit: u32,
        ascendancy: Option<&str>,
    ) -> serde_json::Value {
        json!({
            "id": id, "name": format!("N{id}"), "kind": "normal",
            "ascendancy_name": ascendancy, "class_start_index": null,
            "group_id": group, "orbit": group.map(|_| orbit), "orbit_index": 0,
            "out_edges": [], "in_edges": [], "stats": [], "grant_passive_points": 0
        })
    }

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    fn tree_with(
        nodes: &[serde_json::Value],
        edges: &[[u32; 2]],
    ) -> Result<PassiveTreeData, serde_json::Error> {
        let mut nodes = nodes.to_vec();
        for [from, to] in edges {
            for entry in &mut nodes {
                if entry["id"] == *from {
                    entry["out_edges"] = json!([to]);
                }
                if entry["id"] == *to {
                    entry["in_edges"] = json!([from]);
                }
            }
        }
        serde_json::from_value(json!({
            "game": "poe1", "tree_version": "test", "upstream_commit": "test",
            "classes": [],
            "groups": [
                {"id": 7, "x": 100.0, "y": 200.0, "orbits": [0, 2], "nodes": []},
                {"id": 8, "x": 900.0, "y": 900.0, "orbits": [0, 2], "nodes": []}
            ],
            "nodes": nodes
        }))
    }

    #[test]
    fn same_group_and_orbit_edges_become_arcs_around_the_group_centre() -> TestResult {
        let tree = tree_with(
            &[node(2, Some(7), 2, None), node(1, Some(7), 2, None)],
            &[[2, 1]],
        )?;
        let graph = tree_graph_view(&tree);
        assert_eq!(graph.edges, vec![[1, 2]]);
        assert_eq!(
            graph.arcs,
            vec![TreeArcView {
                from: 1,
                to: 2,
                x: 100.0,
                y: 200.0,
                radius: 162.0
            }]
        );
        Ok(())
    }

    #[test]
    fn straight_edges_have_no_arc() -> TestResult {
        let tree = tree_with(
            &[
                node(1, Some(7), 2, None),
                node(2, Some(8), 2, None),
                node(3, Some(7), 0, None),
                node(4, Some(7), 0, None),
                node(5, Some(7), 2, Some("Juggernaut")),
            ],
            &[[1, 2], [3, 4], [1, 5]],
        )?;
        let graph = tree_graph_view(&tree);
        assert_eq!(graph.edges.len(), 3);
        assert!(graph.arcs.is_empty(), "{:?}", graph.arcs);
        Ok(())
    }

    #[test]
    fn hides_poe1_child_expansion_sockets_from_static_graph() -> TestResult {
        let tree = tree_with(
            &[
                node(1, Some(7), 0, None),
                node(2491, Some(7), 1, None),
                node(10532, Some(7), 2, None),
            ],
            &[[1, 2491], [2491, 10532]],
        )?;
        let graph = tree_graph_view(&tree);
        let ids: Vec<u32> = graph.nodes.iter().map(|n| n.id).collect();
        assert_eq!(ids, vec![1, 2491]);
        assert_eq!(graph.edges, vec![[1, 2491]]);
        Ok(())
    }
}
