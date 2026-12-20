//! Tests for the desktop undo, redo, and saved builds commands.

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use pob_build::{OldVersion, SavedBuildList, SavedKind};

use crate::tests::loaded_state;

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// A builds directory in the temp directory that the test removes at the end.
struct TempBuilds(PathBuf);

impl TempBuilds {
    fn new(name: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
        Ok(Self(std::env::temp_dir().join(format!(
            "pobrs_desktop_{name}_{}_{nanos}",
            std::process::id()
        ))))
    }
}

impl Drop for TempBuilds {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn undo_and_redo_return_views_with_history_flags() -> TestResult {
    let state = loaded_state()?;
    let start = state.build_view()?.ok_or("missing view")?;
    assert!(!start.session.can_undo && !start.session.can_redo);

    let edited = state.toggle_passive_node(3, 0)?;
    assert!(edited.session.can_undo && !edited.session.can_redo);
    let edited = state.update_notes("changed".to_owned())?;
    assert_eq!(edited.notes, "changed");

    let undone = state.undo_build()?;
    assert_eq!(undone.notes, "Leveling notes");
    assert_eq!(undone.allocated_nodes, vec![1, 2, 3]);
    assert!(undone.session.can_undo && undone.session.can_redo);
    let undone = state.undo_build()?;
    assert_eq!(undone.allocated_nodes, vec![1, 2]);
    assert!(!undone.session.can_undo);
    assert!(state.undo_build().is_err());

    let redone = state.redo_build()?;
    assert_eq!(redone.allocated_nodes, vec![1, 2, 3]);
    let branched = state.toggle_passive_node(2, 0)?;
    assert!(!branched.session.can_redo);
    assert!(state.redo_build().is_err());
    Ok(())
}

#[test]
fn failed_edit_does_not_change_history() -> TestResult {
    let state = loaded_state()?;
    assert!(state.toggle_passive_node(99, 0).is_err());
    assert!(!state.build_view()?.ok_or("missing view")?.session.can_undo);
    Ok(())
}

#[test]
fn saved_builds_round_trip_and_clear_history() -> TestResult {
    let dir = TempBuilds::new("saved")?;
    let state = crate::tests::open_session(&dir.0);
    assert_eq!(
        state.library().list_saved_builds()?,
        SavedBuildList::default()
    );

    let loaded = loaded_state()?;
    loaded.toggle_passive_node(3, 0)?;
    let xml = loaded.export_build()?.xml;
    state.import_build(&xml)?;
    state.update_notes("saved notes".to_owned())?;
    let list = state.save_build("My build")?;
    assert_eq!(state.library().list_saved_builds()?, list);
    assert_eq!(list.builds[0].path, "My build");

    state.toggle_passive_node(2, 0)?;
    let view = state.load_saved_build("My build", OldVersion::Convert)?;
    assert_eq!(view.notes, "saved notes");
    assert_eq!(view.allocated_nodes, vec![1, 2, 3]);
    assert!(!view.session.can_undo && !view.session.can_redo);

    assert!(
        state
            .load_saved_build("missing", OldVersion::Convert)
            .is_err()
    );
    assert!(
        state
            .load_saved_build("../My build", OldVersion::Convert)
            .is_err()
    );
    assert!(state.save_build("../escape").is_err());
    let delete = |path| state.delete_saved(SavedKind::Build, path);
    assert!(delete("../My build").is_err());
    assert_eq!(delete("My build")?, SavedBuildList::default());
    assert!(delete("My build").is_err());
    Ok(())
}
