use pob_core::Game;
use serde_json::{Value, json};

use super::super::tests::{TestResult, asc_node, sorted_nodes, test_class, test_data, test_node};
use crate::BuildState;

fn option_node(id: u32, name: &str) -> Value {
    let mut node = asc_node(id, name, "notable", "Ascendant", &[]);
    node["multiple_choice_option"] = json!(true);
    node["in_edges"] = json!([11]);
    node
}

/// `PoE` 1 tree: the Scion start 1, and the Ascendant start 10 - 11 (Path of the Warrior), whose
/// options are 12 and 13. The spec has `nodes`.
fn state(nodes: &str) -> Result<BuildState, Box<dyn std::error::Error>> {
    let mut state = BuildState::new();
    state.load_game_data(test_data(
        Game::Poe1,
        "test",
        &[test_class(0, "Scion", 1, &["Ascendant"])],
        &json!([]),
        &[
            test_node(1, "Start", "class_start", &[], &[]),
            asc_node(10, "Ascendant", "ascendancy_start", "Ascendant", &[11]),
            asc_node(11, "Path of the Warrior", "normal", "Ascendant", &[12, 13]),
            option_node(12, "Juggernaut"),
            option_node(13, "Berserker"),
        ],
    )?);
    state.import_build(&format!(
        "<PathOfBuilding><Build level=\"90\" className=\"Scion\" ascendClassName=\"Ascendant\"/>\
         <Tree activeSpec=\"1\"><Spec treeVersion=\"test\" classId=\"0\" ascendClassId=\"1\" nodes=\"{nodes}\"/>\
         </Tree></PathOfBuilding>"
    ))?;
    Ok(state)
}

#[test]
fn allocating_an_option_unallocates_the_other_options_of_its_parent() -> TestResult {
    let mut state = state("1,10,11,13")?;
    assert_eq!(state.preview_node_toggle(12, 0)?.removed_nodes, vec![13]);

    assert!(state.toggle_passive_node(12, 0)?);
    assert_eq!(sorted_nodes(&state)?, vec![1, 10, 11, 12]);

    assert_eq!(
        state.preview_nodes_allocation(&[13], 0)?.removed_nodes,
        vec![12]
    );
    state.allocate_passive_nodes(&[13], 0)?;
    assert_eq!(sorted_nodes(&state)?, vec![1, 10, 11, 13]);
    Ok(())
}
