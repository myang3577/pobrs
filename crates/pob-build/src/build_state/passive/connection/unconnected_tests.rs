use pob_core::Game;
use serde_json::{Value, json};

use super::super::tests::{
    TestResult, asc_node, poe2_build, sorted_nodes, test_class, test_data, test_node,
};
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

/// A `PoE` 2 build of the Oracle: 1 (start) - 2 - 3 (keystone), and node 4 in the radius of the
/// keystone without a path. Entwined Realities (6) follows the Oracle start 5.
fn oracle() -> Result<BuildState, Box<dyn std::error::Error>> {
    oracle_with("1,2,3,4,5,6", &[])
}

/// The build of [`oracle`] with `allocated` nodes, whose node 4 needs the nodes `unlock`. Node 7
/// follows the start.
fn oracle_with(allocated: &str, unlock: &[u32]) -> Result<BuildState, Box<dyn std::error::Error>> {
    let mut entwined = asc_node(6, "Entwined Realities", "notable", "Oracle", &[]);
    entwined["stats"] = json!([
        "Non-Keystone Passive Skills in Medium Radius of allocated Keystone Passive Skills can be \
         allocated without being connected to your tree"
    ]);
    let mut nodes = [
        test_node(1, "Start", "class_start", &[2, 7], &[]),
        test_node(2, "Path", "normal", &[3], &[]),
        test_node(3, "Vaal Pact", "keystone", &[], &[]),
        test_node(4, "Near", "normal", &[], &[]),
        asc_node(5, "Oracle", "ascendancy_start", "Oracle", &[6]),
        entwined,
        test_node(7, "The Unseen Path", "notable", &[], &[]),
    ];
    nodes[3]["unlock_nodes"] = json!(unlock);
    let mut groups = Vec::new();
    for (node, x) in nodes
        .iter_mut()
        .zip([0.0, 100.0, 3000.0, 3500.0, 9000.0, 9100.0, -3000.0])
    {
        let id = node["id"].clone();
        groups.push(json!({"id": id, "x": x, "y": 0.0, "orbits": [0], "nodes": [id]}));
        node["group_id"] = id;
        node["orbit"] = json!(0);
        node["orbit_index"] = json!(0);
    }
    let mut state = BuildState::new();
    state.load_game_data(test_data(
        Game::Poe2,
        "test",
        &[test_class(1, "Druid", 1, &["Oracle"])],
        &json!(groups),
        &nodes,
    )?);
    state.import_build(&poe2_build("Druid", allocated, ""))?;
    Ok(state)
}

#[test]
fn a_node_near_a_keystone_goes_with_the_keystone_or_with_entwined_realities() -> TestResult {
    let mut state = oracle()?;
    assert_eq!(sorted_nodes(&state)?, [1, 2, 3, 4, 5, 6]);
    assert_eq!(state.preview_node_toggle(6, 0)?.removed_nodes, vec![6, 4]);
    assert!(!state.toggle_passive_node(3, 0)?);
    assert_eq!(sorted_nodes(&state)?, [1, 2, 5, 6]);
    Ok(())
}

/// Upstream unallocates a node with its constraint node, also near a keystone that supports it
/// (`PassiveSpec.lua` `addUnlockDependents`).
#[test]
fn a_supported_node_goes_with_the_node_that_unlocks_it() -> TestResult {
    let mut state = oracle_with("1,2,3,4,5,6,7", &[7])?;
    assert_eq!(state.preview_node_toggle(7, 0)?.removed_nodes, vec![7, 4]);
    assert!(!state.toggle_passive_node(7, 0)?);
    assert_eq!(sorted_nodes(&state)?, [1, 2, 3, 5, 6]);
    Ok(())
}
