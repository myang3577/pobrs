//! The `allocate_nodes` edit: each node with the path to it, as a click on the node in the Tree
//! tab allocates it.

use pob_build::{BuildError, BuildState};
use pob_tree_model::layout::TreeGraph;
use pob_tree_model::path::NodeClick;

use crate::views::tree::paths::document_paths;

/// Allocates each of `targets` in order, with the shortest path to it from the allocated nodes
/// of the main tree. An allocated target stays. Fails when no path reaches a target, or when a
/// rule of the `PoE` 2 global nodes blocks it.
pub(super) fn allocate_paths(state: &mut BuildState, targets: &[u32]) -> Result<(), BuildError> {
    let base = TreeGraph::from_tree(tree(state)?);
    for &target in targets {
        let Some(click) = click(state, &base, target)? else {
            continue;
        };
        match click {
            NodeClick::Toggle(id) => {
                state.toggle_passive_node(id, 0)?;
            }
            NodeClick::AllocatePath(path) => state.allocate_passive_nodes(&path, 0)?,
        }
    }
    Ok(())
}

/// The change of a main tree click on the unallocated node `target`. `None` when it is
/// allocated.
fn click(
    state: &BuildState,
    base: &TreeGraph,
    target: u32,
) -> Result<Option<NodeClick>, BuildError> {
    let doc = state.active_build().ok_or(BuildError::NoActiveBuild)?;
    let game_data = state
        .game_data(doc.game)
        .ok_or(BuildError::GameDataNotLoaded(doc.game))?;
    let paths = document_paths(doc, tree(state)?, game_data, base)?;
    if paths.allocated.contains(&target) {
        return Ok(None);
    }
    if paths.graph.node(target).is_none() {
        return Err(invalid(format!(
            "the passive tree has no node {target} to allocate"
        )));
    }
    let finder = paths.finder();
    if let Some(block) = finder.global_block(target, None) {
        return Err(invalid(format!(
            "passive node {target}: {}. {}",
            block.warning, block.tip
        )));
    }
    finder
        .click(target, None, None)
        .map(Some)
        .ok_or_else(|| invalid(format!("no path reaches passive node {target}")))
}

fn tree(state: &BuildState) -> Result<&pob_data_gen::tree::PassiveTreeData, BuildError> {
    let game = state.active_build().ok_or(BuildError::NoActiveBuild)?.game;
    state
        .active_tree()?
        .ok_or(BuildError::GameDataNotLoaded(game))
}

const fn invalid(message: String) -> BuildError {
    BuildError::InvalidInput(message)
}
