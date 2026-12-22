//! The nodes that jewels let a spec allocate without a path to them: Intuitive Leap, Thread of
//! Hope, and Impossible Escape (`PassiveSpec.lua` `intuitiveLeapLikesAffecting`).

use pob_core::Game;
use pob_core::build_xml::BuildDocument;
use pob_core::tree_annotations::UnconnectedNodes;
use pob_data_gen::tree::PassiveTreeData;

use super::super::replaces_allocated_nodes;
use crate::GameData;
use crate::evaluate::active_spec;

/// The nodes that the jewels in the allocated sockets of the active spec of `doc` let it allocate
/// without a path, by socket.
fn unconnected_nodes(
    doc: &BuildDocument,
    tree: &PassiveTreeData,
    game_data: &GameData,
) -> Vec<UnconnectedNodes> {
    match &game_data.mod_parser {
        crate::GameModParser::Poe1(parser) if doc.game == Game::Poe1 => {
            pob_poe1::calc::unconnected_nodes(doc, tree, &game_data.data, parser)
        }
        crate::GameModParser::Poe2(parser) if doc.game == Game::Poe2 => {
            pob_poe2::calc::unconnected_nodes(doc, tree, &game_data.data, parser)
        }
        _ => Vec::new(),
    }
}

/// [`unconnected_nodes`] when a toggle of `node_id` unallocates nodes: when it unallocates
/// `node_id`, or when allocating it replaces other nodes (see [`allocation_unconnected_nodes`]).
/// Otherwise nothing, as only an unallocation reads them.
pub(in crate::build_state::passive) fn toggle_unconnected_nodes(
    doc: &BuildDocument,
    tree: &PassiveTreeData,
    game_data: &GameData,
    node_id: u32,
) -> Vec<UnconnectedNodes> {
    let unallocates = active_spec(doc).is_some_and(|spec| spec.nodes.contains(&node_id));
    if unallocates {
        unconnected_nodes(doc, tree, game_data)
    } else {
        allocation_unconnected_nodes(doc, tree, game_data, &[node_id])
    }
}

/// [`unconnected_nodes`] when allocating `node_ids` can unallocate the nodes that one of them
/// replaces (see [`replaces_allocated_nodes`]), and nothing otherwise.
pub(in crate::build_state::passive) fn allocation_unconnected_nodes(
    doc: &BuildDocument,
    tree: &PassiveTreeData,
    game_data: &GameData,
    node_ids: &[u32],
) -> Vec<UnconnectedNodes> {
    if node_ids
        .iter()
        .any(|&id| replaces_allocated_nodes(Some(tree), id))
    {
        unconnected_nodes(doc, tree, game_data)
    } else {
        Vec::new()
    }
}
