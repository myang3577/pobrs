//! Tests for the user folder, its location file, and a change of the user folder.

use std::fs;

use pob_build::atlas::{AtlasTree, AtlasVariant};
use pob_core::Game;
use pob_fixtures::DesktopFixture;

use super::{BuildSort, LocationFile, UserFolder, UserFolderProblem};
use crate::assets::AssetStore;
use crate::{SessionKind, Sessions};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const BUILD: &str = "<PathOfBuilding><Build level=\"30\" className=\"Marauder\"/></PathOfBuilding>";

#[test]
fn opening_a_folder_creates_the_layout_and_keeps_its_files() -> TestResult {
    let dir = DesktopFixture::new("user_folder_layout")?;
    let root = dir.root().join("pobrs");
    assert!(UserFolder::open(&root).is_err(), "the folder must exist");

    fs::create_dir(&root)?;
    let folder = UserFolder::open(&root)?;
    assert_eq!(folder.root(), root);
    for name in ["builds", "atlas", "shared-items", "shared-item-sets"] {
        assert!(root.join(name).is_dir(), "{name}");
    }

    fs::write(root.join("builds/Mine.xml"), BUILD)?;
    fs::write(root.join("settings.json"), r#"{"build_sort":"level"}"#)?;
    UserFolder::open(&root)?;
    assert_eq!(fs::read_to_string(root.join("builds/Mine.xml"))?, BUILD);
    let sessions = Sessions::new(&root, AssetStore::default());
    let (_, session) = sessions.open(SessionKind::Window, Game::Poe1);
    assert_eq!(session.build_sort(), BuildSort::Level);
    let paths: Vec<String> = sessions
        .library()
        .list_saved_builds()?
        .builds
        .into_iter()
        .map(|build| build.path)
        .collect();
    assert_eq!(paths, ["Mine"]);
    Ok(())
}

#[test]
fn the_location_file_names_the_user_folder() -> TestResult {
    let dir = DesktopFixture::new("user_folder_location")?;
    let app_data = dir.root().join("app data");
    let location = LocationFile::new(&app_data);
    assert_eq!(location.read()?, None);
    assert!(matches!(location.open(), Err(UserFolderProblem::NotPicked)));

    let root = dir.root().join("pobrs");
    fs::create_dir(&root)?;
    location.write(&UserFolder::open(&root)?)?;
    assert_eq!(location.read()?, Some(root.clone()));
    assert_eq!(location.open().map_err(|_| "unusable")?.root(), root);

    fs::remove_dir_all(&root)?;
    assert!(matches!(
        location.open(),
        Err(UserFolderProblem::Unusable(_))
    ));

    fs::write(app_data.join("location.json"), "{")?;
    assert!(location.read().is_err());
    assert!(matches!(
        location.open(),
        Err(UserFolderProblem::Unusable(_))
    ));
    Ok(())
}

/// A fixture with the user folders `first` and `second`.
fn two_folders(
    label: &str,
) -> Result<(DesktopFixture, UserFolder, UserFolder), Box<dyn std::error::Error>> {
    let dir = DesktopFixture::new(label)?;
    let [first, second] = ["first", "second"].map(|name| dir.root().join(name));
    fs::create_dir(&first)?;
    fs::create_dir(&second)?;
    let (first, second) = (UserFolder::open(&first)?, UserFolder::open(&second)?);
    Ok((dir, first, second))
}

#[test]
fn a_folder_change_switches_the_library_and_settings_and_moves_no_file() -> TestResult {
    let (dir, first, second) = two_folders("user_folder_change")?;
    let sessions = Sessions::new(first.root(), AssetStore::default());
    let (_, state) = sessions.open(SessionKind::Window, Game::Poe1);
    let (_, other) = sessions.open(SessionKind::Window, Game::Poe1);
    state.import_build(BUILD)?;
    state.save_build("Alpha")?;
    let atlas = sessions.atlas_session();
    atlas.save_as("FirstAtlas")?;
    state.remember_build_sort(BuildSort::Class)?;

    let location = LocationFile::new(&dir.root().join("app data"));
    assert!(other.change_user_folder(&second, &location)?);
    assert_eq!(location.read()?, Some(second.root().to_path_buf()));
    assert_eq!(state.library().user_folder(), second);
    assert_eq!(state.library().builds_dir(), second.builds_dir());
    assert_eq!(state.library().atlas_dir(), second.atlas_dir());
    assert_eq!(state.library().list_saved_builds()?.builds.len(), 0);
    assert_eq!(state.library().list_atlas_trees()?.trees.len(), 0);
    assert_eq!(state.build_sort(), BuildSort::Name);
    assert!(first.builds_dir().join("Alpha.xml").is_file());
    assert!(first.atlas_dir().join("FirstAtlas.json").is_file());

    // The open build keeps its content but no longer has a saved build.
    let view = state.build_view()?.ok_or("missing view")?;
    assert_eq!(view.session.active_build_name, None);
    assert!(view.session.is_dirty);
    assert_eq!(view.level, 30);
    // So does the open atlas tree.
    assert_eq!(atlas.saved_name(), None);
    assert!(atlas.is_dirty());

    state.save_build("Beta")?;
    state.library().save_new_atlas_tree(
        "SecondAtlas",
        &AtlasTree::new(Game::Poe1, "3_30", AtlasVariant::Ruthless),
    )?;
    assert!(second.builds_dir().join("Beta.xml").is_file());
    assert!(!first.builds_dir().join("Beta.xml").exists());
    assert!(second.atlas_dir().join("SecondAtlas.json").is_file());
    assert!(!first.atlas_dir().join("SecondAtlas.json").exists());
    Ok(())
}

#[test]
fn picking_the_current_folder_again_changes_nothing() -> TestResult {
    let dir = DesktopFixture::new("user_folder_same")?;
    let root = dir.root().join("pobrs");
    fs::create_dir(&root)?;
    let sessions = Sessions::new(UserFolder::open(&root)?.root(), AssetStore::default());
    let (_, state) = sessions.open(SessionKind::Window, Game::Poe1);
    state.import_build(BUILD)?;
    state.save_build("Alpha")?;

    // Another path to the same folder is the same folder.
    let location = LocationFile::new(&dir.root().join("app data"));
    let same = UserFolder::open(&root.join("builds").join(".."))?;
    assert!(!state.change_user_folder(&same, &location)?);
    assert_eq!(location.read()?, None);
    let view = state.build_view()?.ok_or("missing view")?;
    assert_eq!(view.session.active_build_name.as_deref(), Some("Alpha"));
    assert!(!view.session.is_dirty);
    Ok(())
}

#[test]
fn a_location_file_that_cannot_be_written_keeps_the_current_folder() -> TestResult {
    let (dir, first, second) = two_folders("user_folder_location_error")?;
    let sessions = Sessions::new(first.root(), AssetStore::default());
    let (_, state) = sessions.open(SessionKind::Window, Game::Poe1);

    // A file where the app data folder must be makes the write fail.
    let app_data = dir.root().join("app data");
    fs::write(&app_data, "")?;
    let location = LocationFile::new(&app_data);
    assert!(state.change_user_folder(&second, &location).is_err());
    assert_eq!(state.library().user_folder(), first);
    Ok(())
}
