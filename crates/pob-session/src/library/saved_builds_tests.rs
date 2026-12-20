//! Tests for saved-build dirty state, non-mutating comparison evaluation, and XML file I/O.

use std::cell::Cell;
use std::path::PathBuf;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use pob_build::{GameData, OldVersion, SavedBuildList, SavedKind};
use pob_core::Game;
use pob_data_gen::default_tree_version;

use crate::settings::view_state::ViewStateChange;
use crate::tests::test_data_internal;
use crate::{SessionKind, Sessions};

type TestResult = Result<(), Box<dyn std::error::Error>>;

thread_local! {
    static AFTER_SAVE_WRITE: Cell<Option<Box<dyn FnOnce()>>> = const { Cell::new(None) };
}

pub(super) fn after_save_write() {
    if let Some(after_write) = AFTER_SAVE_WRITE.take() {
        after_write();
    }
}

const BUILD_A: &str = "<PathOfBuilding><Build level=\"30\" className=\"Marauder\" \
    mainSocketGroup=\"1\"/>\
    <Tree activeSpec=\"1\"><Spec treeVersion=\"3_30\" classId=\"1\" nodes=\"1,2\"/></Tree>\
    <Notes>Build A</Notes></PathOfBuilding>";

const BUILD_B: &str = "<PathOfBuilding><Build level=\"45\" className=\"Marauder\" \
    mainSocketGroup=\"1\"/>\
    <Tree activeSpec=\"1\"><Spec treeVersion=\"3_30\" classId=\"1\" nodes=\"1\"/></Tree>\
    <Notes>Build B</Notes></PathOfBuilding>";

const POE2_BUILD: &str = "<PathOfBuilding2><Build level=\"20\" className=\"Sorceress\" \
    mainSocketGroup=\"1\"/>\
    <Tree activeSpec=\"1\"><Spec treeVersion=\"1_0\" classId=\"1\" nodes=\"1\"/></Tree></PathOfBuilding2>";

struct TempDir(PathBuf);

