//! Tests for remembered data directories and the automatic load at startup.

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use pob_app::SavedKind;
use pob_core::Game;
use pob_data_gen::default_tree_version;

use super::store::{RestoreError, SettingsStore};
use crate::Workbench;
use crate::tests::test_bundle_internal;

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// A directory in the temp directory that the test removes at the end.
struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "pobrs_settings_{name}_{}_{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir)?;
        Ok(Self(dir))
    }

    fn settings_file(&self) -> PathBuf {
        self.0.join("app").join("settings.json")
    }

    fn state(&self) -> Workbench {
        Workbench::new(self.0.join("builds"), self.settings_file())
    }

    /// A first launch that loads and remembers a data directory for each game.
    fn remember_both_games(&self) -> TestResult {
        self.write_game_data(Game::Poe1, "poe1")?;
        self.write_game_data(Game::Poe2, "poe2")?;
        let first = self.state();
        first.load_game_data(Game::Poe1, &self.0.join("poe1"))?;
        first.load_game_data(Game::Poe2, &self.0.join("poe2"))?;
        Ok(())
    }

    /// Writes the game data files that `load_game_data` reads.
    fn write_game_data(&self, game: Game, name: &str) -> TestResult {
        let dir = self.0.join(name);
        std::fs::create_dir_all(&dir)?;
        let bundle = test_bundle_internal(game)?;
        let tree = serde_json::to_vec(&bundle.tree)?;
        std::fs::write(
            dir.join(format!("tree-{game}-{}.json", default_tree_version(game))),
            tree,
        )?;
        std::fs::write(
            dir.join(format!("game-data-{game}.json")),
            serde_json::to_vec(&bundle.data)?,
        )?;
        pob_fixtures::write_data_files(game, &dir)?;
        Ok(())
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        // Cleanup of a temp directory can fail without affecting the test result.
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn successful_load_is_remembered_in_status_and_file() -> TestResult {
    let temp = TempDir::new("remember")?;
    temp.write_game_data(Game::Poe1, "poe1")?;
    let dir = temp.0.join("poe1");
    let state = temp.state();

    assert_eq!(state.status()?.poe1_data_dir, None);
    assert_eq!(state.status()?.app_version, env!("CARGO_PKG_VERSION"));
    let status = state.load_game_data(Game::Poe1, &dir)?;

    assert_eq!(status.status.loaded_games, vec![Game::Poe1]);
    assert_eq!(status.poe1_data_dir.as_deref(), dir.to_str());
    assert_eq!(status.poe2_data_dir, None);
    let file: serde_json::Value = serde_json::from_slice(&std::fs::read(temp.settings_file())?)?;
    assert_eq!(file["poe1_data_dir"], dir.to_str().unwrap_or_default());
    assert_eq!(file["poe2_data_dir"], serde_json::Value::Null);
    Ok(())
}

#[test]
fn failed_load_is_not_remembered() -> TestResult {
    let temp = TempDir::new("failed")?;
    let state = temp.state();

    assert!(
        state
            .load_game_data(Game::Poe2, &temp.0.join("missing"))
            .is_err()
    );
    assert_eq!(state.status()?.poe2_data_dir, None);
    assert!(!temp.settings_file().exists());
    Ok(())
}

#[test]
fn settings_round_trip_across_restarts() -> TestResult {
    let temp = TempDir::new("round_trip")?;
    temp.remember_both_games()?;

    let second = temp.state();
    let status = second.status()?;
    assert_eq!(
        status.poe1_data_dir.as_deref(),
        temp.0.join("poe1").to_str()
    );
    assert_eq!(
        status.poe2_data_dir.as_deref(),
        temp.0.join("poe2").to_str()
    );
    assert!(
        status.status.loaded_games.is_empty(),
        "nothing loads before restore"
    );
    Ok(())
}

#[test]
fn startup_restore_loads_remembered_directories() -> TestResult {
    let temp = TempDir::new("restore")?;
    temp.remember_both_games()?;

    let second = temp.state();
    second.restore_data_dirs(&Ok(temp.0.join("bundled")));

    assert_eq!(
        second.status()?.status.loaded_games,
        vec![Game::Poe1, Game::Poe2]
    );
    Ok(())
}

#[test]
fn startup_restore_ignores_moved_directories() -> TestResult {
    let temp = TempDir::new("moved")?;
    temp.remember_both_games()?;
    std::fs::remove_dir_all(temp.0.join("poe1"))?;

    let second = temp.state();
    second.restore_data_dirs(&Ok(temp.0.join("bundled")));

    let status = second.status()?;
    assert_eq!(status.status.loaded_games, vec![Game::Poe2]);
    assert_eq!(
        status.poe1_data_dir.as_deref(),
        temp.0.join("poe1").to_str(),
        "the stale path stays, so the form can show it"
    );
    Ok(())
}

#[test]
fn startup_restore_reports_failed_directories_until_a_load_works() -> TestResult {
    let temp = TempDir::new("restore_errors")?;
    temp.remember_both_games()?;
    std::fs::remove_dir_all(temp.0.join("poe1"))?;

    let second = temp.state();
    assert_eq!(second.status()?.restore_errors, []);
    second.restore_data_dirs(&Ok(temp.0.join("bundled")));

    let errors = second.status()?.restore_errors;
    assert_eq!(errors.len(), 1, "only the moved directory fails");
    assert_eq!(errors[0].game, Game::Poe1);
    assert_eq!(errors[0].dir.as_deref(), temp.0.join("poe1").to_str());
    assert_ne!(errors[0].message, "");

    temp.write_game_data(Game::Poe1, "poe1")?;
    let status = second.load_game_data(Game::Poe1, &temp.0.join("poe1"))?;
    assert_eq!(status.restore_errors, []);
    Ok(())
}

#[test]
fn settings_write_is_atomic_and_skipped_when_unchanged() -> TestResult {
    let temp = TempDir::new("atomic")?;
    temp.write_game_data(Game::Poe1, "poe1")?;
    let dir = temp.0.join("poe1");
    let tmp_file = temp.settings_file().with_file_name("settings.json.tmp");
    let state = temp.state();

    state.load_game_data(Game::Poe1, &dir)?;
    assert!(temp.settings_file().exists());
    assert!(!tmp_file.exists(), "no temporary file stays behind");

    // A directory in place of the settings file makes any new write fail. The same value
    // must not write at all.
    std::fs::remove_file(temp.settings_file())?;
    std::fs::create_dir(temp.settings_file())?;
    state.load_game_data(Game::Poe1, &dir)?;
    assert!(
        temp.settings_file().is_dir(),
        "an unchanged value is not rewritten"
    );
    assert!(!tmp_file.exists());
    Ok(())
}

#[test]
fn failed_settings_write_keeps_the_old_value_and_no_temporary_file() -> TestResult {
    let temp = TempDir::new("write_fails")?;
    temp.write_game_data(Game::Poe1, "poe1")?;
    temp.write_game_data(Game::Poe2, "poe2")?;
    let state = temp.state();
    state.load_game_data(Game::Poe1, &temp.0.join("poe1"))?;
    let tmp_file = temp.settings_file().with_file_name("settings.json.tmp");

    // The rename fails because the target is a directory.
    std::fs::remove_file(temp.settings_file())?;
    std::fs::create_dir(temp.settings_file())?;
    let status = state.load_game_data(Game::Poe2, &temp.0.join("poe2"))?;

    assert_eq!(
        status.poe2_data_dir, None,
        "an unsaved directory is not remembered"
    );
    assert!(!tmp_file.exists());
    Ok(())
}

#[test]
fn invalid_settings_file_gives_defaults() -> TestResult {
    let temp = TempDir::new("invalid")?;
    std::fs::create_dir_all(temp.settings_file().parent().ok_or("no parent")?)?;
    std::fs::write(temp.settings_file(), "{ not json")?;

    let store = SettingsStore::open(temp.settings_file());
    assert_eq!(store.snapshot().data_dir(Game::Poe1), None);
    temp.state().restore_data_dirs(&Ok(temp.0.join("bundled")));
    Ok(())
}

fn assert_bundled_only_loaded(state: &Workbench, temp: &TempDir) -> TestResult {
    let status = state.status()?;
    assert_eq!(status.status.loaded_games, vec![Game::Poe1, Game::Poe2]);
    assert_eq!(status.poe1_data_dir, None);
    assert_eq!(status.poe2_data_dir, None);
    assert_eq!(status.restore_errors, []);
    assert!(
        !temp.settings_file().exists(),
        "bundled fallback must not create or mutate settings.json"
    );
    Ok(())
}

#[test]
fn startup_restore_loads_bundled_data_without_mutating_settings() -> TestResult {
    let temp = TempDir::new("bundled_autoload")?;
    temp.write_game_data(Game::Poe1, "bundled")?;
    temp.write_game_data(Game::Poe2, "bundled")?;
    let bundled = temp.0.join("bundled");

    let state = temp.state();
    state.restore_data_dirs(&Ok(bundled.clone()));

    assert_bundled_only_loaded(&state, &temp)
}

#[test]
fn saved_user_data_dir_takes_precedence_over_bundled_data() -> TestResult {
    let temp = TempDir::new("user_override")?;
    temp.write_game_data(Game::Poe1, "user_poe1")?;
    temp.write_game_data(Game::Poe1, "bundled")?;
    temp.write_game_data(Game::Poe2, "bundled")?;
    let user_poe1 = temp.0.join("user_poe1");
    let bundled = temp.0.join("bundled");

    let first = temp.state();
    first.load_game_data(Game::Poe1, &user_poe1)?;

    // Valid user override for PoE 1 wins; PoE 2 falls back to bundled data.
    let second = temp.state();
    second.restore_data_dirs(&Ok(bundled.clone()));
    let status = second.status()?;
    assert_eq!(status.status.loaded_games, vec![Game::Poe1, Game::Poe2]);
    assert_eq!(status.poe1_data_dir.as_deref(), user_poe1.to_str());
    assert_eq!(status.poe2_data_dir, None);
    assert_eq!(status.restore_errors, []);

    // Removed user override records a restore error instead of silently masking it with bundled.
    std::fs::remove_dir_all(&user_poe1)?;
    let third = temp.state();
    third.restore_data_dirs(&Ok(bundled.clone()));
    let status = third.status()?;
    assert_eq!(status.status.loaded_games, vec![Game::Poe2]);
    assert_eq!(status.restore_errors.len(), 1);
    assert_eq!(status.restore_errors[0].game, Game::Poe1);
    assert_eq!(status.restore_errors[0].dir.as_deref(), user_poe1.to_str());
    Ok(())
}

#[test]
fn bundled_data_that_does_not_load_is_reported() -> TestResult {
    let temp = TempDir::new("bundled_errors")?;
    temp.write_game_data(Game::Poe1, "bundled")?;
    let bundled = temp.0.join("bundled");

    let state = temp.state();
    state.restore_data_dirs(&Ok(bundled.clone()));
    let status = state.status()?;
    assert_eq!(status.status.loaded_games, [Game::Poe1]);
    let [error] = status.restore_errors.as_slice() else {
        return Err("expected one restore error".into());
    };
    assert_eq!(error.game, Game::Poe2);
    assert_eq!(error.dir.as_deref(), bundled.to_str());
    assert!(
        error.message.contains("failed to read"),
        "{}",
        error.message
    );
    assert!(!temp.settings_file().exists());
    Ok(())
}

#[test]
fn a_missing_bundled_data_dir_is_reported_for_each_game_that_needs_it() -> TestResult {
    let temp = TempDir::new("no_bundled_dir")?;
    temp.write_game_data(Game::Poe1, "poe1")?;
    temp.state()
        .load_game_data(Game::Poe1, &temp.0.join("poe1"))?;

    let state = temp.state();
    state.restore_data_dirs(&Err(crate::WorkbenchError::ResourceDirectory(
        "no resource directory".to_owned(),
    )));
    let status = state.status()?;
    assert_eq!(status.status.loaded_games, [Game::Poe1]);
    let expected = RestoreError {
        game: Game::Poe2,
        dir: None,
        message: "the app cannot find its resource directory: no resource directory".to_owned(),
    };
    assert_eq!(status.restore_errors, [expected]);
    Ok(())
}

#[test]
fn data_load_refreshes_only_the_untouched_startup_build() -> TestResult {
    let temp = TempDir::new("refresh_blank")?;
    temp.write_game_data(Game::Poe1, "poe1")?;
    let blank = temp.state();
    assert_eq!(
        blank.build_view()?.ok_or("missing view")?.allocated_nodes,
        Vec::<u32>::new()
    );
    blank.load_game_data(Game::Poe1, &temp.0.join("poe1"))?;
    let refreshed = blank.build_view()?.ok_or("missing view")?;
    assert_eq!(refreshed.allocated_nodes, vec![1], "class start from data");
    assert!(refreshed.evaluated);
    assert!(!refreshed.session.is_dirty);

    let edited = temp.state();
    edited.update_notes("keep me".to_owned())?;
    edited.load_game_data(Game::Poe1, &temp.0.join("poe1"))?;
    let kept = edited.build_view()?.ok_or("missing view")?;
    assert_eq!(kept.notes, "keep me");
    assert!(kept.session.is_dirty);
    Ok(())
}

const BUILD: &str = "<PathOfBuilding><Build level=\"30\" className=\"Marauder\"/></PathOfBuilding>";

type RelaunchedBuild = (Option<String>, u32, Option<String>);

/// The saved name and the level of the active build, and the error, after a launch.
fn relaunch(dir: &TempDir) -> Result<RelaunchedBuild, Box<dyn std::error::Error>> {
    let state = dir.state();
    state.reopen_last_build();
    let view = state.build_view()?.ok_or("missing view")?;
    Ok((
        view.session.active_build_name,
        view.level,
        state.status()?.last_build_error,
    ))
}

#[test]
fn a_launch_opens_the_saved_build_of_the_last_launch() -> TestResult {
    let dir = TempDir::new("last_build")?;
    let new_build = (None, 1, None);
    assert_eq!(relaunch(&dir)?, new_build);

    let state = dir.state();
    state.import_build(BUILD)?;
    assert_eq!(relaunch(&dir)?, new_build, "the build is not saved");
    state.save_build("Alpha")?;
    state.update_notes("unsaved".to_owned())?;
    let alpha = (Some("Alpha".to_owned()), 30, None);
    assert_eq!(relaunch(&dir)?, alpha);

    state.create_saved_folder("F")?;
    state.rename_saved(SavedKind::Build, "Alpha", "F/Alpha")?;
    state.rename_saved(SavedKind::Folder, "F", "G")?;
    assert_eq!(relaunch(&dir)?.0.as_deref(), Some("G/Alpha"));

    state.new_build(Game::Poe1)?;
    assert_eq!(relaunch(&dir)?, new_build);
    state.load_saved_build("G/Alpha")?;
    assert_eq!(relaunch(&dir)?.0.as_deref(), Some("G/Alpha"));
    state.switch_game(Game::Poe2)?;
    assert_eq!(relaunch(&dir)?, new_build);
    Ok(())
}

#[test]
fn a_last_build_that_does_not_open_is_an_error_and_starts_a_new_build() -> TestResult {
    let dir = TempDir::new("last_build_error")?;
    let state = dir.state();
    state.import_build(BUILD)?;
    state.save_build("Alpha")?;
    let file = dir.0.join("builds").join("Alpha.xml");
    std::fs::write(&file, "not a build")?;
    let (name, level, error) = relaunch(&dir)?;
    assert_eq!((name, level), (None, 1));
    assert!(error.is_some_and(|err| err.starts_with("The last build did not open")));

    std::fs::remove_file(&file)?;
    let (name, _, error) = relaunch(&dir)?;
    assert_eq!(name, None);
    assert!(error.is_some_and(|err| err.contains("'Alpha' not found")));

    state.delete_saved(SavedKind::Build, "Alpha").err();
    state.new_build(Game::Poe1)?;
    assert_eq!(relaunch(&dir)?, (None, 1, None));
    Ok(())
}
