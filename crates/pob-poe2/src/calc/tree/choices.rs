//! The choices of a spec that replace passive nodes: the attribute options of the attribute nodes
//! (`PassiveSpec:SwitchAttributeNode`) and the variants of the multiple-choice variant nodes
//! (`PassiveSpec:SwitchVariantNode`).

use pob_core::build_xml::TreeSpec;
use pob_data_gen::tree::{AttributeOption, NodeVariant, PassiveTreeData, TreeNode};

use super::ANY_ATTRIBUTE;

/// Whether the build chooses an attribute option for `node`.
pub(super) fn is_attribute_node(node: &TreeNode) -> bool {
    node.stats.iter().any(|line| line.contains(ANY_ATTRIBUTE))
}

/// The name of the attribute option that the override lists of `spec` choose for `node_id`.
fn chosen_attribute(spec: &TreeSpec, node_id: u32) -> Option<&str> {
    spec.attribute_overrides.iter().find_map(|entry| {
        let listed = [
            ("Strength", &entry.str_nodes),
            ("Dexterity", &entry.dex_nodes),
            ("Intelligence", &entry.int_nodes),
        ]
        .into_iter()
        .find_map(|(name, ids)| ids.contains(&node_id).then_some(name));
        listed.or_else(|| {
            let other = entry.others.iter().find(|other| other.node_id == node_id);
            other.map(|other| other.name.as_str())
        })
    })
}

/// The attribute option that replaces an attribute node. An option that needs a node that the
/// spec does not allocate has no effect, as upstream drops it (`BuildAllDependsAndPaths`).
pub(super) fn attribute_option<'a>(
    spec: &TreeSpec,
    tree: &'a PassiveTreeData,
    node: &TreeNode,
) -> Option<&'a AttributeOption> {
    let option = tree.attribute_option(chosen_attribute(spec, node.id)?)?;
    option.is_unlocked(&spec.nodes).then_some(option)
}

/// The chosen variant of a multiple-choice variant node.
pub(super) fn chosen_variant<'a>(spec: &TreeSpec, node: &'a TreeNode) -> Option<&'a NodeVariant> {
    let chosen = spec
        .variant_overrides
        .iter()
        .find(|entry| entry.node_id == node.id)?;
    node.variant(chosen.effect_id)
}

/// Whether an allocated node has an effect. A node that needs a variant counts only while its
/// variant node is allocated with that variant. A preview node never counts, as upstream
/// unallocates it (`BuildAllDependsAndPaths`).
pub(super) fn counts(spec: &TreeSpec, tree: &PassiveTreeData, node: &TreeNode) -> bool {
    let Some(requirement) = node.variant_requirement else {
        return true;
    };
    let chosen = spec
        .nodes
        .contains(&requirement.node_id)
        .then(|| tree.node(requirement.node_id))
        .flatten()
        .and_then(|parent| chosen_variant(spec, parent));
    requirement
        .effect_id
        .is_some_and(|effect| chosen.is_some_and(|variant| variant.effect_id == effect))
}
