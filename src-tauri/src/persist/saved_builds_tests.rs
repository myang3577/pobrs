//! Tests for saved-build dirty state, non-mutating comparison evaluation, and XML file I/O.

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use pob_app::{GameBundle, SavedBuildList, SavedKind};
use pob_core::Game;
use pob_data_gen::default_tree_version;

use crate::DesktopState;
use crate::persist::view_state::ViewStateChange;
use crate::tests::test_bundle_internal;

type TestResult = Result<(), Box<dyn std::error::Error>>;

const BUILD_A: &str = "<PathOfBuilding><Build level=\"30\" className=\"Marauder\" \
    mainSocketGroup=\"1\"/>\
    <Tree activeSpec=\"1\"><Spec classId=\"1\" nodes=\"1,2\"/></Tree>\
    <Notes>Build A</Notes></PathOfBuilding>";

const BUILD_B: &str = "<PathOfBuilding><Build level=\"45\" className=\"Marauder\" \
    mainSocketGroup=\"1\"/>\
    <Tree activeSpec=\"1\"><Spec classId=\"1\" nodes=\"1\"/></Tree>\
    <Notes>Build B</Notes></PathOfBuilding>";

const POE2_BUILD: &str = "<PathOfBuilding2><Build level=\"20\" className=\"Sorceress\" \
    mainSocketGroup=\"1\"/>\
    <Tree activeSpec=\"1\"><Spec classId=\"1\" nodes=\"1\"/></Tree></PathOfBuilding2>";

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
    let state = DesktopState::new(dir.0.join("builds"), dir.0.join("settings.json"));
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

    let reloaded = state.load_saved_build("Alpha")?;
    assert!(!reloaded.session.is_dirty);
    assert_eq!(reloaded.session.active_build_name.as_deref(), Some("Alpha"));
    assert_eq!(reloaded.notes, "Edited");
    Ok(())
}

/// A change of the search of the tree reports that the build is unsaved, and a change of the zoom
/// does not.
#[test]
fn a_tree_search_makes_a_saved_build_unsaved() -> TestResult {
    let dir = TempDir::new("search")?;
    let state = DesktopState::new(dir.0.join("builds"), dir.0.join("settings.json"));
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
    let state = DesktopState::new(dir.0.join("builds"), dir.0.join("settings.json"));
    state.import_build(BUILD_A)?;
    state.save_build("Alpha")?;
    state.import_build(BUILD_B)?;
    let error = state.save_build(" Alpha ").err().ok_or("overwrote Alpha")?;
    assert!(error.contains("'Alpha' already exists"), "{error}");

    // The failed save does not give the name to the active build.
    let active = state.build_view()?.ok_or("missing view")?;
    assert_eq!(active.session.active_build_name, None);
    state.save_build("Beta")?;
    assert!(state.save_build("Alpha").is_err());
    assert_eq!(state.load_saved_build("Alpha")?.notes, "Build A");

    // The active build replaces its own saved build.
    state.update_notes("Edited".to_owned())?;
    state.save_build("Alpha")?;
    assert_eq!(state.load_saved_build("Alpha")?.notes, "Edited");
    Ok(())
}

