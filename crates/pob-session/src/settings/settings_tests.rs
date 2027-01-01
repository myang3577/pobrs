//! Tests for saved settings and reopening a build at startup.

use pob_build::{OldVersion, SavedKind};
use pob_core::Game;
use pob_fixtures::DesktopFixture;

use super::{BuildSort, Settings, SettingsStore, WindowPlace};
use crate::assets::AssetStore;
use crate::database::{DatabaseCategory, EntryId};
use crate::{BuildSession, Sessions};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn session(dir: &DesktopFixture) -> BuildSession {
    crate::tests::open_session(dir.root())
}

/// The sessions of the process, which share the settings of the user folder `dir`.
fn sessions(dir: &DesktopFixture) -> Sessions {
    Sessions::new(dir.root(), AssetStore::default())
}

#[test]
fn settings_ignore_unknown_keys() -> TestResult {
    let dir = DesktopFixture::new("unknown_settings")?;
    let path = dir.root().join("settings.json");
    std::fs::write(
        &path,
        r#"{"last_build":"Alpha","poe1_data_dir":"/old/poe1","poe2_data_dir":"/old/poe2",
            "poe_ninja_leagues":{"poe1":"settlers"}}"#,
    )?;

    let store = SettingsStore::open(path.clone());
    assert_eq!(store.snapshot().last_build.as_deref(), Some("Alpha"));

    store.remember_last_build(Some("Beta"))?;
    let contents: serde_json::Value = serde_json::from_slice(&std::fs::read(path)?)?;
    assert_eq!(
        contents,
        serde_json::json!({
            "last_build": "Beta",
            "build_sort": "name",
            "auto_update": true,
            "atlas_panel_open": true,
            "rail_expanded": true,
            "zoom_percent": 100,
            "window": null,
            "planner_folder": null,
            "overlay": {
                "enabled": false,
                "poe1_league": null,
                "poe2_league": null,
                "check_price_key": null,
                "open_wiki_key": null,
                "open_database_key": null,
                "open_settings_key": null,
                "chat_keys": null
            },
            "database_viewed": {}
        })
    );
    Ok(())
}

#[test]
fn settings_write_is_atomic_and_skipped_when_unchanged() -> TestResult {
    let dir = DesktopFixture::new("settings_atomic")?;
    let path = dir.root().join("settings.json");
    let tmp = path.with_file_name("settings.json.tmp");
    let store = SettingsStore::open(path.clone());

    store.remember_last_build(Some("Alpha"))?;
    assert_eq!(
        SettingsStore::open(path.clone()).snapshot(),
        store.snapshot()
    );
    assert!(!tmp.exists(), "no temporary file stays behind");

    // A directory in place of the settings file makes any write fail.
    std::fs::remove_file(&path)?;
    std::fs::create_dir(&path)?;
    store.remember_last_build(Some("Alpha"))?;
    assert!(path.is_dir(), "an unchanged value is not rewritten");
    assert!(!tmp.exists());
    Ok(())
}

#[test]
fn failed_settings_write_keeps_the_old_value_and_no_temporary_file() -> TestResult {
    let dir = DesktopFixture::new("settings_write_fails")?;
    let path = dir.root().join("settings.json");
    let store = SettingsStore::open(path.clone());
    store.remember_last_build(Some("Alpha"))?;

    // The rename fails because the target is a directory.
    std::fs::remove_file(&path)?;
    std::fs::create_dir(&path)?;
    assert!(store.remember_last_build(Some("Beta")).is_err());
    assert_eq!(store.snapshot().last_build.as_deref(), Some("Alpha"));
    assert!(!path.with_file_name("settings.json.tmp").exists());
    Ok(())
}

#[test]
fn an_unreadable_settings_file_is_reported_and_never_replaced() -> TestResult {
    let dir = DesktopFixture::new("invalid_settings")?;
    let path = dir.root().join("settings.json");
    std::fs::write(&path, "{ not json")?;
    let store = SettingsStore::open(path.clone());
    assert_eq!(store.snapshot(), Settings::default());
    let error = store.error().ok_or("missing settings error")?;
    assert!(
        error.contains("Couldn't read settings file") && error.contains("settings.json"),
        "{error}"
    );

    store.remember_build_sort(BuildSort::Level)?;
    assert_eq!(store.build_sort(), BuildSort::Level);
    assert_eq!(std::fs::read_to_string(&path)?, "{ not json");

    let state = session(&dir);
    assert_eq!(state.status()?.settings_error, Some(error));
    assert_eq!(
        SettingsStore::open(dir.root().join("missing.json")).error(),
        None
    );
    Ok(())
}

