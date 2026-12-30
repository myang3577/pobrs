//! The passives of a tree that share an entry.

use pob_data_gen::tree::{PassiveTreeData, TreeNode};

use super::passive_kind;

/// The stats of `node`, and the names and the stats of its options.
pub(in crate::database) fn lines_with_options(node: &TreeNode) -> impl Iterator<Item = &String> {
    let options = node.variants.iter();
    let options = options.flat_map(|option| std::iter::once(&option.name).chain(&option.stats));
    node.stats.iter().chain(options)
}

/// The passives of which a player can allocate one after the passive `node`. Empty for a passive
/// without such a choice.
pub(in crate::database) fn option_nodes<'a>(
    tree: &'a PassiveTreeData,
    node: &'a TreeNode,
) -> impl Iterator<Item = &'a TreeNode> {
    let linked = tree.nodes.iter().filter(|_| node.multiple_choice);
    linked.filter(|other| {
        other.multiple_choice_option
            && (node.out_edges.contains(&other.id) || other.out_edges.contains(&node.id))
    })
}

/// What the passives of one entry have in common.
#[derive(Debug, PartialEq, Eq, Hash)]
pub(in crate::database) struct PassiveText<'a> {
    pub(super) name: &'a str,
    pub(super) kind: &'static str,
    pub(super) ascendancy: Option<&'a str>,
    /// The text that a search finds.
    pub(super) lines: Vec<String>,
}

impl<'a> PassiveText<'a> {
    pub(in crate::database) fn of(tree: &'a PassiveTreeData, node: &'a TreeNode) -> Self {
        let effects = node.mastery_effect_ids.iter();
        let effects = effects.filter_map(|&id| tree.mastery_effect_stats(id));
        let options = option_nodes(tree, node).map(|option| &option.name);
        let lines = lines_with_options(node).chain(effects.flatten());
        Self {
            name: &node.name,
            kind: passive_kind(node),
            ascendancy: node.ascendancy_name.as_deref(),
            lines: lines.chain(options).cloned().collect(),
        }
    }
}
