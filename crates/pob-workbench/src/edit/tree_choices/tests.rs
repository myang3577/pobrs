use pob_core::Game;
use serde_json::json;

use super::TreeChoice;
use crate::tests::{test_bundle_internal, test_state};

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn a_node_note_shows_in_the_view_of_a_poe2_build() -> TestResult {
    let state = test_state();
    state.lock()?.load_bundle(test_bundle_internal(Game::Poe2)?);
    state.import_build(
        "<PathOfBuilding2><Build level=\"5\" className=\"Marauder\"/><Tree activeSpec=\"1\">\
         <Spec classId=\"1\" nodes=\"1\"/></Tree></PathOfBuilding2>",
    )?;
    let view = state.make_tree_choice(&TreeChoice::NodeNote {
        node_id: 2,
        text: "Take at level 10".to_owned(),
    })?;
    assert_eq!(
        serde_json::to_value(&view.node_notes)?,
        json!({"2": "Take at level 10"})
    );
    assert!(view.session.can_undo);
    let cleared = state.make_tree_choice(&TreeChoice::NodeNote {
        node_id: 2,
        text: String::new(),
    })?;
    assert!(cleared.node_notes.is_empty());
    Ok(())
}
