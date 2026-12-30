//! The views of the passives of an Atlas tree.

use pob_data_gen::tree::atlas::{AtlasNodeInfo, AtlasTreeData};
use pob_data_gen::tree::{NodeVariant, TreeNode};

use super::nodes::{NodeChoice, NodeVariantView, TreeNodeView, tree_node_view};

/// Display name of one tree of a multi-tree Atlas (`"Core"` for the main tree).
#[must_use]
pub fn atlas_tree_name(name: Option<&str>) -> &str {
    name.unwrap_or("Core")
}

/// The view of `node` of the Atlas `tree` at the tree position `position`, with its choice and its
/// unlock lines.
#[must_use]
pub fn atlas_node_view(
    tree: &AtlasTreeData,
    node: &TreeNode,
    position: (f64, f64),
) -> TreeNodeView {
    let mut view = tree_node_view(&tree.tree, node, position);
    let unlock = tree.node_info.get(&node.id).map_or_default(unlock_lines);
    view.choice = choice_of(node, &unlock);
    view.reminder_text.extend(unlock);
    view
}

/// The lines of the area levels that a `PoE` 2 Atlas node applies to and of the game
/// requirement that unlocks it. The planner shows them and does not enforce them.
fn unlock_lines(info: &AtlasNodeInfo) -> Vec<String> {
    let area_level = info
        .area_level
        .map(|level| format!("Applies to Level {level}+ Areas"));
    area_level
        .into_iter()
        .chain(info.requirement.clone())
        .collect()
}

/// The options of a choice node. An option without a name keeps the name of the node. The
/// reminder lines of an option replace those of the node, and the `unlock` lines of the node
/// follow them.
fn choice_of(node: &TreeNode, unlock: &[String]) -> Option<NodeChoice> {
    let option = |variant: &NodeVariant| NodeVariantView {
        effect_id: variant.effect_id,
        name: if variant.name.is_empty() {
            node.name.clone()
        } else {
            variant.name.clone()
        },
        stats: variant.stats.clone(),
        reminder_text: [variant.reminder_text.as_slice(), unlock].concat(),
        unsupported_lines: Vec::new(),
    };
    (!node.variants.is_empty()).then(|| NodeChoice::Variant {
        variants: node.variants.iter().map(option).collect(),
    })
}