#[test]
fn evaluate_saved_build_is_read_only_and_checks_bundle_and_name() -> TestResult {
    let dir = TempDir::new("compare")?;
    let state = DesktopState::new(dir.0.join("builds"), dir.0.join("settings.json"));
    state.lock()?.load_bundle(test_bundle_internal(Game::Poe1)?);

    state.import_build(BUILD_B)?;
    state.save_build("SavedB")?;
    state.import_build(POE2_BUILD)?;
    state.save_build("SavedPoe2")?;

    // Active build is Build A with unsaved edits and saved name "Working".
    state.import_build(BUILD_A)?;
    state.save_build("Working")?;
    state.update_notes("Unsaved edit".to_owned())?;
    assert!(state.is_dirty());

    let compared = state.evaluate_saved_build("SavedB")?;
    assert_eq!(compared.level, 45);
    assert!(compared.evaluated);
    assert!(compared.stats.contains_key("Life"));
    assert!(!compared.session.is_dirty);
    assert_eq!(compared.session.active_build_name, None);

    // Active build, its dirty state, and its saved name must remain untouched.
    let active = state.build_view()?.ok_or("missing active view")?;
    assert_eq!(active.level, 30);
    assert_eq!(active.notes, "Unsaved edit");
    assert!(active.session.is_dirty);
    assert_eq!(active.session.active_build_name.as_deref(), Some("Working"));

    assert!(state.evaluate_saved_build("missing").is_err());
    // A build of the other game is rejected before its missing game data is reported.
    let cross_game = state.evaluate_saved_build("SavedPoe2");
    assert_eq!(
        cross_game,
        Err("SavedPoe2 is a PoE 2 build. Switch game to compare.".to_owned())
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
    let state = DesktopState::new(dir.0.join("builds"), dir.0.join("settings.json"));
    state.import_build(&BUILD_B.replace("<Spec ", "<Spec treeVersion=\"3_10\" "))?;
    state.save_build("Old")?;
    state.import_build(BUILD_A)?;
    state.lock()?.load_bundle(test_bundle_internal(Game::Poe1)?);

    let error = unknown_tree_error();
    assert_eq!(state.evaluate_saved_build("Old"), Err(error.clone()));
    assert_eq!(state.compare_saved_build("Old"), Err(error.clone()));
    assert_eq!(state.load_saved_build("Old"), Err(error.clone()));

    let active = state.build_view()?.ok_or("missing view")?;
    assert_eq!(active.notes, "Build A");
    assert!(active.evaluated);
    Ok(())
}

#[test]
fn open_build_of_an_unknown_tree_version_is_an_error_after_the_data_loads() -> TestResult {
    let dir = TempDir::new("unknown_open_tree")?;
    let state = DesktopState::new(dir.0.join("builds"), dir.0.join("settings.json"));
    state.import_build(&BUILD_B.replace("<Spec ", "<Spec treeVersion=\"3_10\" "))?;
    state.lock()?.load_bundle(test_bundle_internal(Game::Poe1)?);

    let error = unknown_tree_error();
    assert_eq!(state.build_view(), Err(error.clone()));
    assert_eq!(state.tree_viewport_data(Game::Poe1), Err(error.clone()));
    let exported = state.export_build()?;
    assert!(exported.xml.contains("treeVersion=\"3_10\""));
    Ok(())
}

#[test]
fn deleting_the_active_saved_build_makes_the_build_unsaved() -> TestResult {
    let dir = TempDir::new("delete_active")?;
    let state = DesktopState::new(dir.0.join("builds"), dir.0.join("settings.json"));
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
    let state = DesktopState::new(dir.0.join("builds"), dir.0.join("settings.json"));
    state.import_build(BUILD_A)?;
    assert_eq!(state.save_active_build(), Ok(false));
    assert_eq!(state.list_saved_builds()?, SavedBuildList::default());

    state.save_build("Alpha")?;
    state.update_notes("Edited".to_owned())?;
    assert_eq!(state.save_active_build(), Ok(true));
    assert!(!state.is_dirty());
    assert_eq!(state.load_saved_build("Alpha")?.notes, "Edited");
    Ok(())
}

#[test]
fn the_active_build_follows_the_renames_of_its_saved_build() -> TestResult {
    let dir = TempDir::new("rename_active")?;
    let state = DesktopState::new(dir.0.join("builds"), dir.0.join("settings.json"));
    let active = || -> Result<(Option<String>, bool), String> {
        let session = state.build_view()?.ok_or("missing view")?.session;
        Ok((session.active_build_name, session.is_dirty))
    };
    let named = |name: &str, dirty| (Some(name.to_owned()), dirty);
    state.import_build(BUILD_A)?;
    state.save_build("Alpha")?;
    state.create_saved_folder("F")?;
    state.rename_saved(SavedKind::Build, "Alpha", "F/Beta")?;
    assert_eq!(active()?, named("F/Beta", false));
    state.update_notes("Edited".to_owned())?;
    state.rename_saved(SavedKind::Folder, "F", "G")?;
    assert_eq!(active()?, named("G/Beta", true));

    // A copy or another build with a similar path does not change the active build.
    state.copy_saved(SavedKind::Build, "G/Beta", "G")?;
    state.copy_saved(SavedKind::Folder, "G", "Copy")?;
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
    let state = DesktopState::new(dir.0.join("builds"), dir.0.join("settings.json"));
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
    let state = DesktopState::new(dir.0.join("builds"), dir.0.join("settings.json"));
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

    let other = DesktopState::new(dir.0.join("builds2"), dir.0.join("settings2.json"));
    let summary = other.import_build_file(&xml_path)?;
    assert_eq!(summary.level, 30);
    let imported = other.build_view()?.ok_or("missing imported view")?;
    assert_eq!(imported.notes, "File export note");
    assert!(!imported.session.is_dirty);
    assert_eq!(imported.session.active_build_name, None);

    assert!(other.import_build_file(&dir.0.join("missing.xml")).is_err());
    Ok(())
}

#[test]
fn compare_saved_build_diffs_against_the_active_build_without_changing_it() -> TestResult {
    let dir = TempDir::new("structural_compare")?;
    let state = DesktopState::new(dir.0.join("builds"), dir.0.join("settings.json"));
    state.import_build(POE2_BUILD)?;
    state.save_build("SavedPoe2")?;
    state.import_build(BUILD_B)?;
    state.save_build("SavedB")?;
    state.lock()?.load_bundle(test_bundle_internal(Game::Poe1)?);
    state.import_build(BUILD_A)?;
    state.update_notes("Unsaved edit".to_owned())?;

    let diff = state.compare_saved_build("SavedB")?;
    assert!(diff.same_game);
    assert_eq!((diff.level_base, diff.level_target), (30, 45));
    assert_eq!(diff.tree.removed_nodes, vec![2]);
    assert_eq!(diff.tree.added_nodes, [] as [u32; 0]);
    assert_ne!(diff.stats, [] as [pob_app::BuildStatDelta; 0]);

    let active = state.build_view()?.ok_or("missing active view")?;
    assert_eq!(active.level, 30);
    assert_eq!(active.notes, "Unsaved edit");
    assert!(active.session.is_dirty);
    assert!(active.session.can_undo);

    assert!(state.compare_saved_build("missing").is_err());
    assert!(state.compare_saved_build("  ").is_err());
    assert_eq!(
        state.compare_saved_build("SavedPoe2"),
        Err("SavedPoe2 is a PoE 2 build. Switch game to compare.".to_owned())
    );
    Ok(())
}

fn setup_saved_b(label: &str) -> Result<(TempDir, DesktopState), Box<dyn std::error::Error>> {
    let dir = TempDir::new(label)?;
    let state = DesktopState::new(dir.0.join("builds"), dir.0.join("settings.json"));
    state.import_build(BUILD_B)?;
    state.save_build("SavedB")?;
    state.import_build(BUILD_A)?;
    Ok((dir, state))
}

#[test]
fn compare_saved_build_needs_the_game_data() -> TestResult {
    let (_dir, state) = setup_saved_b("structural_compare_data")?;
    assert_eq!(
        state.compare_saved_build("SavedB"),
        Err("load PoE 1 game data to compare".to_owned())
    );
    Ok(())
}

#[test]
fn compare_saved_build_matches_with_uncached_and_cached_active_output() -> TestResult {
    let (_dir, state) = setup_saved_b("structural_compare_cache")?;
    state.lock()?.load_bundle(test_bundle_internal(Game::Poe1)?);
    assert!(state.lock()?.cached_active_output().is_none());

    let uncached_diff = state.compare_saved_build("SavedB")?;
    assert_ne!(uncached_diff.stats, [] as [pob_app::BuildStatDelta; 0]);

    // Populate the active output cache, then compare again.
    let cached_output = state.lock()?.evaluate_active_build()?;
    assert!(cached_output.is_some());
    assert!(state.lock()?.cached_active_output().is_some());

    let cached_diff = state.compare_saved_build("SavedB")?;
    assert_eq!(uncached_diff, cached_diff);

    // Compare directly via AppState::compare_with_document to verify exact parity.
    let target_doc = pob_app::import_build_input(BUILD_B)?;
    let target_output = pob_app::evaluate_build(&target_doc, &test_bundle_internal(Game::Poe1)?)?;
    let direct_diff = state
        .lock()?
        .compare_with_document(&target_doc, Some(&target_output))?;
    assert_eq!(cached_diff, direct_diff);
    Ok(())
}

/// A `PoE` 2 bundle in which node 3, linked only from node 2, gives Strength.
fn poe2_bundle_with_strength_on_node_3() -> Result<GameBundle, Box<dyn std::error::Error>> {
    let mut bundle = test_bundle_internal(Game::Poe2)?;
    for tree in std::iter::once(&mut bundle.tree).chain(bundle.trees.values_mut()) {
        let node = tree.nodes.iter_mut().find(|node| node.id == 3);
        node.ok_or("no node 3")?.stats = vec!["+10 to Strength".to_owned()];
    }
    Ok(bundle)
}

/// Like upstream `CompareEntry:LoadFromXML`, a compared or previewed saved build drops the
/// passive nodes without a path to a start node, as a load does.
#[test]
fn compared_and_previewed_saved_builds_drop_the_nodes_without_a_path() -> TestResult {
    let dir = TempDir::new("disconnected_compare")?;
    let state = DesktopState::new(dir.0.join("builds"), dir.0.join("settings.json"));
    let disconnected = POE2_BUILD.replace("nodes=\"1\"", "nodes=\"1,3\"");
    state.builds.save("Disconnected", &disconnected)?;
    state
        .lock()?
        .load_bundle(poe2_bundle_with_strength_on_node_3()?);
    state.import_build(POE2_BUILD)?;
    let active = state.build_view()?.ok_or("missing view")?;

    let preview = state.evaluate_saved_build("Disconnected")?;
    assert_eq!(preview.stats.get("Str"), active.stats.get("Str"));
    let diff = state.compare_saved_build("Disconnected")?;
    assert_eq!(diff.tree.added_nodes, [] as [u32; 0]);
    assert_eq!(
        state.load_saved_build("Disconnected")?.stats.get("Str"),
        active.stats.get("Str")
    );
    Ok(())
}
