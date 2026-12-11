//! Passive nodes of the active tree spec that a choice of the user replaces.

use pob_app::{PassiveAttribute, is_attribute_node};
use pob_core::build_xml::{BuildDocument, NodeOverride, TreeSpec};
use pob_data_gen::tree::{PassiveTreeData, TreeNode};
use serde::Serialize;

use super::active_tree_spec;

/// The text and art that a node shows instead of its own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NodeOverrideView {
    /// Replaced passive node ID.
    pub node_id: u32,
    /// Display name.
    pub name: String,
    /// Node icon path.
    pub icon: Option<String>,
    /// Background effect art of an allocated node.
    pub active_effect_image: Option<String>,
    /// Stat lines.
    pub stats: Vec<String>,
}

const fn attribute_icon(attribute: PassiveAttribute) -> &'static str {
    match attribute {
        PassiveAttribute::Strength => "Art/2DArt/SkillIcons/passives/plusstrength.dds",
        PassiveAttribute::Dexterity => "Art/2DArt/SkillIcons/passives/plusdexterity.dds",
        PassiveAttribute::Intelligence => "Art/2DArt/SkillIcons/passives/plusintelligence.dds",
    }
}

fn attribute_view(spec: &TreeSpec, node: &TreeNode) -> Option<NodeOverrideView> {
    if !is_attribute_node(node) {
        return None;
    }
    let attribute = PassiveAttribute::chosen(spec, node.id)?;
    Some(NodeOverrideView {
        node_id: node.id,
        name: attribute.name().to_owned(),
        icon: Some(attribute_icon(attribute).to_owned()),
        active_effect_image: None,
        stats: node
            .stats
            .iter()
            .map(|line| line.replace("any Attribute", attribute.name()))
            .collect(),
    })
}

fn override_view(node: &NodeOverride) -> NodeOverrideView {
    NodeOverrideView {
        node_id: node.node_id,
        name: node.name.clone().unwrap_or_default(),
        icon: node.icon.clone(),
        active_effect_image: node.active_effect_image.clone(),
        stats: node.lines.clone(),
    }
}

/// The replaced nodes of the active spec: tattoos and runegrafts (`PoE` 1), and attribute nodes
/// (`PoE` 2).
pub(super) fn node_overrides(
    doc: &BuildDocument,
    tree: Option<&PassiveTreeData>,
) -> Vec<NodeOverrideView> {
    let Some(spec) = active_tree_spec(doc) else {
        return Vec::new();
    };
    let attributes = tree
        .into_iter()
        .flat_map(|tree| &tree.nodes)
        .filter_map(|node| attribute_view(spec, node));
    spec.overrides
        .iter()
        .map(override_view)
        .chain(attributes)
        .collect()
}
