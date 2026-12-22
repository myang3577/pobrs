//! Passive nodes of the active tree spec that a choice of the user replaces.

use pob_build::{PassiveAttribute, is_attribute_node};
use pob_core::build_xml::{BuildDocument, NodeOverride, TreeSpec, VariantOverride};
use pob_data_gen::game_data::TattooDef;
use pob_data_gen::tree::{PassiveTreeData, TreeNode};

use pob_build::active_spec;

/// The text and art that a node shows instead of its own.
#[derive(Debug, Clone, PartialEq, Eq)]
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
    pub variant_effect_id: Option<u32>,
    /// Whether the override is a runegraft (`PoE` 1).
    pub runegraft: bool,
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
        runegraft: false,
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
        runegraft: false,
    })
}

/// A tattoo or runegraft override. The saved name finds its tattoo in `tattoos`.
fn override_view(node: &NodeOverride, tattoos: &[TattooDef]) -> NodeOverrideView {
    let name = node.name.clone().unwrap_or_default();
    let runegraft = tattoos
        .iter()
        .find(|tattoo| tattoo.name == name)
        .is_some_and(TattooDef::is_runegraft);
    NodeOverrideView {
        node_id: node.node_id,
        name,
        icon: node.icon.clone(),
        active_effect_image: node.active_effect_image.clone(),
        stats: node.lines.clone(),
        variant_effect_id: None,
        runegraft,
    }
}

/// The replaced nodes of the active spec: tattoos and runegrafts (`PoE` 1), and attribute and
/// variant nodes (`PoE` 2).
pub(super) fn node_overrides(
    doc: &BuildDocument,
    tree: Option<&PassiveTreeData>,
    tattoos: &[TattooDef],
) -> Vec<NodeOverrideView> {
    let Some(spec) = active_spec(doc) else {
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
        .map(|node| override_view(node, tattoos))
        .chain(attributes)
        .chain(variants)
        .collect()
}

#[cfg(test)]
mod tests {
    use pob_core::build_xml::{NodeOverride, Unmodeled};
    use pob_data_gen::game_data::TattooDef;

    use super::override_view;

    fn tattoo(name: &str, override_type: &str) -> TattooDef {
        TattooDef {
            name: name.to_owned(),
            icon: String::new(),
            active_effect_image: String::new(),
            stats: Vec::new(),
            target_type: "Mastery".to_owned(),
            target_value: String::new(),
            min_connected: 0,
            legacy: false,
            override_type: override_type.to_owned(),
        }
    }

    /// The exported `override_type` of the saved tattoo, not its name, marks a runegraft.
    #[test]
    fn runegrafts_come_from_the_tattoo_override_type() {
        let node = |name: &str| NodeOverride {
            node_id: 1,
            name: Some(name.to_owned()),
            icon: None,
            active_effect_image: None,
            lines: Vec::new(),
            unmodeled: Unmodeled::default(),
        };
        let tattoos = [
            tattoo("Runegraft of Time", "AlternateMastery"),
            tattoo("Runegraft Tattoo", "UnknownTattoo"),
        ];
        assert!(override_view(&node("Runegraft of Time"), &tattoos).runegraft);
        assert!(!override_view(&node("Runegraft Tattoo"), &tattoos).runegraft);
        assert!(!override_view(&node("Runegraft of Time"), &[]).runegraft);
    }
}
