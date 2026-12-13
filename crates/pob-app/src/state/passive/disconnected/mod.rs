//! The allocated nodes that a load of a build unallocates because they have no path to a start
//! node.

#[cfg(test)]
mod tests;

use pob_core::Game;
use pob_core::build_xml::BuildDocument;
use pob_poe2::calc::disconnected_nodes;

use super::choices::clear_locked_attributes;
use super::{forget_node_choices, root_nodes, start_nodes};
use crate::GameBundle;

/// Unallocates the nodes of each `PoE` 2 spec of `doc` that have no path to a start node, as
/// upstream does when it loads a spec (`PassiveSpec:BuildAllDependsAndPaths`). A main node that
/// links to a start only through nodes of a weapon set has no path. The nodes that a jewel lets
/// the spec allocate without a connection stay. The attribute choices that the removed nodes
/// unlocked go. A spec of a tree that `bundle` does not have stays as it is.
pub fn drop_disconnected_nodes(doc: &mut BuildDocument, bundle: &GameBundle) {
    if doc.game != Game::Poe2 {
        return;
    }
    for index in 0..doc.specs.len() {
        let spec = &doc.specs[index];
        let Ok(tree) = bundle.tree_for_version(spec.tree_version.as_deref()) else {
            continue;
        };
        let mut starts = start_nodes(tree, spec);
        starts.extend(root_nodes(tree, spec));
        let removed: Vec<u32> = disconnected_nodes(doc, spec, (tree, &bundle.data), &starts)
            .into_iter()
            .collect();
        if removed.is_empty() {
            continue;
        }
        let spec = &mut doc.specs[index];
        spec.nodes.retain(|id| !removed.contains(id));
        forget_node_choices(spec, &removed);
        clear_locked_attributes(spec, tree);
    }
}
