//! Compact passive tree graph for the UI canvas.

use std::collections::{HashMap, HashSet};
use std::f64::consts::TAU;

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
    /// Stat lines.
    pub stats: Vec<String>,
    /// Mastery effects offered by this node. Empty for non-mastery nodes and `PoE` 2.
    pub mastery_effects: Vec<MasteryEffectView>,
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

fn node_position(game: Game, group: &TreeGroup, node: &TreeNode) -> (f64, f64) {
    let orbit = node.orbit.unwrap_or(0) as usize;
    let (radii, slots): (&[f64], &[u32]) = match game {
        Game::Poe1 => (&POE1_ORBIT_RADII, &POE1_SKILLS_PER_ORBIT),
        Game::Poe2 => (&POE2_ORBIT_RADII, &POE2_SKILLS_PER_ORBIT),
    };
    let radius = radii.get(orbit).copied().unwrap_or(0.0);
    let slot_count = slots.get(orbit).copied().unwrap_or(1);
    let angle = orbit_angle(slot_count, node.orbit_index.unwrap_or(0));
    (
        radius.mul_add(angle.sin(), group.x),
        radius.mul_add(-angle.cos(), group.y),
    )
}

/// Builds the graph. Nodes without a group (proxy nodes) are left out, with their edges.
#[must_use]
pub(crate) fn tree_graph_view(tree: &PassiveTreeData) -> TreeGraphView {
    let groups: HashMap<u32, &TreeGroup> = tree.groups.iter().map(|g| (g.id, g)).collect();
    let nodes: Vec<TreeNodeView> = tree
        .nodes
        .iter()
        .filter_map(|node| {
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
                stats: node.stats.clone(),
                mastery_effects,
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
    TreeGraphView {
        version: tree.tree_version.clone(),
        nodes,
        edges,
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
