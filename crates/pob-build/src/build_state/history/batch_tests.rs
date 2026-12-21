//! Tests of a batch of edits as one edit, and of an edit that panics: the build returns to its
//! state from before the edit.

use std::panic::{AssertUnwindSafe, catch_unwind};

use crate::BuildError;
use crate::build_state::BuildState;
use crate::tests::edit::state_with;
use crate::tests::history::BUILD;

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

#[expect(clippy::panic, reason = "The test edit panics on purpose.")]
fn fail() -> Result<(), BuildError> {
    panic!("edit failed")
}

#[test]
fn a_panic_in_an_edit_keeps_the_build() -> TestResult {
    let mut state = state()?;
    let before = level_nodes_notes(&state);
    let edit_count = state.edit_count();
    let panicked = catch_unwind(AssertUnwindSafe(|| {
        state.recorded(|state| {
            state.active_build_mut()?.meta.level = 50;
            fail()
        })
    }));
    assert!(panicked.is_err());
    assert_eq!(level_nodes_notes(&state), before);
    assert_eq!(state.edit_count(), edit_count);
    assert!(!state.can_undo());
    assert!(!state.is_dirty());
    Ok(())
}

#[test]
fn a_panic_after_an_edit_keeps_the_build() -> TestResult {
    let mut state = state()?;
    let before = level_nodes_notes(&state);
    let (edit_count, revision) = (state.edit_count(), state.revision());
    super::request_panic_after_edit();
    let panicked = catch_unwind(AssertUnwindSafe(|| state.toggle_passive_node(2, 0)));
    assert!(panicked.is_err());
    assert_eq!(level_nodes_notes(&state), before);
    assert_eq!(state.edit_count(), edit_count);
    assert_ne!(state.revision(), revision);
    assert!(!state.can_undo());
    assert!(!state.is_dirty());

    // The next edit records its own undo step.
    state.toggle_passive_node(2, 0)?;
    state.undo()?;
    assert_eq!(level_nodes_notes(&state), before);
    Ok(())
}

#[test]
fn a_panic_in_a_batch_keeps_the_build_and_ends_the_batch() -> TestResult {
    let mut state = state()?;
    let before = level_nodes_notes(&state);
    let panicked = catch_unwind(AssertUnwindSafe(|| {
        state.edit_batch(|state| {
            state.set_build_header(Some(40), "Sorceress", None, None)?;
            state.update_notes("note".to_owned())?;
            fail()
        })
    }));
    assert!(panicked.is_err());
    assert_eq!(level_nodes_notes(&state), before);
    assert!(!state.can_undo());

    // The next edit records its own undo step, so the batch ended.
    state.update_notes("after".to_owned())?;
    assert!(state.can_undo());
    state.undo()?;
    assert_eq!(level_nodes_notes(&state), before);
    Ok(())
}
