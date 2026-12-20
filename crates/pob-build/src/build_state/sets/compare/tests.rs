//! The list of compared builds and their own edits.

use pob_core::Game;

use crate::tests::edit::doc;
use crate::tests::game_data;
use crate::{BuildError, BuildState, ComparedBuildList, LoadoutSelection};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// A `PoE` 1 build of the test tree. `nodes` are the allocated nodes of its two specs.
pub(super) fn build_xml(level: u32, nodes: &str, items: &str) -> String {
    format!(
        "<PathOfBuilding><Build level=\"{level}\" className=\"Marauder\" mainSocketGroup=\"1\"/>\
         <Tree activeSpec=\"1\"><Spec treeVersion=\"3_30\" title=\"Main\" classId=\"1\" nodes=\"{nodes}\"/>\
         <Spec treeVersion=\"3_30\" title=\"Other\" classId=\"1\" nodes=\"1\"/></Tree>{items}\
         <Config activeConfigSet=\"1\"><ConfigSet id=\"1\"/>\
         <ConfigSet id=\"2\"><Input name=\"usePowerCharges\" boolean=\"true\"/></ConfigSet>\
         </Config></PathOfBuilding>"
    )
}

/// A loaded `PoE` 1 state with the build `xml`.
pub(super) fn loaded(xml: &str) -> Result<BuildState, Box<dyn std::error::Error>> {
    let mut state = BuildState::new();
    state.load_game_data(game_data(Game::Poe1)?);
    state.import_build(xml)?;
    Ok(state)
}

fn list(labels: &[&str], active: Option<usize>) -> ComparedBuildList {
    ComparedBuildList {
        labels: labels.iter().map(|label| (*label).to_owned()).collect(),
        active,
    }
}

#[test]
fn an_added_build_shows_and_a_removal_shows_the_build_before() -> TestResult {
    let mut state = loaded(&build_xml(10, "1", ""))?;
    assert_eq!(state.compared_build_list(), list(&[], None));
    for label in ["First", "  ", "Third"] {
        state.add_compared_build(&build_xml(20, "1,2", ""), label)?;
    }
    assert_eq!(
        state.compared_build_list(),
        list(&["First", "Build 2", "Third"], Some(2))
    );
    state.select_compared_build(1)?;
    state.remove_compared_build(0)?;
    assert_eq!(
        state.compared_build_list(),
        list(&["Build 2", "Third"], Some(0))
    );
    state.remove_compared_build(0)?;
    state.remove_compared_build(0)?;
    assert_eq!(state.compared_build_list(), list(&[], None));
    assert!(matches!(
        state.select_compared_build(0),
        Err(BuildError::NotFound(_))
    ));
    Ok(())
}

#[test]
fn a_compared_build_is_calculated_and_keeps_its_own_edits() -> TestResult {
    let mut state = loaded(&build_xml(10, "1", ""))?;
    let before = doc(&state)?.clone();
    state.add_compared_build(&build_xml(20, "1,2", ""), "Other")?;
    let compared = state.compared_build_mut(0)?;
    assert_eq!(
        compared
            .evaluate_active_build()?
            .and_then(|out| out.stat("Str")),
        Some(30.0)
    );
    compared.switch_loadout(LoadoutSelection {
        tree_spec: Some(2),
        config_set: Some(2),
        ..LoadoutSelection::default()
    })?;
    let compared = state.compared_build(0)?;
    assert_eq!(doc(compared)?.active_spec, 2);
    assert_eq!(doc(compared)?.active_config_set, 2);
    assert_eq!(doc(&state)?, &before);
    assert!(!state.can_undo());
    Ok(())
}

#[test]
fn a_new_active_build_removes_the_compared_builds() -> TestResult {
    let mut state = loaded(&build_xml(10, "1", ""))?;
    state.add_compared_build(&build_xml(20, "1,2", ""), "Other")?;
    state.import_build(&build_xml(30, "1", ""))?;
    assert_eq!(state.compared_build_list(), list(&[], None));
    Ok(())
}

#[test]
fn a_build_of_the_other_game_or_without_game_data_is_not_compared() -> TestResult {
    let mut state = loaded(&build_xml(10, "1", ""))?;
    let poe2 = "<PathOfBuilding2><Build level=\"1\" className=\"Sorceress\"/>\
        <Tree activeSpec=\"1\"><Spec treeVersion=\"0_5\" classId=\"1\" nodes=\"\"/></Tree></PathOfBuilding2>";
    assert!(matches!(
        state.add_compared_build(poe2, "PoE 2"),
        Err(BuildError::InvalidInput(_))
    ));
    let mut unloaded = BuildState::new();
    unloaded.import_build(&build_xml(10, "1", ""))?;
    assert!(matches!(
        unloaded.add_compared_build(&build_xml(10, "1", ""), "Other"),
        Err(BuildError::GameDataNotLoaded(Game::Poe1))
    ));
    assert_eq!(state.compared_build_list(), list(&[], None));
    Ok(())
}
