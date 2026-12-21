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

#[test]
fn poe2_path_seeker_option_replaces_other_option_via_multiple_choice_parent() -> TestResult {
    let mut seeker = asc_node(
        16433,
        "Path Seeker",
        "notable",
        "Pathfinder",
        &[12795, 57253],
    );
    seeker["multiple_choice"] = json!(true);
    seeker["in_edges"] = json!([10]);
    let mut sorceress = asc_node(
        12795,
        "Path of the Sorceress",
        "normal",
        "Pathfinder",
        &[4739],
    );
    sorceress["multiple_choice_option"] = json!(true);
    sorceress["in_edges"] = json!([16433]);
    let mut warrior = asc_node(
        57253,
        "Path of the Warrior",
        "normal",
        "Pathfinder",
        &[38646],
    );
    warrior["multiple_choice_option"] = json!(true);
    warrior["in_edges"] = json!([16433]);

    let mut state = BuildState::new();
    state.load_game_data(test_data(
        Game::Poe2,
        "test",
        &[test_class(2, "Ranger", 1, &["Pathfinder"])],
        &json!([]),
        &[
            test_node(1, "Ranger", "class_start", &[], &[]),
            asc_node(10, "Pathfinder", "ascendancy_start", "Pathfinder", &[16433]),
            seeker,
            sorceress,
            warrior,
            test_node(4739, "Sorceress Entry", "normal", &[], &[]),
            test_node(38646, "Warrior Entry", "normal", &[], &[]),
        ],
    )?);
    state.import_build(
        "<PathOfBuilding2><Build level=\"90\" className=\"Ranger\" ascendClassName=\"Pathfinder\"/>\
         <Tree activeSpec=\"1\"><Spec treeVersion=\"test\" classId=\"2\" ascendClassId=\"1\" nodes=\"1,10,16433,12795\"/>\
         </Tree></PathOfBuilding2>",
    )?;

    assert_eq!(
        state.preview_node_toggle(57253, 0)?.removed_nodes,
        vec![12795]
    );
    assert!(state.toggle_passive_node(57253, 0)?);
    assert_eq!(sorted_nodes(&state)?, vec![1, 10, 16433, 57253]);
    Ok(())
}
