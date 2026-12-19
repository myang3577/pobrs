//! The views of the passive tree nodes: their tooltips, the choices that they offer, and the
//! nodes of mounted cluster jewels.

#[cfg(test)]
pub(crate) mod annotation_tests;
pub mod cluster;
/// Socketed jewel views.
pub mod jewels;
#[cfg(test)]
mod node_choice_tests;
mod node_choices;
pub mod nodes;
/// Passive node overrides.
pub mod overrides;

use pob_build::GameData;
use pob_data_gen::tree::PassiveTreeData;

pub use self::node_choices::TattooView;
use self::node_choices::add_node_choices;
use self::nodes::{AttributeOptionView, TreeNodeView, add_text_tooltips, tree_node_view};

/// The tooltip and choice views of the shown nodes of a tree.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TreeNodeViews {
    /// The node views, in the order of the shown nodes.
    pub nodes: Vec<TreeNodeView>,
    /// The different lists of tattoos and runegrafts that nodes accept (`PoE` 1).
    pub tattoo_groups: Vec<Vec<TattooView>>,
    /// The options of the attribute nodes, in upstream order (`PoE` 2).
    pub attribute_options: Vec<AttributeOptionView>,
}

/// The views of the `shown` nodes of `tree`, each a node id and its tree position. Ids that
/// `tree` does not have are left out.
#[must_use]
pub fn tree_node_views(
    tree: &PassiveTreeData,
    game_data: &GameData,
    shown: impl IntoIterator<Item = (u32, (f64, f64))>,
) -> TreeNodeViews {
    let nodes = shown
        .into_iter()
        .filter_map(|(id, position)| Some(tree_node_view(tree, tree.node(id)?, position)))
        .collect();
    let mut views = TreeNodeViews {
        nodes,
        ..TreeNodeViews::default()
    };
    add_node_choices(&mut views, tree, game_data);
    add_text_tooltips(&mut views.nodes, game_data);
    views
}
