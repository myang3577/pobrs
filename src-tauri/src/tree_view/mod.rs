//! Compact passive tree graph for the UI canvas.

mod ascendancies;
mod image_nodes;
mod node_choices;
mod node_tooltip;
#[cfg(test)]
mod tests;

use std::collections::{HashMap, HashSet};
use std::f64::consts::TAU;

use pob_app::{expansion_socket_max_size, is_child_expansion_socket, jewel_radii};
use pob_core::Game;
use pob_core::tree_annotations::NodeGrantedSkill;
use pob_data_gen::game_data::JewelRadiusDef;
use pob_data_gen::tree::{
    NodeKind, NodeOverlay, PassiveTreeData, TreeGroup, TreeNode, VariantRequirement,
};
use serde::Serialize;
use tauri::State;

use self::ascendancies::{AscendancyView, ascendancy_views};
use self::image_nodes::{TreeImageNodeView, image_node_views};
use self::node_choices::add_node_choices;
pub(crate) use self::node_choices::{AttributeOptionView, NodeChoice, TattooView};
pub(crate) use self::node_tooltip::add_text_tooltips;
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
    /// Indexes of the lines of `stats` that the parser does not support.
    pub unsupported_lines: Vec<usize>,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ascendancy_name: Option<String>,
    /// Stat lines.
    pub stats: Vec<String>,
    /// Indexes of the lines of `stats` that the parser does not support. Upstream shows them in
    /// red.
    pub unsupported_lines: Vec<usize>,
    /// Skills that the node grants, for the skill tooltip next to the node tooltip.
    pub granted_skills: Vec<NodeGrantedSkill>,
    /// Mastery effects offered by this node. Empty for non-mastery nodes and `PoE` 2.
    pub mastery_effects: Vec<MasteryEffectView>,
    /// Blight oil (`PoE` 1) or Distilled Emotion (`PoE` 2) recipe names for anointing or
    /// instilling this node. Empty when the node has no recipe.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub recipe: Vec<String>,
    /// Node icon path from upstream `tree.lua`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// Inactive mastery icon path when present (`PoE` 1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inactive_icon: Option<String>,
    /// Active mastery icon path when present (`PoE` 1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_icon: Option<String>,
    /// Background effect art drawn behind an allocated mastery or cluster.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_effect_image: Option<String>,
    /// Frame art of a `PoE` 2 node whose frame differs from the frame of its node type.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub node_overlay: Option<NodeOverlay>,
    /// Connector art of a `PoE` 2 node (upstream `connectionArt`). Its connectors use it before
    /// the default art.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connection_art: Option<String>,
    /// Reminder lines shown under the stats in the node tooltip.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reminder_text: Vec<String>,
    /// Flavour lines shown at the end of the node tooltip.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub flavour_text: Vec<String>,
    /// Ascendancy of a `PoE` 2 Oracle unlock constraint (upstream `unlockConstraint.ascendancy`).
    /// It selects the Oracle tooltip art (`PassiveTreeView:AddNodeName`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unlock_ascendancy: Option<String>,
    /// Nodes that a path to this `PoE` 2 node needs allocated first (upstream
    /// `unlockConstraint.nodes`). The tooltip names the ones that the spec lacks.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unlock_nodes: Vec<u32>,
    /// Whether the node is an outer cluster (expansion) jewel socket (`PoE` 1).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_expansion_socket: bool,
    /// Whether a `PoE` 2 notable holds a jewel (upstream `containJewelSocket`). It draws as a
    /// socket.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub contain_jewel_socket: bool,
    /// The variant of a multiple-choice node that the node needs to show (`PoE` 2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variant_requirement: Option<VariantRequirement>,
    /// What the user can choose on the node.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub choice: Option<NodeChoice>,
}

/// Decorative background art drawn behind a passive tree group (`PoE` 1).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TreeGroupBackgroundView {
    /// World-space X coordinate of the group centre.
    pub x: f64,
    /// World-space Y coordinate of the group centre.
    pub y: f64,
    /// Upstream background image key (for example `PSGroupBackground3`).
    pub image: String,
    /// True when the sprite represents half of a symmetric background that is mirrored.
    pub is_half_image: bool,
}

