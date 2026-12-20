//! Tests for edits of the build notes.

use pob_core::Game;

use crate::tests::edit::doc;
use crate::tests::game_data;
use crate::{BuildError, BuildState};

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn changes_of_the_notes_between_other_edits_are_one_undo_entry() -> TestResult {
    let mut state = BuildState::new();
    state.new_build(Game::Poe1)?;
    let notes =
        |state: &BuildState| Ok::<_, BuildError>(doc(state)?.notes.clone().unwrap_or_default());
    for text in ["a", "ab", "abc"] {
        state.update_notes(text.to_owned())?;
    }
    state.undo()?;
    assert_eq!(notes(&state)?, "");
    assert!(!state.can_undo());
    state.redo()?;
    assert_eq!(notes(&state)?, "abc");

    // An undo, another edit, and a save each end the edit of the notes.
    state.update_notes("abcd".to_owned())?;
    state.set_build_header(Some(5), "Marauder", None, None)?;
    state.update_notes("abcde".to_owned())?;
    state.mark_saved("saved");
    state.update_notes("abcdef".to_owned())?;
    for expected in ["abcde", "abcd", "abcd", "abc", ""] {
        state.undo()?;
        assert_eq!(notes(&state)?, expected);
    }
    assert!(!state.can_undo());
    Ok(())
}

#[test]
fn changes_of_the_notes_keep_the_calculation() -> TestResult {
    let mut state = BuildState::new();
    state.load_game_data(game_data(Game::Poe1)?);
    state.new_build(Game::Poe1)?;
    state.evaluate_active_build()?;
    state.update_notes("notes".to_owned())?;
    assert!(state.cached_active_output().is_some());
    assert!(state.is_dirty());
    Ok(())
}
