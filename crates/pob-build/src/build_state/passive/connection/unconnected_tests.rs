use pob_core::Game;
use serde_json::{Value, json};

use super::super::tests::{TestResult, sorted_nodes, test_class, test_data, test_node};
use crate::BuildState;

/// Test nodes: `(id, kind, x, y, out_edges)`. Each node has its own group. Node 11 is in the
/// small radius of socket 10, and its only path to the tree is 2 - 20 - 21 - 11.
const NODES: [(u32, &str, f64, f64, &[u32]); 6] = [
    (1, "class_start", -3000.0, 0.0, &[2]),
    (2, "normal", -1500.0, 0.0, &[10, 20]),
    (10, "jewel_socket", 0.0, 0.0, &[]),
    (11, "normal", 500.0, 0.0, &[21]),
    (20, "normal", -1500.0, 3000.0, &[21]),
    (21, "normal", 500.0, 3000.0, &[]),
];

/// A `PoE` 1 build of the test nodes with `nodes`, and a jewel in socket 10 that lets the spec
/// allocate the nodes in its radius without a path.
fn state(nodes: &str) -> Result<BuildState, Box<dyn std::error::Error>> {
    let tree_nodes: Vec<Value> = NODES
        .iter()
        .map(|&(id, kind, _, _, out)| {
            let mut node = test_node(id, &format!("Node {id}"), kind, out, &[]);
            node["group_id"] = json!(id);
            node["orbit"] = json!(0);
            node["orbit_index"] = json!(0);
            node
        })
        .collect();
    let groups: Vec<Value> = NODES
        .iter()
        .map(|&(id, _, x, y, _)| json!({"id": id, "x": x, "y": y, "orbits": [0], "nodes": [id]}))
        .collect();
    let mut state = BuildState::new();
    state.load_game_data(test_data(
        Game::Poe1,
        "3_30",
        &[test_class(1, "Marauder", 1, &[])],
        &json!(groups),
        &tree_nodes,
    )?);
    state.import_build(&format!(
        "<PathOfBuilding><Build level=\"90\" className=\"Marauder\"/>\
         <Tree activeSpec=\"1\"><Spec treeVersion=\"3_30\" classId=\"1\" nodes=\"{nodes}\"><Sockets>\
         <Socket nodeId=\"10\" itemId=\"1\"/></Sockets></Spec></Tree>\
         <Items activeItemSet=\"1\"><Item id=\"1\">Rarity: RARE\nTest Jewel\nCobalt Jewel\n\
         Radius: Small\nPassives in Radius can be Allocated without being connected to your tree\
         </Item><ItemSet id=\"1\"/></Items></PathOfBuilding>"
    ))?;
    Ok(state)
}

#[test]
fn a_node_that_a_jewel_supports_goes_with_its_socket() -> TestResult {
    let mut state = state("1,2,10,11")?;
    assert_eq!(
        state.preview_node_toggle(10, 0)?.removed_nodes,
        vec![10, 11]
    );
    assert_eq!(
        state.preview_node_toggle(2, 0)?.removed_nodes,
        vec![2, 10, 11]
    );

    assert!(!state.toggle_passive_node(10, 0)?);
    assert_eq!(sorted_nodes(&state)?, vec![1, 2]);
    Ok(())
}

#[test]
fn a_node_that_a_jewel_supports_stays_while_its_socket_stays() -> TestResult {
    let mut state = state("1,2,10,11,20")?;
    assert_eq!(state.preview_node_toggle(20, 0)?.removed_nodes, vec![20]);
    assert_eq!(state.preview_node_toggle(11, 0)?.removed_nodes, vec![11]);

    assert!(!state.toggle_passive_node(20, 0)?);
    assert_eq!(sorted_nodes(&state)?, vec![1, 2, 10, 11]);
    Ok(())
}
