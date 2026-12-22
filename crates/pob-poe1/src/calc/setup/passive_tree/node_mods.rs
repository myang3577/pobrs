//! The modifiers of each passive node (`node.modList` and `node.finalModList` upstream).

use pob_core::build_xml::{NodeOverride, TreeSpec};
use pob_core::mod_db::{Mod, StoreState};
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::{NodeKind, PassiveTreeData, TreeNode};

use super::{Conquests, RadiusJewels};
use crate::mod_parser::ModParser;

/// Parses the stat lines of one passive node, or of the tattoo that replaces it.
pub(in crate::calc::setup) fn node_mods(
    node: &TreeNode,
    replaced: Option<&NodeOverride>,
    parser: &ModParser,
) -> Vec<Mod> {
    let source = format!("Tree:{}", node.name);
    if let Some(over) = replaced {
        // Tattoos replace the node text.
        return parser.parse_stats_strings(&over.lines, &source);
    }
    if matches!(node.kind, NodeKind::ClassStart | NodeKind::AscendancyStart) {
        return Vec::new();
    }
    parser.parse_stats_strings(&node.stats, &source)
}

/// The modifiers of a node of the spec after tattoos and timeless jewels (`node.modList`).
pub(in crate::calc::setup) fn spec_node_mods(
    node: &TreeNode,
    spec: &TreeSpec,
    conquests: &Conquests,
    data: &GameDataBundle,
    parser: &ModParser,
) -> Vec<Mod> {
    let replaced = spec.overrides.iter().find(|over| over.node_id == node.id);
    conquests.apply_node(
        data,
        node,
        node_mods(node, replaced, parser),
        replaced.is_some(),
        parser,
    )
}

/// The final modifiers of the allocated nodes, then of the unallocated nodes that a jewel in
/// range counts or changes (`node.finalModList`), with `true` for an allocated node. The radius
/// jewels count the nodes, so [`RadiusJewels::finish`] can run after.
pub(in crate::calc::setup) fn final_node_mods<'t>(
    (tree, spec): (&'t PassiveTreeData, &TreeSpec),
    radius: &mut RadiusJewels,
    (conquests, data, parser): (&Conquests, &GameDataBundle, &ModParser),
    state: &StoreState,
) -> Vec<(&'t TreeNode, bool, Vec<Mod>)> {
    let extra = radius.extra_nodes(|id| spec.nodes.contains(&id));
    let mut through_jewels = |node: &'t TreeNode, allocated: bool| {
        let mods = spec_node_mods(node, spec, conquests, data, parser);
        let is_tattoo = spec.overrides.iter().any(|over| over.node_id == node.id);
        let conquered = conquests.is_conquered(node.id);
        let mods = radius.apply_node(node, mods, allocated, is_tattoo, conquered, state);
        (node, allocated, mods)
    };
    let mut nodes: Vec<_> = spec
        .nodes
        .iter()
        .filter_map(|id| tree.node(*id))
        .map(|node| through_jewels(node, true))
        .collect();
    // Unallocated nodes in range only count towards the jewels. Timeless jewels still conquer
    // them, so a jewel that grants unallocated nodes sees the conquered stats.
    nodes.extend(
        extra
            .into_iter()
            .filter_map(|id| tree.node(id))
            .map(|node| through_jewels(node, false)),
    );
    nodes
}
