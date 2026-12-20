use pob_core::Game;

use super::super::tests::TestResult;
use crate::evaluate::active_spec;
use crate::{BuildError, BuildState};

/// Nodes 1 and 2 of the test tree have notes. The note of node 4 is empty, so it is dropped.
const POE2_BUILD: &str = "<PathOfBuilding2><Build level=\"20\" className=\"Sorceress\"/>\
    <Tree activeSpec=\"1\"><Spec treeVersion=\"0_5\" classId=\"1\" nodes=\"1,2\">\
    <Notes><Note nodeId=\"2\">Take first\nthen more</Note><Note nodeId=\"1\" text=\"Old\"/>\
    <Note nodeId=\"4\"></Note></Notes></Spec></Tree></PathOfBuilding2>";

fn poe2_state() -> Result<BuildState, Box<dyn std::error::Error>> {
    let mut state = BuildState::new();
    state.load_game_data(crate::tests::game_data(Game::Poe2)?);
    state.import_build(POE2_BUILD)?;
    Ok(state)
}

fn notes(state: &BuildState) -> Result<Vec<(u32, String)>, BuildError> {
    let doc = state.active_build_ref()?;
    let spec = active_spec(doc).ok_or_else(|| BuildError::NotFound("spec".to_owned()))?;
    Ok(spec.node_notes.clone().into_iter().collect())
}

#[test]
fn notes_load_from_the_body_or_the_text_attribute_and_save_as_body_text() -> TestResult {
    let state = poe2_state()?;
    assert_eq!(
        notes(&state)?,
        [
            (1, "Old".to_owned()),
            (2, "Take first\nthen more".to_owned())
        ]
    );
    let xml = state.export_build_xml()?;
    assert!(xml.contains(
        "<Notes>\n        <Note nodeId=\"1\">Old</Note>\n        \
         <Note nodeId=\"2\">Take first\nthen more</Note>\n      </Notes>"
    ));
    assert_eq!(xml.matches("<Note ").count(), 2);
    Ok(())
}

#[test]
fn set_node_note_adds_replaces_and_removes_notes_with_undo() -> TestResult {
    let mut state = poe2_state()?;
    state.set_node_note(1, "Begin")?;
    assert_eq!(notes(&state)?[0], (1, "Begin".to_owned()));
    state.set_node_note(2, "  \n")?;
    assert_eq!(notes(&state)?, [(1, "Begin".to_owned())]);
    let xml = state.export_build_xml()?;
    assert!(!xml.contains("nodeId=\"2\""));

    state.undo()?;
    assert_eq!(notes(&state)?.len(), 2);
    Ok(())
}

#[test]
fn set_node_note_rejects_unknown_nodes_and_poe1_builds() -> TestResult {
    let mut state = poe2_state()?;
    assert!(matches!(
        state.set_node_note(99, "x"),
        Err(BuildError::NotFound(_))
    ));
    let mut poe1 = BuildState::new();
    poe1.import_build(
        "<PathOfBuilding><Build level=\"1\" className=\"Marauder\"/>\
         <Tree activeSpec=\"1\"><Spec treeVersion=\"3_30\" classId=\"1\" nodes=\"\"/></Tree></PathOfBuilding>",
    )?;
    assert!(matches!(
        poe1.set_node_note(2, "x"),
        Err(BuildError::InvalidInput(_))
    ));
    Ok(())
}
