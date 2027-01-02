use pob_core::Game;
use serde_json::json;

use super::super::tests::{TestResult, poe2_build, sorted_nodes, test_class, test_data, test_node};
use crate::BuildState;

/// The start 1, the nodes 2, 3, and 4, of which only 2 has a link to the start, and the node 5 that
/// links them and needs them all. Node 6 is behind node 3.
fn state(nodes: &str) -> Result<BuildState, Box<dyn std::error::Error>> {
    let mut tree_nodes = [
        test_node(1, "Start", "class_start", &[2], &[]),
        test_node(2, "Lunaris' Despair", "notable", &[5], &[]),
        test_node(3, "Solaris' Wrath", "notable", &[6], &[]),
        test_node(4, "Viridi's Will", "notable", &[], &[]),
        test_node(5, "Aspect of the Sisters", "notable", &[3, 4], &[]),
        test_node(6, "Small", "normal", &[], &[]),
    ];
    tree_nodes[4]["unlock_nodes"] = json!([2, 3, 4]);
    let classes = [test_class(1, "Sorceress", 1, &[])];
    let data = test_data(Game::Poe2, "test", &classes, &json!([]), &tree_nodes)?;
    let mut state = BuildState::new();
    state.load_game_data(data);
    state.import_build(&poe2_build("Sorceress", nodes, ""))?;
    Ok(state)
}

#[test]
fn a_node_goes_with_the_nodes_that_it_unlocks_and_the_nodes_that_they_connect() -> TestResult {
    let mut state = state("1,2,3,4,5,6")?;
    assert_eq!(
        state.preview_node_toggle(4, 0)?.removed_nodes,
        vec![4, 3, 5, 6]
    );
    assert_eq!(
        state.preview_node_toggle(2, 0)?.removed_nodes,
        vec![2, 3, 4, 5, 6]
    );
    assert!(!state.toggle_passive_node(4, 0)?);
    assert_eq!(sorted_nodes(&state)?, [1, 2]);
    Ok(())
}

#[test]
fn a_node_behind_the_constraint_node_goes_alone() -> TestResult {
    let state = state("1,2,3,4,5,6")?;
    assert_eq!(state.preview_node_toggle(6, 0)?.removed_nodes, vec![6]);
    Ok(())
}
