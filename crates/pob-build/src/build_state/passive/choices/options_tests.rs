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

/// `PoE` 2 tree: the Ranger start 1 links to the Pathfinder start 10 and to the main-tree node 20.
/// 10 - 16433 (Path Seeker) offers the options 12795 (Path of the Sorceress) and 57253 (Path of
/// the Warrior), which link out to the main tree: 12795 to 4739 - 18845, and 57253 to 38646.
/// 20 also links to 4739. The spec has `nodes`.
fn path_seeker_state(nodes: &str) -> Result<BuildState, Box<dyn std::error::Error>> {
    path_seeker_state_with_overrides(nodes, "")
}

fn path_seeker_state_with_overrides(
    nodes: &str,
    overrides: &str,
) -> Result<BuildState, Box<dyn std::error::Error>> {
    let mut seeker = asc_node(
        16433,
        "Path Seeker",
        "notable",
        "Pathfinder",
        &[12795, 57253],
    );
    seeker["multiple_choice"] = json!(true);
    seeker["in_edges"] = json!([10]);
    let option = |id: u32, name: &str, out: &[u32]| {
        let mut node = asc_node(id, name, "normal", "Pathfinder", out);
        node["multiple_choice_option"] = json!(true);
        node["in_edges"] = json!([16433]);
        node
    };
    let linked_from = |mut node: Value, in_edges: &[u32]| {
        node["in_edges"] = json!(in_edges);
        node
    };
    let mut state = BuildState::new();
    state.load_game_data(test_data(
        Game::Poe2,
        "test",
        &[test_class(2, "Ranger", 1, &["Pathfinder"])],
        &json!([]),
        &[
            test_node(1, "Ranger", "class_start", &[10, 20], &[]),
            linked_from(
                asc_node(10, "Pathfinder", "ascendancy_start", "Pathfinder", &[16433]),
                &[1],
            ),
            seeker,
            option(12795, "Path of the Sorceress", &[4739]),
            option(57253, "Path of the Warrior", &[38646]),
            linked_from(test_node(20, "Ranger Path", "normal", &[4739], &[]), &[1]),
            linked_from(
                test_node(4739, "Spell Damage", "normal", &[18845], &[]),
                &[20, 12795],
            ),
            linked_from(
                test_node(18845, "Sorceress Path", "normal", &[], &[]),
                &[4739],
            ),
            linked_from(
                test_node(38646, "Warrior Entry", "normal", &[], &[]),
                &[57253],
            ),
        ],
    )?);
    let overrides = if overrides.is_empty() {
        String::new()
    } else {
        format!("<Overrides>{overrides}</Overrides>")
    };
    state.import_build(&format!(
        "<PathOfBuilding2><Build level=\"90\" className=\"Ranger\" ascendClassName=\"Pathfinder\"/>\
         <Tree activeSpec=\"1\"><Spec treeVersion=\"test\" classId=\"2\" ascendClassId=\"1\" nodes=\"{nodes}\">{overrides}</Spec>\
         </Tree></PathOfBuilding2>"
    ))?;
    Ok(state)
}

#[test]
fn poe2_path_seeker_option_replaces_other_option_via_multiple_choice_parent() -> TestResult {
    let mut state = path_seeker_state("1,10,16433,12795")?;
    assert_eq!(
        state.preview_node_toggle(57253, 0)?.removed_nodes,
        vec![12795]
    );
    assert!(state.toggle_passive_node(57253, 0)?);
    assert_eq!(sorted_nodes(&state)?, vec![1, 10, 16433, 57253]);
    Ok(())
}

/// Upstream `PassiveSpec:AllocNode` unallocates the other option, then
/// `BuildAllDependsAndPaths` prunes the nodes that had a path to a start only through it.
#[test]
fn poe2_path_seeker_switch_unallocates_the_nodes_held_by_the_old_option() -> TestResult {
    let nodes = "1,10,16433,12795,4739,18845";
    let removed = vec![12795, 4739, 18845];
    let mut state = path_seeker_state(nodes)?;
    assert_eq!(state.preview_node_toggle(57253, 0)?.removed_nodes, removed);
    assert_eq!(
        state.preview_nodes_allocation(&[57253], 0)?.removed_nodes,
        removed
    );
    assert!(state.toggle_passive_node(57253, 0)?);
    assert_eq!(sorted_nodes(&state)?, vec![1, 10, 16433, 57253]);

    let mut state = path_seeker_state(nodes)?;
    state.allocate_passive_nodes(&[57253], 0)?;
    assert_eq!(sorted_nodes(&state)?, vec![1, 10, 16433, 57253]);
    Ok(())
}

/// A main-tree node does not lead into an ascendancy (`PassiveSpec:FindStartFromNode`): the
/// option goes with Path Seeker, although its main-tree neighbor 4739 has a path from the class
/// start.
#[test]
fn poe2_path_seeker_option_has_no_path_from_the_main_tree() -> TestResult {
    let mut state = path_seeker_state("1,10,16433,12795,20,4739")?;
    state.toggle_passive_node(16433, 0)?;
    assert_eq!(sorted_nodes(&state)?, vec![1, 10, 20, 4739]);

    let state = path_seeker_state("1,10,12795,20,4739")?;
    assert_eq!(sorted_nodes(&state)?, vec![1, 10, 20, 4739]);
    Ok(())
}

#[test]
fn loads_path_seeker_choice_stored_as_parent_override_without_replacing_explicit_choice()
-> TestResult {
    let warrior_override = r#"<VariantOverride nodeId="16433" effectId="57253"/>"#;

    let restored = path_seeker_state_with_overrides("1,10,16433", warrior_override)?;
    assert_eq!(sorted_nodes(&restored)?, vec![1, 10, 16433, 57253]);
    assert_eq!(
        super::super::tests::spec(&restored)?
            .variant_overrides
            .len(),
        0
    );

    let explicit = path_seeker_state_with_overrides("1,10,16433,12795", warrior_override)?;
    assert_eq!(sorted_nodes(&explicit)?, vec![1, 10, 12795, 16433]);

    let without_parent = path_seeker_state_with_overrides("1,10", warrior_override)?;
    assert_eq!(sorted_nodes(&without_parent)?, vec![1, 10]);
    Ok(())
}
