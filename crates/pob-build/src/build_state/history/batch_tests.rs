//! Tests of a batch of edits as one edit.

use crate::BuildError;
use crate::build_state::BuildState;
use crate::edit_tests::state_with;
use crate::history_tests::BUILD;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn state() -> Result<BuildState, BuildError> {
    state_with(BUILD)
}

fn level_nodes_notes(state: &BuildState) -> Option<(u32, Vec<u32>, Option<String>)> {
    let doc = state.active_build()?;
    Some((
        doc.meta.level,
        doc.specs.first()?.nodes.clone(),
        doc.notes.clone(),
    ))
}

#[test]
fn a_batch_is_one_undo_step() -> TestResult {
    let mut state = state()?;
    let before = level_nodes_notes(&state);
    state.edit_batch(|state| {
        state.toggle_passive_node(2, 0)?;
        state.set_build_header(Some(40), "Sorceress", None, None)?;
        state.update_notes("note".to_owned())
    })?;
    let after = level_nodes_notes(&state);
    assert_eq!(after, Some((40, vec![1, 2], Some("note".to_owned()))));

    state.undo()?;
    assert_eq!(level_nodes_notes(&state), before);
    assert!(!state.can_undo());
    state.redo()?;
    assert_eq!(level_nodes_notes(&state), after);
    Ok(())
}

#[test]
fn a_failed_batch_leaves_the_build_and_the_history_unchanged() -> TestResult {
    let mut state = state()?;
    state.toggle_passive_node(2, 0)?;
    let before = level_nodes_notes(&state);
    let edit_count = state.edit_count();

    let result = state.edit_batch(|state| {
        state.set_build_header(Some(40), "Sorceress", None, None)?;
        state.remove_skill_group(5)
    });
    assert!(result.is_err());
    assert_eq!(level_nodes_notes(&state), before);
    assert_eq!(state.edit_count(), edit_count);
    assert!(!state.can_redo());

    state.undo()?;
    assert_eq!(level_nodes_notes(&state), Some((10, vec![1], None)));
    assert!(!state.can_undo());
    Ok(())
}

#[test]
fn a_notes_edit_counts_as_an_edit_without_a_new_revision() -> TestResult {
    let mut state = state()?;
    let (edit_count, revision) = (state.edit_count(), state.revision());
    state.update_notes("note".to_owned())?;
    assert_eq!(state.edit_count(), edit_count + 1);
    assert_eq!(state.revision(), revision);

    state.undo()?;
    assert_eq!(state.edit_count(), edit_count + 2);
    Ok(())
}
