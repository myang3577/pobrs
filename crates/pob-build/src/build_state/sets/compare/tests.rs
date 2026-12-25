//! The list of compared builds and their own edits.

use std::sync::Arc;

use pob_core::Game;

use crate::tests::edit::doc;
use crate::tests::game_data;
use crate::{BuildError, BuildState, LoadoutSelection};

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

/// The labels of the compared builds and the shown build.
fn listed(state: &BuildState) -> Result<(Vec<String>, Option<usize>), BuildError> {
    let list = state.compared_build_list()?;
    let labels = list.rows.into_iter().map(|row| row.label).collect();
    Ok((labels, list.active))
}

fn list(labels: &[&str], active: Option<usize>) -> (Vec<String>, Option<usize>) {
    let labels = labels.iter().map(|label| (*label).to_owned()).collect();
    (labels, active)
}

#[test]
fn an_added_build_shows_and_a_removal_shows_the_build_before() -> TestResult {
    let mut state = loaded(&build_xml(10, "1", ""))?;
    assert_eq!(listed(&state)?, list(&[], None));
    for label in ["First", "  ", "Third"] {
        state.add_compared_build(&build_xml(20, "1,2", ""), label)?;
    }
    assert_eq!(
        listed(&state)?,
        list(&["First", "Build 2", "Third"], Some(2))
    );
    state.select_compared_build(1)?;
    state.remove_compared_build(0)?;
    assert_eq!(listed(&state)?, list(&["Build 2", "Third"], Some(0)));
    state.remove_compared_build(0)?;
    state.remove_compared_build(0)?;
    assert_eq!(listed(&state)?, list(&[], None));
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
    assert_eq!(listed(&state)?, list(&[], None));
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
    assert_eq!(listed(&state)?, list(&[], None));
    Ok(())
}

#[test]
fn a_pinned_build_shows_until_the_user_shows_another_build() -> TestResult {
    let mut state = loaded(&build_xml(10, "1", ""))?;
    let pin = Arc::new(doc(&state)?.clone());
    state.set_build_header(Some(30), None)?;
    state.follow_pinned_build(&pin)?;
    let rows = state.compared_build_list()?.rows;
    assert_eq!(rows.len(), 1);
    assert!(rows[0].is_pinned);
    assert_eq!(rows[0].summary.level, 10);

    state.add_compared_build(&build_xml(20, "1,2", ""), "")?;
    assert_eq!(
        listed(&state)?,
        list(&["Before your changes", "Build 1"], Some(1))
    );
    let later = Arc::new(doc(&state)?.clone());
    state.follow_pinned_build(&later)?;
    assert_eq!(state.compared_build_list()?.active, Some(1));
    state.show_pinned_build(&later)?;
    let shown = state.compared_build_list()?;
    assert_eq!((shown.active, shown.rows.len()), (Some(0), 2));
    assert_eq!(shown.rows[0].summary.level, 30);
    Ok(())
}

#[test]
fn a_compared_build_keeps_its_id_and_no_other_build_gets_it() -> TestResult {
    let mut state = loaded(&build_xml(10, "1", ""))?;
    let ids = |state: &BuildState| -> Result<Vec<u64>, BuildError> {
        let rows = state.compared_build_list()?.rows;
        Ok(rows.into_iter().map(|row| row.id).collect())
    };
    let pin = Arc::new(doc(&state)?.clone());
    state.show_pinned_build(&pin)?;
    for _ in 0..2 {
        state.add_compared_build(&build_xml(20, "1,2", ""), "Same name")?;
    }
    let before = ids(&state)?;
    state.show_pinned_build(&Arc::new(pin.as_ref().clone()))?;
    assert_eq!(ids(&state)?, before);
    state.remove_compared_build(1)?;
    assert_eq!(ids(&state)?, [before[0], before[2]]);
    state.add_compared_build(&build_xml(20, "1,2", ""), "Same name")?;
    let after = ids(&state)?;
    assert!(!before.contains(&after[2]), "{before:?} {after:?}");
    Ok(())
}

#[test]
fn the_same_pinned_build_keeps_its_edits() -> TestResult {
    let mut state = loaded(&build_xml(10, "1", ""))?;
    let pin = Arc::new(doc(&state)?.clone());
    state.show_pinned_build(&pin)?;
    state
        .compared_build_mut(0)?
        .set_build_header(Some(50), None)?;
    state.follow_pinned_build(&pin)?;
    assert_eq!(state.compared_build_list()?.rows[0].summary.level, 50);
    state.show_pinned_build(&Arc::new(pin.as_ref().clone()))?;
    assert_eq!(state.compared_build_list()?.rows[0].summary.level, 10);
    Ok(())
}
