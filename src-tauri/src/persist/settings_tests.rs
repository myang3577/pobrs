//! Tests for remembered data directories and the automatic load at startup.

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use pob_core::Game;
use pob_data_gen::default_tree_version;

use super::settings::SettingsStore;
use crate::DesktopState;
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

    fn state(&self) -> DesktopState {
        DesktopState::new(self.0.join("builds"), self.settings_file())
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
    second.restore_data_dirs(&[]);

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
    second.restore_data_dirs(&[]);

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
    second.restore_data_dirs(&[]);

    let errors = second.status()?.restore_errors;
    assert_eq!(errors.len(), 1, "only the moved directory fails");
    assert_eq!(errors[0].game, Game::Poe1);
    assert_eq!(Some(errors[0].dir.as_str()), temp.0.join("poe1").to_str());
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
    temp.state().restore_data_dirs(&[]);
    Ok(())
}

fn assert_bundled_only_loaded(state: &DesktopState, temp: &TempDir) -> TestResult {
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
    state.restore_data_dirs(&[bundled]);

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
    second.restore_data_dirs(std::slice::from_ref(&bundled));
    let status = second.status()?;
    assert_eq!(status.status.loaded_games, vec![Game::Poe1, Game::Poe2]);
    assert_eq!(status.poe1_data_dir.as_deref(), user_poe1.to_str());
    assert_eq!(status.poe2_data_dir, None);
    assert_eq!(status.restore_errors, []);

    // Removed user override records a restore error instead of silently masking it with bundled.
    std::fs::remove_dir_all(&user_poe1)?;
    let third = temp.state();
    third.restore_data_dirs(&[bundled]);
    let status = third.status()?;
    assert_eq!(status.status.loaded_games, vec![Game::Poe2]);
    assert_eq!(status.restore_errors.len(), 1);
    assert_eq!(status.restore_errors[0].game, Game::Poe1);
    assert_eq!(
        Some(status.restore_errors[0].dir.as_str()),
        user_poe1.to_str()
    );
    Ok(())
}

#[test]
fn missing_or_empty_bundled_data_dir_starts_cleanly() -> TestResult {
    let temp = TempDir::new("empty_bundled")?;
    let empty = temp.0.join("empty_bundled");
    std::fs::create_dir_all(&empty)?;

    let with_empty = temp.state();
    with_empty.restore_data_dirs(&[empty]);
    let empty_status = with_empty.status()?;
    assert_eq!(empty_status.status.loaded_games, []);
    assert_eq!(empty_status.restore_errors, []);

    let missing = temp.0.join("does_not_exist");
    let with_missing = temp.state();
    with_missing.restore_data_dirs(&[missing]);
    let missing_status = with_missing.status()?;
    assert_eq!(missing_status.status.loaded_games, []);
    assert_eq!(missing_status.restore_errors, []);
    Ok(())
}

#[test]
fn empty_first_bundled_candidate_falls_through_to_valid_candidate_per_game() -> TestResult {
    let temp = TempDir::new("bundled_fallthrough")?;
    let empty = temp.0.join("empty_first");
    std::fs::create_dir_all(&empty)?;
    temp.write_game_data(Game::Poe1, "second_poe1")?;
    temp.write_game_data(Game::Poe2, "third_poe2")?;

    let state = temp.state();
    state.restore_data_dirs(&[empty, temp.0.join("second_poe1"), temp.0.join("third_poe2")]);

    assert_bundled_only_loaded(&state, &temp)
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
