//! Choices that `PoE` 2 passive nodes offer: the options of the attribute nodes and the variants
//! of the multiple-choice variant nodes.

use serde::{Deserialize, Serialize};

use super::{PassiveTreeData, TreeNode};

/// One choice of a multiple-choice variant node.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeVariant {
    /// Effect ID that a build saves for the choice (`VariantOverride effectId`).
    pub effect_id: u32,
    /// Display name of the node with this choice. Empty when the choice keeps the node name
    /// (`PoE 1` Atlas choice nodes).
    pub name: String,
    /// Stat lines of the node with this choice.
    pub stats: Vec<String>,
    /// Icon path.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// Reminder lines shown under the choice stats in the tooltip.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reminder_text: Vec<String>,
}

/// The variant of a multiple-choice node that a node needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct VariantRequirement {
    /// The multiple-choice variant node.
    pub node_id: u32,
    /// The effect that must be chosen on that node. `None` for a preview node, which shows only
    /// while the node has no chosen variant and which a build cannot allocate.
    pub effect_id: Option<u32>,
}

/// An option of the `PoE` 2 attribute nodes, for example `Strength`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttributeOption {
    /// Display name, which the build saves (`dn`).
    pub name: String,
    /// Stat lines that replace those of the node.
    pub stats: Vec<String>,
    /// Nodes of which one must be allocated to choose the option. Empty when every build can
    /// choose it.
    pub unlocked_by: Vec<u32>,
    /// Icon path.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
}

impl AttributeOption {
    /// Whether a build with the `allocated` nodes can choose the option.
    #[must_use]
    pub fn is_unlocked(&self, allocated: &[u32]) -> bool {
        self.unlocked_by.is_empty() || self.unlocked_by.iter().any(|id| allocated.contains(id))
    }
}

impl PassiveTreeData {
    /// The attribute option with the display name `name`.
    #[must_use]
    pub fn attribute_option(&self, name: &str) -> Option<&AttributeOption> {
        self.attribute_options
            .iter()
            .find(|option| option.name == name)
    }
}

impl TreeNode {
    /// The variant with the effect ID `effect_id`.
    #[must_use]
    pub fn variant(&self, effect_id: u32) -> Option<&NodeVariant> {
        self.variants
            .iter()
            .find(|variant| variant.effect_id == effect_id)
    }

    /// The 1-based index of the variant with `effect_id`, matching upstream `variantIndex`.
    #[must_use]
    pub fn variant_index(&self, effect_id: u32) -> Option<usize> {
        self.variants
            .iter()
            .position(|variant| variant.effect_id == effect_id)
            .map(|index| index + 1)
    }
}

/// The first node whose variant requirement names a node that is not a variant node, or an effect
/// that the node does not offer.
pub(super) fn unknown_variant_requirement(tree: &PassiveTreeData) -> Option<u32> {
    tree.nodes.iter().find_map(|node| {
        let requirement = node.variant_requirement?;
        let parent = tree.node(requirement.node_id);
        let known = parent.is_some_and(|parent| {
            !parent.variants.is_empty()
                && requirement
                    .effect_id
                    .is_none_or(|effect| parent.variant(effect).is_some())
        });
        (!known).then_some(node.id)
    })
}
