//! The choices of the user on nodes: the text and art of a chosen option, and the nodes of
//! multiple-choice variants.

use rustc_hash::{FxHashMap, FxHashSet};

use super::{GraphNode, TreeGraph};

/// A node that shows a choice of the user instead of its own text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodeTextOverride {
    /// The node.
    pub node_id: u32,
    /// Display name.
    pub name: String,
    /// Icon path. The node keeps its icons when absent.
    pub icon: Option<String>,
    /// Art behind the allocated node. The node keeps its art when absent.
    pub active_effect_image: Option<String>,
    /// Stat lines.
    pub stats: Vec<String>,
    /// The chosen variant of a multiple-choice variant node (`PoE` 2).
    pub variant_effect_id: Option<u32>,
}

fn overridden(node: &GraphNode, choice: &NodeTextOverride) -> GraphNode {
    let mut node = node.clone();
    if let Some(effect_id) = choice.variant_effect_id {
        node.variant_index = node
            .variants
            .iter()
            .position(|variant| variant.effect_id == effect_id)
            .map(|index| index + 1);
    }
    node.name.clone_from(&choice.name);
    node.stats.clone_from(&choice.stats);
    node.variants.clear();
    if let Some(icon) = &choice.icon {
        node.icon = Some(icon.clone());
        node.active_icon = Some(icon.clone());
        node.inactive_icon = Some(icon.clone());
    }
    if let Some(image) = &choice.active_effect_image {
        node.active_effect_image = Some(image.clone());
    }
    node
}

/// Whether a node shows: it needs no variant, or its variant node is allocated with the variant
/// that it needs. A preview node shows while its variant node has no variant
/// (`PassiveSpec:IsNodeVariantVisible`).
fn is_variant_visible(
    node: &GraphNode,
    allocated: &FxHashSet<u32>,
    chosen: &FxHashMap<u32, u32>,
) -> bool {
    let Some(requirement) = &node.variant_requirement else {
        return true;
    };
    if !allocated.contains(&requirement.node_id) {
        return requirement.effect_id.is_none();
    }
    match chosen.get(&requirement.node_id) {
        Some(&effect) => requirement.effect_id == Some(effect),
        None => requirement.effect_id.is_none(),
    }
}

impl TreeGraph {
    /// The graph as the build shows it: without the nodes, and their edges, of variants that
    /// the build did not choose (`PassiveTreeView.lua`), and with the text and art of the
    /// `choices` of the user.
    #[must_use]
    pub fn with_choices(&self, allocated: &FxHashSet<u32>, choices: &[NodeTextOverride]) -> Self {
        let by_id: FxHashMap<u32, &NodeTextOverride> = choices
            .iter()
            .map(|choice| (choice.node_id, choice))
            .collect();
        let chosen: FxHashMap<u32, u32> = choices
            .iter()
            .filter_map(|choice| Some((choice.node_id, choice.variant_effect_id?)))
            .collect();
        let hidden: FxHashSet<u32> = self
            .nodes
            .iter()
            .filter(|node| !is_variant_visible(node, allocated, &chosen))
            .map(|node| node.id)
            .collect();
        let nodes = self
            .nodes
            .iter()
            .filter(|node| !hidden.contains(&node.id))
            .map(|node| match by_id.get(&node.id) {
                Some(choice) => overridden(node, choice),
                None => node.clone(),
            })
            .collect();
        let edges = self
            .edges
            .iter()
            .filter(|edge| !hidden.contains(&edge.from) && !hidden.contains(&edge.to))
            .copied()
            .collect();
        Self::with_parts(self.game, nodes, edges, self.art.clone())
    }
}