#[test]
fn the_build_sort_is_remembered() -> TestResult {
    let dir = DesktopFixture::new("build_sort")?;
    let state = session(&dir);
    assert_eq!(state.build_sort(), BuildSort::Name);
    state.remember_build_sort(BuildSort::Edited)?;
    assert_eq!(session(&dir).build_sort(), BuildSort::Edited);
    Ok(())
}

#[test]
fn the_atlas_panel_is_open_until_the_user_closes_it() -> TestResult {
    let dir = DesktopFixture::new("tree_panel")?;
    std::fs::write(
        dir.root().join("settings.json"),
        r#"{"build_sort":"level"}"#,
    )?;
    let state = session(&dir);
    assert!(
        state.atlas_panel_open(),
        "a file without the key keeps the default"
    );
    state.remember_atlas_panel_open(false)?;
    let next = session(&dir);
    assert!(!next.atlas_panel_open());
    assert_eq!(next.build_sort(), BuildSort::Level);
    Ok(())
}

#[test]
fn the_viewed_entries_of_each_game_start_with_the_last_one() -> TestResult {
    let dir = DesktopFixture::new("database_viewed")?;
    let entry = |key: usize| EntryId {
        category: DatabaseCategory::Uniques,
        key: key.to_string(),
    };
    let state = session(&dir);
    for key in 0..20 {
        state.remember_database_viewed(Game::Poe1, entry(key))?;
    }
    state.remember_database_viewed(Game::Poe1, entry(18))?;
    state.remember_database_viewed(Game::Poe2, entry(1))?;

    let next = session(&dir);
    let viewed = next.database_viewed(Game::Poe1);
    assert_eq!(viewed[..3], [entry(18), entry(19), entry(17)]);
    assert!(viewed.len() < 20, "{viewed:?}");
    assert_eq!(next.database_viewed(Game::Poe2), [entry(1)]);
    Ok(())
}

#[test]
fn the_rail_is_expanded_until_the_user_collapses_it() -> TestResult {
    let dir = DesktopFixture::new("rail_expanded")?;
    let state = session(&dir);
    assert!(state.rail_expanded());
    state.remember_rail_expanded(false)?;
    assert!(!session(&dir).rail_expanded());
    Ok(())
}

#[test]
fn the_zoom_stays_for_the_next_launch() -> TestResult {
    let dir = DesktopFixture::new("zoom")?;
    let app = sessions(&dir);
    assert_eq!(app.zoom_percent(), 100);
    app.set_zoom_percent(125)?;
    assert_eq!(sessions(&dir).zoom_percent(), 125);
    Ok(())
}

#[test]
fn the_place_of_the_window_stays_for_the_next_launch() -> TestResult {
    let dir = DesktopFixture::new("window_place")?;
    let app = sessions(&dir);
    assert_eq!(app.window_place(), None);
    let place = WindowPlace {
        display: "display".to_owned(),
        // A display at the left of the main one has negative places.
        x: -1200,
        y: 40,
        width: 1100,
        height: 800,
        is_maximized: true,
    };
    app.set_window_place(place.clone())?;
    assert_eq!(sessions(&dir).window_place(), Some(place));
    Ok(())
}

#[test]
fn the_planner_folder_of_the_user_stays_for_the_next_launch() -> TestResult {
    let dir = DesktopFixture::new("planner_folder")?;
    let state = session(&dir);
    assert_eq!(state.planner_folder(), None);
    let folder = dir.root().join("BuildPlanner");
    state.remember_planner_folder(folder.clone())?;
    assert_eq!(session(&dir).planner_folder(), Some(folder));
    Ok(())
}

