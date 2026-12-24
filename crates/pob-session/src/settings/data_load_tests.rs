//! Startup game data loading and load errors.

use pob_build::BuildError;
use pob_core::Game;
use pob_fixtures::DesktopFixture;

use super::RestoreError;
use crate::{BuildSession, SessionError, SessionKind, Sessions};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// The sessions of `fixture` and their first session.
fn open(fixture: &DesktopFixture) -> (Sessions, BuildSession) {
    let root = fixture.root();
    let sessions = Sessions::new(root, crate::assets::AssetStore::default());
    let (_, session) = sessions.open(SessionKind::Window, Game::Poe1);
    (sessions, session)
}

#[test]
fn startup_loads_bundled_data_without_creating_settings() -> TestResult {
    let fixture = DesktopFixture::new("bundled_autoload")?;
    let bundled = fixture.write_game_data(Game::Poe1, "bundled")?;
    fixture.write_game_data(Game::Poe2, "bundled")?;
    let (sessions, state) = open(&fixture);

    assert_eq!(state.status()?.session_status.loaded_games, []);
    sessions.load_game_data(&Ok(bundled));

    let status = state.status()?;
    assert_eq!(status.app_version, env!("CARGO_PKG_VERSION"));
    assert_eq!(status.session_status.loaded_games, [Game::Poe1, Game::Poe2]);
    assert_eq!(status.restore_errors, []);
    assert!(!fixture.root().join("settings.json").exists());
    Ok(())
}

#[test]
fn pictures_of_both_games_are_available_before_the_game_data_loads() -> TestResult {
    let fixture = DesktopFixture::new("early_pictures")?;
    let data = fixture.root().join("bundled");
    for game in [Game::Poe1, Game::Poe2] {
        let dir = data.join("assets").join(game.to_string());
        std::fs::create_dir_all(&dir)?;
        std::fs::write(dir.join("orb.webp"), b"orb")?;
    }
    let (sessions, state) = open(&fixture);
    assert!(
        sessions
            .assets()
            .resolve_asset(Game::Poe2, "orb.webp")
            .is_err()
    );
    sessions.locate_assets(&data);
    for game in [Game::Poe1, Game::Poe2] {
        let path = sessions.assets().resolve_asset(game, "orb.webp")?;
        assert_eq!(std::fs::read(path)?, b"orb");
    }
    assert_eq!(state.status()?.session_status.loaded_games, []);
    Ok(())
}

#[test]
fn startup_loads_bundled_data_with_old_settings() -> TestResult {
    let fixture = DesktopFixture::new("bundled_with_old_settings")?;
    let bundled = fixture.write_game_data(Game::Poe1, "bundled")?;
    fixture.write_game_data(Game::Poe2, "bundled")?;
    let settings = fixture.root().join("settings.json");
    let contents = serde_json::to_vec(&serde_json::json!({
        "poe1_data_dir": fixture.root().join("missing_poe1"),
        "poe2_data_dir": fixture.root().join("missing_poe2"),
    }))?;
    std::fs::write(&settings, &contents)?;

    let (sessions, state) = open(&fixture);
    sessions.load_game_data(&Ok(bundled));

    let status = state.status()?;
    assert_eq!(status.session_status.loaded_games, [Game::Poe1, Game::Poe2]);
    assert_eq!(status.restore_errors, []);
    assert_eq!(std::fs::read(settings)?, contents);
    Ok(())
}

#[test]
fn bundled_data_that_does_not_load_is_reported() -> TestResult {
    let fixture = DesktopFixture::new("bundled_errors")?;
    let bundled = fixture.write_game_data(Game::Poe1, "bundled")?;

    let (sessions, state) = open(&fixture);
    sessions.load_game_data(&Ok(bundled.clone()));
    let status = state.status()?;
    assert_eq!(status.session_status.loaded_games, [Game::Poe1]);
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
    assert!(!fixture.root().join("settings.json").exists());
    Ok(())
}

#[test]
fn an_unresolved_bundled_data_dir_is_reported_for_both_games() -> TestResult {
    let fixture = DesktopFixture::new("no_bundled_dir")?;
    let (sessions, state) = open(&fixture);
    sessions.load_game_data(&Err(SessionError::ResourceDirectory(
        "no resource directory".to_owned(),
    )));
    let data = fixture.write_game_data(Game::Poe1, "bundled")?;
    sessions.load_game_data(&Ok(data));
    let status = state.status()?;
    assert_eq!(status.session_status.loaded_games, []);
    let expected = [Game::Poe1, Game::Poe2].map(|game| RestoreError {
        game,
        dir: None,
        message: "couldn't locate the app resource directory: no resource directory".to_owned(),
    });
    assert_eq!(status.restore_errors, expected);
    Ok(())
}

#[test]
fn data_load_refreshes_only_the_untouched_startup_build() -> TestResult {
    let fixture = DesktopFixture::new("refresh_blank")?;
    let data = fixture.write_game_data(Game::Poe1, "data")?;
    let (sessions, blank) = open(&fixture);
    assert_eq!(
        blank.build_view()?.ok_or("missing view")?.allocated_nodes,
        Vec::<u32>::new()
    );
    sessions.load_game_data(&Ok(data.clone()));
    let refreshed = blank.build_view()?.ok_or("missing view")?;
    assert_eq!(refreshed.allocated_nodes, vec![1], "class start from data");
    assert!(refreshed.evaluated);
    assert!(!refreshed.session.is_dirty);

    let (sessions, edited) = open(&fixture);
    edited.update_notes("keep me".to_owned())?;
    sessions.load_game_data(&Ok(data));
    let kept = edited.build_view()?.ok_or("missing view")?;
    assert_eq!(kept.notes, "keep me");
    assert!(kept.session.is_dirty);
    Ok(())
}

#[test]
fn each_game_has_the_keyword_glossary_of_its_data() -> TestResult {
    let fixture = DesktopFixture::new("session_keywords")?;
    let bundled = fixture.write_game_data(Game::Poe1, "bundled")?;
    fixture.write_game_data(Game::Poe2, "bundled")?;
    let (sessions, state) = open(&fixture);

    assert!(matches!(
        state.keywords(Game::Poe2),
        Err(SessionError::Build(BuildError::GameDataNotLoaded(
            Game::Poe2
        )))
    ));
    sessions.load_game_data(&Ok(bundled));

    for game in [Game::Poe1, Game::Poe2] {
        let keywords = state.keywords(game)?;
        assert_eq!(keywords.game(), game);
        assert!(keywords.get("Ignite").is_some());
    }
    Ok(())
}
