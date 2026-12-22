//! The passive tree as the paths of a build see it: the graph with the cluster jewels and the
//! node choices of the build, and the allocated nodes that paths start from. A click on a node
//! in the Tree tab and the `allocate_nodes` edit of agents find their paths here.

use pob_build::{BuildError, GameData, PassiveTreeAnnotations, passive_tree_annotations};
use pob_core::build_xml::BuildDocument;
use pob_data_gen::tree::PassiveTreeData;
use pob_tree_model::geometry::Point;
use pob_tree_model::layout::{ClusterGraph, GraphNode, NodeStyle, NodeTextOverride, TreeGraph};
use pob_tree_model::overlay::WeaponSetNodes;
use pob_tree_model::path::{PathFinder, UnconnectedNodes};
use pob_tree_model::scene::NodeSet;

use super::cluster::{ClusterGraphView, cluster_graph_view};
use super::nodes::{TreeNodeKind, TreeNodeView};
use crate::views::BuildView;
use crate::views::build::{all_weapon_set_nodes, allocated_nodes};
use crate::views::override_views::{NodeOverrideView, node_overrides};

/// What the paths of a build read from it.
#[derive(Debug, Clone, Copy)]
pub struct PathSources<'a> {
    /// The allocated nodes of the active spec.
    pub allocated: &'a [u32],
    /// The mounted cluster jewel nodes.
    pub cluster: &'a ClusterGraphView,
    /// The nodes that a choice of the build replaces.
    pub overrides: &'a [NodeOverrideView],
    /// The nodes of each weapon set (`[set1, set2, set3]`).
    pub weapon_set_nodes: &'a [Vec<u32>; 3],
    /// The annotations of the tree. `None` before the build is calculated.
    pub annotations: Option<&'a PassiveTreeAnnotations>,
}

impl<'a> PathSources<'a> {
    /// The sources in the view of a build.
    #[must_use]
    pub fn of(build: &'a BuildView) -> Self {
        Self {
            allocated: &build.allocated_nodes,
            cluster: &build.cluster_graph,
            overrides: &build.node_overrides,
            weapon_set_nodes: &build.weapon_set_nodes,
            annotations: build.evaluated.then_some(&build.tree_annotations),
        }
    }
}

/// The graph of a build and the marks of the build that its paths read.
#[derive(Debug)]
pub struct BuildPaths {
    /// The graph with the cluster jewels and the node choices of the build.
    pub graph: TreeGraph,
    /// The mounted cluster jewel nodes and edges.
    pub cluster: ClusterGraph,
    /// The allocated nodes.
    pub allocated: NodeSet,
    /// The nodes of each `PoE` 2 weapon set.
    pub weapon_sets: WeaponSetNodes,
    /// The nodes that jewels let the spec allocate without a path.
    pub unconnected: UnconnectedNodes,
}

impl BuildPaths {
    /// The paths of the build of `sources` through `base`, the graph of its tree version.
    #[must_use]
    pub fn new(base: &TreeGraph, sources: &PathSources<'_>) -> Self {
        let allocated: NodeSet = sources.allocated.iter().copied().collect();
        let cluster = ClusterGraph {
            nodes: sources.cluster.nodes.iter().map(cluster_node).collect(),
            edges: sources
                .cluster
                .edges
                .iter()
                .map(|&[from, to]| (from, to))
                .collect(),
        };
        let choices: Vec<NodeTextOverride> =
            sources.overrides.iter().map(node_text_override).collect();
        let graph = base
            .with_cluster(&cluster)
            .with_choices(&allocated, &choices);
        let unconnected = sources.annotations.map_or_default(|annotations| {
            annotations
                .unconnected_nodes
                .iter()
                .flat_map(|socket| socket.node_ids.iter().copied())
                .collect()
        });
        let unconnected = UnconnectedNodes::new(&graph, &allocated, unconnected);
        let set = |nodes: &Vec<u32>| nodes.iter().copied().collect();
        let [first, second, third] = sources.weapon_set_nodes;
        Self {
            graph,
            cluster,
            allocated,
            weapon_sets: WeaponSetNodes {
                first: set(first),
                second: set(second),
                third: set(third),
            },
            unconnected,
        }
    }

    /// The path finder of the build.
    #[must_use]
    pub fn finder(&self) -> PathFinder<'_> {
        PathFinder::new(
            &self.graph,
            &self.allocated,
            &self.weapon_sets,
            &self.unconnected,
        )
    }
}

/// The paths of the active spec of `doc` through `base`, the graph of `tree`.
///
/// # Errors
///
/// Returns an error if the annotations of the tree fail.
pub(crate) fn document_paths(
    doc: &BuildDocument,
    tree: &PassiveTreeData,
    game_data: &GameData,
    base: &TreeGraph,
) -> Result<BuildPaths, BuildError> {
    let allocated = allocated_nodes(doc);
    let cluster = cluster_graph_view(doc, Some(tree), Some(game_data));
    let overrides = node_overrides(doc, Some(tree), &game_data.data.tattoos);
    let weapon_set_nodes = all_weapon_set_nodes(doc);
    let annotations = passive_tree_annotations(doc, game_data)?;
    Ok(BuildPaths::new(
        base,
        &PathSources {
            allocated: &allocated,
            cluster: &cluster,
            overrides: &overrides,
            weapon_set_nodes: &weapon_set_nodes,
            annotations: Some(&annotations),
        },
    ))
}

const fn node_style(kind: TreeNodeKind) -> NodeStyle {
    match kind {
        TreeNodeKind::Normal => NodeStyle::Normal,
        TreeNodeKind::Notable => NodeStyle::Notable,
        TreeNodeKind::Keystone => NodeStyle::Keystone,
        TreeNodeKind::Mastery => NodeStyle::Mastery,
        TreeNodeKind::Socket => NodeStyle::Socket,
        TreeNodeKind::Start => NodeStyle::Start,
    }
}

/// The graph node of a mounted cluster jewel node or another node outside the tree data.
#[must_use]
pub fn cluster_node(view: &TreeNodeView) -> GraphNode {
    GraphNode {
        name: view.name.clone(),
        ascendancy_name: view.ascendancy_name.clone(),
        stats: view.stats.clone(),
        icon: view.icon.clone(),
        inactive_icon: view.inactive_icon.clone(),
        active_icon: view.active_icon.clone(),
        active_effect_image: view.active_effect_image.clone(),
        node_overlay: view.node_overlay.clone(),
        connection_art: view.connection_art.clone(),
        ..GraphNode::new(view.id, node_style(view.kind), Point::new(view.x, view.y))
    }
}

fn node_text_override(view: &NodeOverrideView) -> NodeTextOverride {
    NodeTextOverride {
        node_id: view.node_id,
        name: view.name.clone(),
        icon: view.icon.clone(),
        active_effect_image: view.active_effect_image.clone(),
        stats: view.stats.clone(),
        variant_effect_id: view.variant_effect_id,
    }
}
