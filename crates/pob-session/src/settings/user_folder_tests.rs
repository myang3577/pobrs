//! Tests for the user folder, its location file, and a change of the user folder.

use std::fs;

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
    for name in ["builds", "shared-items", "shared-item-sets"] {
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

#[test]
fn a_folder_change_switches_the_library_and_settings_and_moves_no_file() -> TestResult {
    let dir = DesktopFixture::new("user_folder_change")?;
    let first = dir.root().join("first");
    let second = dir.root().join("second");
    fs::create_dir(&first)?;
    fs::create_dir(&second)?;
    let sessions = Sessions::new(UserFolder::open(&first)?.root(), AssetStore::default());
    let (_, state) = sessions.open(SessionKind::Window, Game::Poe1);
    let (_, other) = sessions.open(SessionKind::Window, Game::Poe1);
    state.import_build(BUILD)?;
    state.save_build("Alpha")?;
    state.remember_build_sort(BuildSort::Class)?;

    let second = UserFolder::open(&second)?;
    other.change_user_folder(&second);
    assert_eq!(state.library().user_folder(), second);
    assert_eq!(state.library().builds_dir(), second.builds_dir());
    assert_eq!(state.library().list_saved_builds()?.builds.len(), 0);
    assert_eq!(state.build_sort(), BuildSort::Name);
    assert!(first.join("builds/Alpha.xml").is_file());

    // The open build keeps its content but no longer has a saved build.
    let view = state.build_view()?.ok_or("missing view")?;
    assert_eq!(view.session.active_build_name, None);
    assert!(view.session.is_dirty);
    assert_eq!(view.level, 30);

    state.save_build("Beta")?;
    assert!(second.builds_dir().join("Beta.xml").is_file());
    assert!(!first.join("builds/Beta.xml").exists());
    Ok(())
}
