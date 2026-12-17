//! Compact passive tree graph for the UI canvas.

mod ascendancies;
mod image_nodes;
#[cfg(test)]
mod node_choice_tests;
mod node_choices;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod viewport_tests;

use std::collections::{HashMap, HashSet};

use pob_app::{expansion_socket_max_size, is_child_expansion_socket, jewel_radii};
use pob_core::Game;
use pob_data_gen::game_data::JewelRadiusDef;
use pob_data_gen::tree::{NodeKind, PassiveTreeData, TreeGroup, TreeNode};
use serde::Serialize;
use tauri::State;

use self::ascendancies::{AscendancyView, ascendancy_views};
use self::image_nodes::{TreeImageNodeView, image_node_views};
use self::node_choices::TattooView;
use self::node_choices::add_node_choices;
use crate::{Workbench, run_blocking};
use pob_workbench::WorkbenchError;
#[cfg(test)]
pub(crate) use pob_workbench::views::passive_nodes::NodeChoice;
use pob_workbench::views::passive_nodes::{
    AttributeOptionView, MasteryEffectView, TreeNodeView, add_text_tooltips, node_position,
    orbit_position, orbit_radius,
};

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

fn tree_viewport_data(
    workbench: &Workbench,
    game: Game,
) -> Result<Option<TreeGraphView>, WorkbenchError> {
    workbench.with_game_tree(game, |bundle, tree| {
        let mut graph = tree_graph_view(tree);
        graph.jewel_radii = jewel_radii(bundle);
        add_node_choices(&mut graph, tree, bundle);
        add_text_tooltips(&mut graph.nodes, bundle);
        graph
    })
}

#[tauri::command]
pub(crate) async fn get_tree_viewport_data(
    game: Game,
    state: State<'_, Workbench>,
) -> Result<Option<TreeGraphView>, String> {
    run_blocking(state, move |desktop| tree_viewport_data(desktop, game)).await
}
