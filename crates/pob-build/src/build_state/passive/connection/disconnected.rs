//! The allocated nodes that a load of a build unallocates because they have no path to a start
//! node.

use pob_core::Game;
use pob_core::build_xml::{BuildDocument, TreeSpec};
use pob_data_gen::tree::PassiveTreeData;
use pob_poe2::calc::disconnected_nodes;

use super::super::choices::{clear_locked_attributes, clear_variants};
use super::super::weapon_sets::remove_from_weapon_sets;
use super::super::{root_nodes, start_nodes};
use crate::GameData;

/// Unallocates the nodes of each `PoE` 2 spec of `doc` that have no path to a start node, as
/// upstream does when it loads a spec (`PassiveSpec:BuildAllDependsAndPaths`). A main node that
/// links to a start only through nodes of a weapon set has no path. The nodes that a jewel lets
/// the spec allocate without a connection stay. The Str/Dex/Int choices of the removed nodes stay,
/// as upstream saves them. A spec of a tree that `game_data` does not have stays as it is.
pub fn drop_disconnected_nodes(doc: &mut BuildDocument, game_data: &GameData) {
    if doc.game != Game::Poe2 {
        return;
    }
    for index in 0..doc.specs.len() {
        let Ok(tree) = game_data.tree_for_version(doc.specs[index].tree_version.as_deref()) else {
            continue;
        };
        // Upstream prunes exactly twice (`ImportFromNodeList`, then `PassiveSpec:Load`). A pass
        // reads the nodes allocated when it starts, so a third pass could remove more.
        if !drop_pass(doc, index, tree, game_data) {
            continue;
        }
        clear_locked_attributes(&mut doc.specs[index], tree);
        drop_pass(doc, index, tree, game_data);
    }
}

/// Unallocates the nodes of the `PoE` 2 spec `index` of `doc` that have no path to a start node,
/// once, as upstream does when it converts a spec to another tree version
/// (`PassiveSpec:ImportFromNodeList`).
pub(in crate::build_state) fn drop_disconnected_spec_nodes(
    doc: &mut BuildDocument,
    index: usize,
    game_data: &GameData,
) {
    if doc.game != Game::Poe2 {
        return;
    }
    if let Ok(tree) = game_data.tree_for_version(doc.specs[index].tree_version.as_deref()) {
        drop_pass(doc, index, tree, game_data);
    }
}

/// One prune of spec `index` of `doc`. Returns whether it removed a node.
fn drop_pass(
    doc: &mut BuildDocument,
    index: usize,
    tree: &PassiveTreeData,
    game_data: &GameData,
) -> bool {
    let spec = &doc.specs[index];
    let mut starts = start_nodes(tree, spec);
    starts.extend(root_nodes(tree, spec));
    let Ok(parser) = game_data.poe2_parser() else {
        return false;
    };
    let removed: Vec<u32> = disconnected_nodes(doc, spec, (tree, &game_data.data, parser), &starts)
        .into_iter()
        .collect();
    if removed.is_empty() {
        return false;
    }
    forget_dropped_node_choices(&mut doc.specs[index], &removed);
    true
}

/// Removes `removed` and the choices that upstream clears when it drops a node on load
/// (`PassiveSpec:DeallocSingleNode`): weapon sets, mastery effects, and variants.
fn forget_dropped_node_choices(spec: &mut TreeSpec, removed: &[u32]) {
    spec.nodes.retain(|id| !removed.contains(id));
    remove_from_weapon_sets(spec, removed);
    spec.mastery_effects
        .retain(|(mastery, _)| !removed.contains(mastery));
    clear_variants(spec, removed);
}
