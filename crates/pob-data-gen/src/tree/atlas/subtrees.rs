//! The trees of a `PoE 2` Atlas: the main tree and the mechanic sub-trees, each with its own start
//! node and point budget, and the Atlas data of each node.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::super::PassiveTreeData;

/// A mechanic sub-tree of the `PoE 2` Atlas (`AtlasPassiveSkillSubTrees`), such as Breach.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AtlasSubtree {
    /// Table ID, for example `Incursion`.
    pub id: String,
    /// Display name, for example `Atziri's Temple`.
    pub name: String,
    /// Start node of the sub-tree. A build always holds it, and it costs no point.
    pub start_node: u32,
    /// Point budget: the number of nodes of the sub-tree that cost a point.
    pub points: u32,
    /// Sprite name of the background art in the `subtreeBackground` category of the Atlas art.
    pub background: String,
    /// Offset of the background art (`IllustrationX`, `IllustrationY`) from the start node.
    pub illustration_offset: [f64; 2],
    /// Scale of the background art in world units per art pixel.
    pub background_scale: f64,
    /// How a player earns points in the sub-tree.
    pub point_source: String,
}

/// The Atlas data of a `PoE 2` node that [`super::super::TreeNode`] does not hold.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AtlasNodeInfo {
    /// Start node of the tree that holds the node: the main start node or the start node of a
    /// sub-tree.
    pub root: u32,
    /// Lowest area level that the node applies to, for example `70`. `None` for every area.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub area_level: Option<u32>,
    /// Game requirement that unlocks the node, for example `Requires defeating the Breach Pinnacle
    /// Boss`. The planner shows it and does not enforce it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub requirement: Option<String>,
}

/// A tree of an Atlas with its start node and point budget.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AtlasRoot<'a> {
    /// Start node of the tree.
    pub start_node: u32,
    /// Point budget of the tree.
    pub points: u32,
    /// The sub-tree, or `None` for the main tree.
    pub subtree: Option<&'a AtlasSubtree>,
}

pub(super) fn validate_subtrees(
    tree: &PassiveTreeData,
    main_start: u32,
    subtrees: &[AtlasSubtree],
) -> Result<(), String> {
    let mut ids = BTreeSet::new();
    let mut starts = BTreeSet::from([main_start]);
    for subtree in subtrees {
        if !ids.insert(subtree.id.as_str()) {
            return Err(format!("duplicate atlas sub-tree {}", subtree.id));
        }
        if tree.node(subtree.start_node).is_none() || !starts.insert(subtree.start_node) {
            return Err(format!(
                "atlas sub-tree {} has an unknown or shared start node {}",
                subtree.id, subtree.start_node
            ));
        }
        if subtree.points == 0 {
            return Err(format!("atlas sub-tree {} has no points", subtree.id));
        }
        let [x, y] = subtree.illustration_offset;
        let finite = x.is_finite() && y.is_finite() && subtree.background_scale.is_finite();
        if !finite || subtree.background_scale <= 0.0 {
            return Err(format!(
                "atlas sub-tree {} has an invalid background placement",
                subtree.id
            ));
        }
    }
    Ok(())
}

/// Checks that the node data covers every node of the tree (or none) and that each root is a start
/// node that belongs to its own tree.
pub(super) fn validate_node_info(
    tree: &PassiveTreeData,
    roots: &BTreeSet<u32>,
    node_info: &BTreeMap<u32, AtlasNodeInfo>,
) -> Result<(), String> {
    if node_info.is_empty() {
        return Ok(());
    }
    if let Some(node) = tree.nodes.iter().find(|n| !node_info.contains_key(&n.id)) {
        return Err(format!("atlas node {} has no atlas node data", node.id));
    }
    for (&id, info) in node_info {
        if tree.node(id).is_none() {
            return Err(format!("atlas node data names unknown node {id}"));
        }
        if !roots.contains(&info.root) {
            return Err(format!(
                "atlas node {id} belongs to {}, which is not a tree start node",
                info.root
            ));
        }
        if roots.contains(&id) && info.root != id {
            return Err(format!("atlas start node {id} belongs to another tree"));
        }
    }
    Ok(())
}