/// Positioned background art for a base class or ascendancy (`PoE` 2).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TreeClassBackgroundView {
    /// Base class display name.
    pub class_name: String,
    /// Ascendancy display name, or `None` for a base class background.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ascendancy_name: Option<String>,
    /// World-space X coordinate on the tree canvas.
    pub x: f64,
    /// World-space Y coordinate on the tree canvas.
    pub y: f64,
    /// World-space width on the tree canvas.
    pub width: f64,
    /// World-space height on the tree canvas.
    pub height: f64,
    /// Upstream sprite identifier (for example `ClassesStormweaver`).
    pub image: String,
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
    /// Decorative group backgrounds (`PoE` 1). Empty when absent.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub group_backgrounds: Vec<TreeGroupBackgroundView>,
    /// Positioned class and ascendancy backgrounds (`PoE` 2). Empty when absent.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub class_backgrounds: Vec<TreeClassBackgroundView>,
    /// The art of the image-only nodes (`PoE` 2). Empty when absent.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub image_nodes: Vec<TreeImageNodeView>,
    /// Ascendancies and bloodlines that the user can select.
    pub ascendancies: Vec<AscendancyView>,
    /// The different lists of tattoos and runegrafts that nodes accept (`PoE` 1).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tattoo_groups: Vec<Vec<TattooView>>,
    /// All jewel radii, in upstream `data.jewelRadii` order and tree units: the fixed radii, the
    /// `Variable` rings, and the `PoE` 2 increased radii, with their preview colors.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub jewel_radii: Vec<JewelRadiusDef>,
    /// The options of the attribute nodes, in upstream order (`PoE` 2).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attribute_options: Vec<AttributeOptionView>,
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
    orbit_position(
        game,
        group,
        node.orbit.unwrap_or(0),
        node.orbit_index.unwrap_or(0),
    )
}