#[test]
fn automatic_updates_are_on_until_the_user_turns_them_off() -> TestResult {
    let dir = DesktopFixture::new("auto_update")?;
    let path = dir.root().join("settings.json");
    std::fs::write(&path, r#"{"build_sort":"level"}"#)?;
    let app = sessions(&dir);
    assert!(
        app.auto_update(),
        "a file without the key keeps the default"
    );

    app.set_auto_update(false)?;
    assert!(!sessions(&dir).auto_update());
    let contents: serde_json::Value = serde_json::from_slice(&std::fs::read(&path)?)?;
    assert_eq!(contents["auto_update"], serde_json::json!(false));
    assert_eq!(contents["build_sort"], serde_json::json!("level"));

    app.set_auto_update(true)?;
    assert!(sessions(&dir).auto_update());
    Ok(())
}

#[test]
fn an_unreadable_settings_file_keeps_automatic_updates_on_and_unchanged() -> TestResult {
    let dir = DesktopFixture::new("auto_update_invalid")?;
    let path = dir.root().join("settings.json");
    std::fs::write(&path, "{ not json")?;
    let app = sessions(&dir);
    assert!(app.auto_update());
    app.set_auto_update(false)?;
    assert!(!app.auto_update(), "the change applies to this launch");
    assert_eq!(std::fs::read_to_string(&path)?, "{ not json");
    Ok(())
}

const BUILD: &str = "<PathOfBuilding><Build level=\"30\" className=\"Marauder\"/></PathOfBuilding>";

type RelaunchedBuild = (Option<String>, u32, Option<String>);

/// The saved name and the level of the active build, and the error, after a launch.
fn relaunch(dir: &DesktopFixture) -> Result<RelaunchedBuild, Box<dyn std::error::Error>> {
    let state = session(dir);
    let error = state.reopen_last_build();
    let view = state.build_view()?.ok_or("missing view")?;
    Ok((view.session.active_build_name, view.level, error))
}

#[test]
fn a_launch_opens_the_saved_build_of_the_last_launch() -> TestResult {
    let dir = DesktopFixture::new("last_build")?;
    let new_build = (None, 1, None);
    assert_eq!(relaunch(&dir)?, new_build);

    let state = session(&dir);
    state.import_build(BUILD)?;
    assert_eq!(relaunch(&dir)?, new_build, "the build is not saved");
    state.save_build("Alpha")?;
    state.update_notes("unsaved".to_owned())?;
    let alpha = (Some("Alpha".to_owned()), 30, None);
    assert_eq!(relaunch(&dir)?, alpha);

    state.library().create_saved_folder("F")?;
    state.rename_saved(SavedKind::Build, "Alpha", "F/Alpha")?;
    state.rename_saved(SavedKind::Folder, "F", "G")?;
    assert_eq!(relaunch(&dir)?.0.as_deref(), Some("G/Alpha"));

    state.new_build(Game::Poe1)?;
    assert_eq!(relaunch(&dir)?, new_build);
    state.load_saved_build("G/Alpha", OldVersion::Convert)?;
    assert_eq!(relaunch(&dir)?.0.as_deref(), Some("G/Alpha"));
    state.switch_game(Game::Poe2)?;
    assert_eq!(relaunch(&dir)?.0.as_deref(), Some("G/Alpha"));
    state.switch_game(Game::Poe1)?;
    assert_eq!(relaunch(&dir)?.0.as_deref(), Some("G/Alpha"));
    Ok(())
}

#[test]
fn a_last_build_that_does_not_open_is_an_error_and_starts_a_new_build() -> TestResult {
    let dir = DesktopFixture::new("last_build_error")?;
    let state = session(&dir);
    state.import_build(BUILD)?;
    state.save_build("Alpha")?;
    let file = dir.root().join("builds").join("Alpha.xml");
    std::fs::write(&file, "not a build")?;
    let (name, level, error) = relaunch(&dir)?;
    assert_eq!((name, level), (None, 1));
    assert!(error.is_some_and(|err| err.starts_with("Couldn't reopen your last build")));

    std::fs::remove_file(&file)?;
    let (name, _, error) = relaunch(&dir)?;
    assert_eq!(name, None);
    assert!(error.is_some_and(|err| err.contains("'Alpha' not found")));

    state.delete_saved(SavedKind::Build, "Alpha").err();
    state.new_build(Game::Poe1)?;
    assert_eq!(relaunch(&dir)?, (None, 1, None));
    Ok(())
}
