//! Game data loading and diagnostics at startup.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use pob_build::GameData;
use pob_core::Game;

use crate::{SessionError, Sessions};

/// A game whose data did not load at startup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestoreError {
    /// Game whose data did not load.
    pub game: Game,
    /// The data directory, if the app could resolve it.
    pub dir: Option<String>,
    /// Why the data did not load.
    pub message: String,
}

/// The game data that every session of the process shares, and the games that did not load.
/// Clones share the same data.
#[derive(Debug, Clone, Default)]
pub(crate) struct LoadedGameData {
    inner: Arc<Mutex<Loaded>>,
}

#[derive(Debug, Default)]
struct Loaded {
    games: Vec<Arc<GameData>>,
    errors: Vec<RestoreError>,
}

impl LoadedGameData {
    // The values are only replaced whole, so a poisoned lock still holds valid data.
    fn lock(&self) -> MutexGuard<'_, Loaded> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The loaded data of each game.
    pub(crate) fn games(&self) -> Vec<Arc<GameData>> {
        self.lock().games.clone()
    }

    /// The games that did not load.
    pub(crate) fn restore_errors(&self) -> Vec<RestoreError> {
        self.lock().errors.clone()
    }

    /// Replaces the data of each game in `games` and all load errors. A game that did not load
    /// keeps its earlier data.
    fn update(&self, games: &[Arc<GameData>], errors: Vec<RestoreError>) {
        let mut loaded = self.lock();
        loaded
            .games
            .retain(|kept| games.iter().all(|game_data| game_data.game != kept.game));
        loaded.games.extend(games.iter().cloned());
        loaded.errors = errors;
    }
}

impl Sessions {
    /// Loads both games from the app's resolved data directory once for the process and records
    /// load errors. Every open session gets the data, and sessions that open later get it when
    /// they open.
    pub fn load_game_data(&self, data_dir: &Result<PathBuf, SessionError>) {
        let mut games = Vec::new();
        let mut errors = Vec::new();
        for game in [Game::Poe1, Game::Poe2] {
            match data_dir {
                // Load before locking because reading the data files is slow.
                Ok(dir) => match GameData::load_from_dir(game, dir) {
                    Ok(game_data) => {
                        self.assets().set_data_dir(game, dir);
                        games.push(Arc::new(game_data));
                    }
                    Err(error) => errors.push(RestoreError {
                        game,
                        dir: Some(dir.display().to_string()),
                        message: SessionError::from(error).to_string(),
                    }),
                },
                Err(error) => errors.push(RestoreError {
                    game,
                    dir: None,
                    message: error.to_string(),
                }),
            }
        }
        let open = self.with_open_sessions(|open| {
            self.game_data().update(&games, errors);
            open.sessions()
        });
        for session in open {
            session.load_game_data(&games);
        }
    }
}