impl TempDir {
    fn new(label: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
        Ok(Self(std::env::temp_dir().join(format!(
            "pobrs_persist_{label}_{}_{nanos}",
            std::process::id()
        ))))
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The paths of the builds in the list.
fn paths(list: &SavedBuildList) -> Vec<&str> {
    list.builds.iter().map(|b| b.path.as_str()).collect()
}

#[test]
fn save_and_load_update_active_build_name_and_dirty_state() -> TestResult {
    let dir = TempDir::new("dirty")?;
    let state = crate::tests::open_session(&dir.0);
    state.import_build(BUILD_A)?;
    let initial = state.build_view()?.ok_or("missing view")?;
    assert!(!initial.session.is_dirty);
    assert_eq!(initial.session.active_build_name, None);

    let edited = state.update_notes("Edited".to_owned())?;
    assert!(edited.session.is_dirty);
    assert!(state.is_dirty());

    state.save_build("Alpha")?;
    let after_save = state.build_view()?.ok_or("missing view")?;
    assert!(!after_save.session.is_dirty);
    assert_eq!(
        after_save.session.active_build_name.as_deref(),
        Some("Alpha")
    );

    // Editing again makes it dirty while preserving the saved name.
    let redirtied = state.update_notes("More edits".to_owned())?;
    assert!(redirtied.session.is_dirty);
    assert_eq!(
        redirtied.session.active_build_name.as_deref(),
        Some("Alpha")
    );

    let reloaded = state.load_saved_build("Alpha", OldVersion::Convert)?;
    assert!(!reloaded.session.is_dirty);
    assert_eq!(reloaded.session.active_build_name.as_deref(), Some("Alpha"));
    assert_eq!(reloaded.notes, "Edited");
    Ok(())
}

#[test]
fn deleting_a_build_waits_for_its_save_to_update_the_session() -> TestResult {
    let dir = TempDir::new("save_delete")?;
    let sessions = Sessions::new(&dir.0, crate::assets::AssetStore::default());
    let (_, saving) = sessions.open(SessionKind::Window, Game::Poe1);
    let (_, deleting) = sessions.open(SessionKind::Window, Game::Poe1);
    saving.import_build(BUILD_A)?;
    saving.save_build("Alpha")?;
    deleting.load_saved_build("Alpha", OldVersion::Convert)?;
    saving.update_notes("Save in progress".to_owned())?;

    let (written, wait_for_write) = mpsc::sync_channel(0);
    let (deleted, wait_for_delete) = mpsc::channel();
    std::thread::scope(|threads| -> TestResult {
        let save = threads.spawn(|| {
            AFTER_SAVE_WRITE.set(Some(Box::new(move || {
                assert!(written.send(()).is_ok());
                assert_eq!(
                    wait_for_delete.recv_timeout(Duration::from_secs(1)),
                    Err(RecvTimeoutError::Timeout),
                    "delete completed before the saving session was updated"
                );
            })));
            saving.save_active_build()
        });
        wait_for_write.recv()?;
        let result = deleting.delete_saved(SavedKind::Build, "Alpha");
        let _ = deleted.send(());
        assert_eq!(result?, SavedBuildList::default());
        assert!(save.join().map_err(|_| "save thread panicked")??);
        Ok(())
    })?;

    for session in [&saving, &deleting] {
        let view = session.build_view()?.ok_or("missing view")?;
        assert_eq!(view.session.active_build_name, None);
        assert!(view.session.is_dirty);
    }
    let (_, reopened) = sessions.open(SessionKind::Window, Game::Poe1);
    assert_eq!(reopened.reopen_last_build(), None);
    Ok(())
}

/// A change of the search of the tree reports that the build is unsaved, and a change of the zoom
/// does not.
#[test]
fn a_tree_search_makes_a_saved_build_unsaved() -> TestResult {
    let dir = TempDir::new("search")?;
    let state = crate::tests::open_session(&dir.0);
    state.import_build(BUILD_A)?;
    state.save_build("Alpha")?;
    let camera = ViewStateChange::TreeCamera {
        zoom_level: 1.0,
        zoom_x: 2.0,
        zoom_y: 3.0,
    };
    assert!(!state.set_view_state(camera)?.is_dirty);
    let search = |search: &str| ViewStateChange::TreeSearch {
        search: search.to_owned(),
    };
    assert!(state.set_view_state(search("life"))?.is_dirty);
    assert!(state.build_view()?.ok_or("missing view")?.session.is_dirty);
    assert!(!state.set_view_state(search(""))?.is_dirty);
    Ok(())
}

#[test]
fn save_does_not_replace_another_saved_build() -> TestResult {
    let dir = TempDir::new("overwrite")?;
    let state = crate::tests::open_session(&dir.0);
    state.import_build(BUILD_A)?;
    state.save_build("Alpha")?;
    state.import_build(BUILD_B)?;
    let error = state.save_build(" Alpha ").err().ok_or("overwrote Alpha")?;
    assert!(
        error.to_string().contains("'Alpha' already exists"),
        "{error}"
    );

    // The failed save does not give the name to the active build.
    let active = state.build_view()?.ok_or("missing view")?;
    assert_eq!(active.session.active_build_name, None);
    state.save_build("Beta")?;
    assert!(state.save_build("Alpha").is_err());
    assert_eq!(
        state.load_saved_build("Alpha", OldVersion::Convert)?.notes,
        "Build A"
    );

    // The active build replaces its own saved build.
    state.update_notes("Edited".to_owned())?;
    state.save_build("Alpha")?;
    assert_eq!(
        state.load_saved_build("Alpha", OldVersion::Convert)?.notes,
        "Edited"
    );
    Ok(())
}

fn unknown_tree_error() -> String {
    format!(
        "Path of Exile 1 passive tree 3_10 is not available (available: {})",
        default_tree_version(Game::Poe1)
    )
}

#[test]
fn saved_build_of_an_unknown_tree_version_is_an_error_and_keeps_the_active_build() -> TestResult {
    let dir = TempDir::new("unknown_tree")?;
    let state = crate::tests::open_session(&dir.0);
    state.import_build(&BUILD_B.replace("treeVersion=\"3_30\"", "treeVersion=\"3_10\""))?;
    state.save_build("Old")?;
    state.import_build(BUILD_A)?;
    state
        .lock()?
        .load_game_data(test_data_internal(Game::Poe1)?);

    let error = unknown_tree_error();
    assert_eq!(
        state
            .load_saved_build("Old", OldVersion::Convert)
            .map_err(|err| err.to_string()),
        Err(error.clone())
    );

    let active = state.build_view()?.ok_or("missing view")?;
    assert_eq!(active.notes, "Build A");
    assert!(active.evaluated);
    Ok(())
}

#[test]
fn open_build_of_an_unknown_tree_version_is_an_error_after_the_data_loads() -> TestResult {
    let dir = TempDir::new("unknown_open_tree")?;
    let state = crate::tests::open_session(&dir.0);
    state.import_build(&BUILD_B.replace("treeVersion=\"3_30\"", "treeVersion=\"3_10\""))?;
    state
        .lock()?
        .load_game_data(test_data_internal(Game::Poe1)?);

    let error = unknown_tree_error();
    assert_eq!(
        state.build_view().map_err(|err| err.to_string()),
        Err(error.clone())
    );
    assert_eq!(
        state
            .with_game_tree(Game::Poe1, |_, _| ())
            .map_err(|err| err.to_string()),
        Err(error.clone())
    );
    let exported = state.export_build()?;
    assert!(exported.xml.contains("treeVersion=\"3_10\""));
    Ok(())
}

#[test]
fn deleting_the_active_saved_build_makes_the_build_unsaved() -> TestResult {
    let dir = TempDir::new("delete_active")?;
    let state = crate::tests::open_session(&dir.0);
    state.import_build(BUILD_A)?;
    state.save_build("Alpha")?;
    state.save_build("Beta")?;

    assert_eq!(
        paths(&state.delete_saved(SavedKind::Build, "Alpha")?),
        ["Beta"]
    );
    let kept = state.build_view()?.ok_or("missing view")?;
    assert_eq!(kept.session.active_build_name.as_deref(), Some("Beta"));
    assert!(!kept.session.is_dirty);

    state.delete_saved(SavedKind::Build, "Beta")?;
    let view = state.build_view()?.ok_or("missing view")?;
    assert_eq!(view.session.active_build_name, None);
    assert!(view.session.is_dirty);
    assert!(state.is_dirty());
    Ok(())
}

#[test]
fn saves_the_active_build_at_its_own_path() -> TestResult {
    let dir = TempDir::new("save_active")?;
    let state = crate::tests::open_session(&dir.0);
    state.import_build(BUILD_A)?;
    assert!(!state.save_active_build()?);
    assert_eq!(
        state.library().list_saved_builds()?,
        SavedBuildList::default()
    );

    state.save_build("Alpha")?;
    state.update_notes("Edited".to_owned())?;
    assert!(state.save_active_build()?);
    assert!(!state.is_dirty());
    assert_eq!(
        state.load_saved_build("Alpha", OldVersion::Convert)?.notes,
        "Edited"
    );
    Ok(())
}

#[test]
fn the_active_build_follows_the_renames_of_its_saved_build() -> TestResult {
    let dir = TempDir::new("rename_active")?;
    let state = crate::tests::open_session(&dir.0);
    let active = || -> Result<(Option<String>, bool), Box<dyn std::error::Error>> {
        let session = state.build_view()?.ok_or("missing view")?.session;
        Ok((session.active_build_name, session.is_dirty))
    };
    let named = |name: &str, dirty| (Some(name.to_owned()), dirty);
    state.import_build(BUILD_A)?;
    state.save_build("Alpha")?;
    state.library().create_saved_folder("F")?;
    state.rename_saved(SavedKind::Build, "Alpha", "F/Beta")?;
    assert_eq!(active()?, named("F/Beta", false));
    state.update_notes("Edited".to_owned())?;
    state.rename_saved(SavedKind::Folder, "F", "G")?;
    assert_eq!(active()?, named("G/Beta", true));

    // A copy or another build with a similar path does not change the active build.
    state
        .library()
        .copy_saved(SavedKind::Build, "G/Beta", "G")?;
    state.library().copy_saved(SavedKind::Folder, "G", "Copy")?;
    state.rename_saved(SavedKind::Build, "G", "H")?;
    state.delete_saved(SavedKind::Build, "H")?;
    assert_eq!(active()?, named("G/Beta", true));
    let list = state.save_build("G/Beta")?;
    assert_eq!(paths(&list), ["Copy/Beta", "G/Beta"]);
    assert_eq!(active()?, named("G/Beta", false));

    state.delete_saved(SavedKind::Folder, "G")?;
    assert_eq!(active()?, (None, true));
    assert!(state.rename_saved(SavedKind::Build, "G/Beta", "X").is_err());
    Ok(())
}

#[test]
fn saved_names_are_trimmed_for_the_active_build() -> TestResult {
    let dir = TempDir::new("trimmed")?;
    let state = crate::tests::open_session(&dir.0);
    state.import_build(BUILD_A)?;

    assert_eq!(paths(&state.save_build(" Alpha ")?), ["Alpha"]);
    let saved = state.build_view()?.ok_or("missing view")?;
    assert_eq!(saved.session.active_build_name.as_deref(), Some("Alpha"));

    state.delete_saved(SavedKind::Build, "Alpha")?;
    let view = state.build_view()?.ok_or("missing view")?;
    assert_eq!(view.session.active_build_name, None);
    assert!(view.session.is_dirty);
    Ok(())
}

#[test]
fn export_and_import_build_file_round_trip_without_marking_saved() -> TestResult {
    let dir = TempDir::new("files")?;
    let state = crate::tests::open_session(&dir.0);
    state.import_build(BUILD_A)?;
    state.save_build("SavedA")?;
    state.update_notes("File export note".to_owned())?;
    assert!(state.is_dirty());

    let xml_path = dir.0.join("exports").join("build.xml");
    state.export_build_file(&xml_path)?;
    assert!(xml_path.exists());
    // Exporting to a standalone file does not clear dirty state or change active_build_name.
    let after_export = state.build_view()?.ok_or("missing view")?;
    assert!(after_export.session.is_dirty);
    assert_eq!(
        after_export.session.active_build_name.as_deref(),
        Some("SavedA")
    );

    let other = crate::tests::open_session(&dir.0.join("other"));
    let summary = other.import_build_file(&xml_path, OldVersion::Convert)?;
    assert_eq!(summary.level, 30);
    let imported = other.build_view()?.ok_or("missing imported view")?;
    assert_eq!(imported.notes, "File export note");
    assert!(!imported.session.is_dirty);
    assert_eq!(imported.session.active_build_name, None);

    assert!(
        other
            .import_build_file(&dir.0.join("missing.xml"), OldVersion::Convert)
            .is_err()
    );
    Ok(())
}

/// A `PoE` 2 test data in which node 3, linked only from node 2, gives Strength.
fn poe2_data_with_strength_on_node_3() -> Result<GameData, Box<dyn std::error::Error>> {
    let mut game_data = test_data_internal(Game::Poe2)?;
    for tree in std::iter::once(&mut game_data.tree).chain(game_data.trees.loaded_mut()) {
        let node = tree.nodes.iter_mut().find(|node| node.id == 3);
        node.ok_or("no node 3")?.stats = vec!["+10 to Strength".to_owned()];
    }
    Ok(game_data)
}

/// Like upstream, a loaded saved build drops the passive nodes without a path to a start node.
#[test]
fn a_loaded_saved_build_drops_the_nodes_without_a_path() -> TestResult {
    let dir = TempDir::new("disconnected_compare")?;
    let state = crate::tests::open_session(&dir.0);
    let disconnected = POE2_BUILD.replace("nodes=\"1\"", "nodes=\"1,3\"");
    state
        .library()
        .with_saved_builds(|builds| builds.save("Disconnected", &disconnected))?;
    state
        .lock()?
        .load_game_data(poe2_data_with_strength_on_node_3()?);
    state.import_build(POE2_BUILD)?;
    let active = state.build_view()?.ok_or("missing view")?;

    assert_eq!(
        state
            .load_saved_build("Disconnected", OldVersion::Convert)?
            .stats
            .get("Str"),
        active.stats.get("Str")
    );
    Ok(())
}

#[test]
fn a_build_file_before_the_live_game_version_opens_only_when_converted() -> TestResult {
    let dir = TempDir::new("old_version")?;
    let state = crate::tests::open_session(&dir.0);
    state.import_build(BUILD_A)?;
    let path = dir.0.join("old.xml");
    std::fs::create_dir_all(&dir.0)?;
    std::fs::write(
        &path,
        BUILD_B.replace("<Build ", "<Build targetVersion=\"2_6\" "),
    )?;

    let asked = state.import_build_file(&path, OldVersion::Ask);
    assert!(
        matches!(
            asked,
            Err(crate::SessionError::Build(pob_build::BuildError::OldGameVersion { ref convert_to }))
                if convert_to.as_str() == "3.30"
        ),
        "{asked:?}"
    );
    assert_eq!(state.build_view()?.ok_or("missing view")?.notes, "Build A");

    state.import_build_file(&path, OldVersion::Convert)?;
    assert_eq!(state.build_view()?.ok_or("missing view")?.notes, "Build B");
    assert!(
        state
            .lock()?
            .export_build_xml()?
            .contains("targetVersion=\"3_0\"")
    );
    Ok(())
}
