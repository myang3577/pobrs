//! The passive tree of a build.

use pob_data_gen::tree::{PassiveTreeData, TreeNode};
use pob_session::BuildView;
use schemars::JsonSchema;
use serde::Serialize;

use super::build::Points;
use super::{NamedSet, SessionRead, ToolError, ToolResult, Tools, serde_name};

/// The active passive tree spec of a build.
#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct PassiveTree {
    /// 1-based index of the active tree spec.
    pub(crate) active_spec: u32,
    /// Tree specs. The `id` of a spec is its 1-based index.
    pub(crate) specs: Vec<NamedSet>,
    /// Passive tree version of the active spec.
    pub(crate) tree_version: String,
    /// Class.
    pub(crate) class: Option<String>,
    /// Ascendancy.
    pub(crate) ascendancy: Option<String>,
    /// Allocated and available passive points.
    pub(crate) points: Points,
    /// Allocated nodes.
    pub(crate) nodes: Vec<Node>,
    /// Allocated jewel sockets and their jewels.
    pub(crate) jewel_sockets: Vec<JewelSocket>,
}

/// A passive tree node.
#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct Node {
    /// ID of the node.
    pub(crate) id: u32,
    /// Name of the node.
    pub(crate) name: String,
    /// Kind: `normal`, `notable`, `keystone`, `mastery`, `jewel_socket`, `class_start`, or
    /// `ascendancy_start`.
    pub(crate) kind: String,
    /// Ascendancy of the node.
    pub(crate) ascendancy: Option<String>,
    /// Stat lines of the node, or of the selected effect of a mastery.
    pub(crate) stats: Vec<String>,
}

/// An allocated jewel socket.
#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct JewelSocket {
    /// ID of the socket node.
    pub(crate) node_id: u32,
    /// ID of the socketed item. `null` when the socket is empty.
    pub(crate) item_id: Option<u32>,
    /// Name of the socketed item.
    pub(crate) item_name: Option<String>,
}

impl Tools {
    /// The active passive tree spec of the build of the session `id`.
    pub(crate) fn get_tree(&self, id: &str) -> ToolResult<SessionRead<PassiveTree>> {
        self.read_view(id, |session, view| {
            session
                .with_game_tree(view.game, |_, tree| tree_of(&view, tree))?
                .ok_or(ToolError::NoGameData(view.game))
        })
    }
}

fn tree_of(view: &BuildView, tree: &PassiveTreeData) -> PassiveTree {
    let counts = &view.allocation_counts;
    PassiveTree {
        active_spec: view.sets.active_spec,
        specs: view
            .sets
            .tree_specs
            .iter()
            .map(|spec| NamedSet {
                id: spec.id,
                title: spec.title.clone(),
            })
            .collect(),
        tree_version: tree.tree_version.clone(),
        class: view.class_name.clone(),
        ascendancy: view.ascend_class_name.clone(),
        points: Points {
            passive: counts.points,
            passive_max: counts.max_points,
            ascendancy: counts.ascendancy,
            ascendancy_max: counts.max_ascendancy,
        },
        nodes: view
            .allocated_nodes
            .iter()
            .filter_map(|id| tree.node(*id))
            .map(|node| self::node(view, tree, node))
            .collect(),
        jewel_sockets: view
            .jewel_sockets
            .iter()
            .map(|socket| JewelSocket {
                node_id: socket.node_id,
                item_id: socket.item_id,
                item_name: socket.item_title.clone(),
            })
            .collect(),
    }
}

fn node(view: &BuildView, tree: &PassiveTreeData, node: &TreeNode) -> Node {
    let mastery_stats = view
        .mastery_effects
        .get(&node.id)
        .and_then(|effect| tree.mastery_effect_stats(*effect));
    Node {
        id: node.id,
        name: node.name.clone(),
        kind: serde_name(&node.kind),
        ascendancy: node.ascendancy_name.clone(),
        stats: mastery_stats.map_or_else(|| node.stats.clone(), <[String]>::to_vec),
    }
}
