//! Passive nodes of the active tree spec that a choice of the user replaces.

use pob_app::{PassiveAttribute, is_attribute_node};
use pob_core::build_xml::{BuildDocument, NodeOverride, TreeSpec, VariantOverride};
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
    /// Effect ID of the chosen variant of a multiple-choice variant node (`PoE` 2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variant_effect_id: Option<u32>,
}

/// The attribute option that the spec chose for an attribute node. An option that the allocated
/// nodes do not unlock has no effect, so the node shows its own text.
fn attribute_view(
    spec: &TreeSpec,
    tree: &PassiveTreeData,
    node: &TreeNode,
) -> Option<NodeOverrideView> {
    if !is_attribute_node(node) {
        return None;
    }
    let attribute = PassiveAttribute::chosen(spec, node.id)?;
    let option = tree
        .attribute_option(attribute.name())
        .filter(|option| option.is_unlocked(&spec.nodes))?;
    Some(NodeOverrideView {
        node_id: node.id,
        name: option.name.clone(),
        icon: option.icon.clone(),
        active_effect_image: None,
        stats: option.stats.clone(),
        variant_effect_id: None,
    })
}

/// The variant that the spec chose for a multiple-choice variant node.
fn variant_view(tree: &PassiveTreeData, choice: &VariantOverride) -> Option<NodeOverrideView> {
    let node = tree.node(choice.node_id)?;
    let variant = node.variant(choice.effect_id)?;
    Some(NodeOverrideView {
        node_id: node.id,
        name: variant.name.clone(),
        icon: variant.icon.clone().or_else(|| node.icon.clone()),
        active_effect_image: node.active_effect_image.clone(),
        stats: variant.stats.clone(),
        variant_effect_id: Some(variant.effect_id),
    })
}

fn override_view(node: &NodeOverride) -> NodeOverrideView {
    NodeOverrideView {
        node_id: node.node_id,
        name: node.name.clone().unwrap_or_default(),
        icon: node.icon.clone(),
        active_effect_image: node.active_effect_image.clone(),
        stats: node.lines.clone(),
        variant_effect_id: None,
    }
}

/// The replaced nodes of the active spec: tattoos and runegrafts (`PoE` 1), and attribute and
/// variant nodes (`PoE` 2).
pub(super) fn node_overrides(
    doc: &BuildDocument,
    tree: Option<&PassiveTreeData>,
) -> Vec<NodeOverrideView> {
    let Some(spec) = active_tree_spec(doc) else {
        return Vec::new();
    };
    let attributes = tree.into_iter().flat_map(|tree| {
        tree.nodes
            .iter()
            .filter_map(|node| attribute_view(spec, tree, node))
    });
    let variants = tree.into_iter().flat_map(|tree| {
        spec.variant_overrides
            .iter()
            .filter_map(|choice| variant_view(tree, choice))
    });
    spec.overrides
        .iter()
        .map(override_view)
        .chain(attributes)
        .chain(variants)
        .collect()
}