/// The position of slot `index` of `orbit` around the center of `group`.
fn orbit_position(game: Game, group: &TreeGroup, orbit: u32, index: u32) -> (f64, f64) {
    let (radii, slots) = orbit_tables(game);
    let radius = radii.get(orbit as usize).copied().unwrap_or(0.0);
    let slot_count = slots.get(orbit as usize).copied().unwrap_or(1);
    let angle = orbit_angle(slot_count, index);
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

fn collect_class_backgrounds(tree: &PassiveTreeData) -> Vec<TreeClassBackgroundView> {
    let mut backgrounds = Vec::new();
    for class in &tree.classes {
        if let Some(bg) = &class.background {
            backgrounds.push(TreeClassBackgroundView {
                class_name: class.name.clone(),
                ascendancy_name: None,
                x: bg.x,
                y: bg.y,
                width: bg.width,
                height: bg.height,
                image: bg.image.clone(),
            });
        }
        for asc in &class.ascendancies {
            if let Some(bg) = &asc.background {
                backgrounds.push(TreeClassBackgroundView {
                    class_name: class.name.clone(),
                    ascendancy_name: Some(asc.name.clone()),
                    x: bg.x,
                    y: bg.y,
                    width: bg.width,
                    height: bg.height,
                    image: bg.image.clone(),
                });
            }
        }
    }
    backgrounds
}

fn collect_group_backgrounds(
    tree: &PassiveTreeData,
    visible_groups: &HashSet<u32>,
) -> Vec<TreeGroupBackgroundView> {
    tree.groups
        .iter()
        .filter(|group| visible_groups.contains(&group.id))
        .filter_map(|group| {
            let bg = group.background.as_ref()?;
            Some(TreeGroupBackgroundView {
                x: group.x,
                y: group.y,
                image: bg.image.clone(),
                is_half_image: bg.is_half_image,
            })
        })
        .collect()
}

fn is_class_to_ascendancy_edge(first: &TreeNode, second: &TreeNode) -> bool {
    (first.kind == NodeKind::ClassStart && second.ascendancy_name.is_some())
        || (second.kind == NodeKind::ClassStart && first.ascendancy_name.is_some())
}

/// The view of a positioned node of `group`.
fn node_view(tree: &PassiveTreeData, group: &TreeGroup, node: &TreeNode) -> TreeNodeView {
    let (x, y) = node_position(tree.game, group, node);
    let mastery_effects = node
        .mastery_effect_ids
        .iter()
        .filter_map(|&effect_id| {
            tree.mastery_effect_stats(effect_id)
                .map(|stats| MasteryEffectView {
                    id: effect_id,
                    stats: stats.to_vec(),
                    unsupported_lines: Vec::new(),
                })
        })
        .collect();
    TreeNodeView {
        id: node.id,
        name: node.name.clone(),
        x,
        y,
        kind: node.kind.into(),
        ascendancy: node.ascendancy_name.is_some(),
        ascendancy_name: node.ascendancy_name.clone(),
        stats: node.stats.clone(),
        unsupported_lines: Vec::new(),
        granted_skills: Vec::new(),
        mastery_effects,
        recipe: node.recipe.clone(),
        icon: node.icon.clone(),
        inactive_icon: node.inactive_icon.clone(),
        active_icon: node.active_icon.clone(),
        active_effect_image: node.active_effect_image.clone(),
        node_overlay: node.node_overlay.clone(),
        connection_art: node.connection_art.clone(),
        reminder_text: node.reminder_text.clone(),
        flavour_text: node.flavour_text.clone(),
        unlock_ascendancy: node
            .unlock_ascendancy
            .clone()
            .filter(|_| !node.unlock_nodes.is_empty()),
        unlock_nodes: node.unlock_nodes.clone(),
        is_expansion_socket: tree.game == Game::Poe1
            && expansion_socket_max_size(node.id).is_some(),
        contain_jewel_socket: node.contain_jewel_socket,
        variant_requirement: node.variant_requirement,
        choice: None,
    }
}

/// Builds the graph. Nodes without a group (proxy nodes) are left out, with their edges.
/// Edges from a class start directly into an ascendancy are omitted because ascendancies are
/// disconnected from the main tree's starting point.
#[must_use]
pub(crate) fn tree_graph_view(tree: &PassiveTreeData) -> TreeGraphView {
    let groups: HashMap<u32, &TreeGroup> = tree.groups.iter().map(|g| (g.id, g)).collect();
    let mut visible_groups: HashSet<u32> = HashSet::new();
    let nodes: Vec<TreeNodeView> = tree
        .nodes
        .iter()
        .filter_map(|node| {
            if tree.game == Game::Poe1 && is_child_expansion_socket(node.id) {
                return None;
            }
            let group_id = node.group_id?;
            let group = groups.get(&group_id)?;
            visible_groups.insert(group_id);
            Some(node_view(tree, group, node))
        })
        .collect();
    let positioned: HashSet<u32> = nodes.iter().map(|n| n.id).collect();
    let by_id: HashMap<u32, &TreeNode> = tree.nodes.iter().map(|n| (n.id, n)).collect();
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
        .filter(|(a, b)| {
            by_id
                .get(a)
                .zip(by_id.get(b))
                .is_some_and(|(first, second)| !is_class_to_ascendancy_edge(first, second))
        })
        .map(|(a, b)| [a.min(b), a.max(b)])
        .collect();
    edges.sort_unstable();
    edges.dedup();
    let arcs = edges
        .iter()
        .filter_map(|[a, b]| edge_arc(tree.game, &groups, by_id.get(a)?, by_id.get(b)?))
        .collect();
    let group_backgrounds = collect_group_backgrounds(tree, &visible_groups);
    let class_backgrounds = collect_class_backgrounds(tree);
    TreeGraphView {
        version: tree.tree_version.clone(),
        nodes,
        edges,
        arcs,
        group_backgrounds,
        class_backgrounds,
        image_nodes: image_node_views(tree, &groups),
        ascendancies: ascendancy_views(tree),
        tattoo_groups: Vec::new(),
        jewel_radii: Vec::new(),
        attribute_options: Vec::new(),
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
        let Some(bundle) = state.bundle(game) else {
            return Ok(None);
        };
        let tree = bundle
            .tree_for_version(spec_version)
            .map_err(|err| err.to_string())?;
        let mut graph = tree_graph_view(tree);
        graph.jewel_radii = jewel_radii(bundle);
        add_node_choices(&mut graph, tree, bundle);
        add_text_tooltips(&mut graph.nodes, bundle);
        Ok(Some(graph))
    }
}

#[tauri::command]
pub(crate) async fn get_tree_viewport_data(
    game: Game,
    state: State<'_, DesktopState>,
) -> Result<Option<TreeGraphView>, String> {
    run_blocking(state, move |desktop| desktop.tree_viewport_data(game)).await
}
