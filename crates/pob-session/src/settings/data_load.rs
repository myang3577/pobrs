//! Game data loading and diagnostics at startup.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Once, OnceLock};

use pob_build::trade::TradeData;
use pob_build::{BuildError, GameData};
use pob_core::Game;
use pob_core::keywords::KeywordGlossary;
use pob_data_gen::reference::ReferenceData;

use crate::import::trade::matching::StatIndex;
use crate::{BuildSession, SessionError, Sessions};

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
    inner: Arc<GameDataLoad>,
}

#[derive(Debug, Default)]
struct GameDataLoad {
    initialize: Once,
    loaded: OnceLock<Loaded>,
    /// The trade search data of each game, which loads on first use.
    trade: [OnceLock<Result<Arc<TradeData>, String>>; 2],
    /// The reference data of each game, which loads on first use.
    reference: [OnceLock<Result<Arc<ReferenceData>, String>>; 2],
    /// The trade stats of each game by their text, which the first search of an item makes.
    trade_stats: [OnceLock<Arc<StatIndex>>; 2],
}

#[derive(Debug)]
struct Loaded {
    games: Vec<Arc<GameData>>,
    errors: Vec<RestoreError>,
}

impl LoadedGameData {
    /// The loaded data of each game.
    pub(crate) fn games(&self) -> &[Arc<GameData>] {
        self.inner
            .loaded
            .get()
            .map_or(&[], |loaded| loaded.games.as_slice())
    }

    /// The trade search data of `game` in `dir`, the data directory of the game. It loads once.
    pub(crate) fn trade(
        &self,
        game: Game,
        dir: Option<&Path>,
    ) -> Result<Arc<TradeData>, SessionError> {
        let dir = dir.ok_or(BuildError::GameDataNotLoaded(game))?;
        let slot = &self.inner.trade[usize::from(game == Game::Poe2)];
        let loaded = slot.get_or_init(|| {
            TradeData::load_from_dir(game, dir)
                .map(Arc::new)
                .map_err(|error| error.to_string())
        });
        loaded
            .clone()
            .map_err(|message| BuildError::GameData(message).into())
    }

    /// The reference data of `game` in `dir`, the data directory of the game. It loads once.
    pub(crate) fn reference(
        &self,
        game: Game,
        dir: Option<&Path>,
    ) -> Result<Arc<ReferenceData>, SessionError> {
        let dir = dir.ok_or(BuildError::GameDataNotLoaded(game))?;
        let slot = &self.inner.reference[usize::from(game == Game::Poe2)];
        slot.get_or_init(|| ReferenceData::load_from_dir(game, dir).map(Arc::new))
            .clone()
            .map_err(|message| BuildError::GameData(message).into())
    }

    /// The trade stats of `game` by their text. `dir` is the data directory of the game.
    pub(crate) fn trade_stats(
        &self,
        game: Game,
        dir: Option<&Path>,
    ) -> Result<Arc<StatIndex>, SessionError> {
        let trade = self.trade(game, dir)?;
        let slot = &self.inner.trade_stats[usize::from(game == Game::Poe2)];
        Ok(Arc::clone(
            slot.get_or_init(|| Arc::new(StatIndex::new(&trade))),
        ))
    }

    /// The keyword glossary of `game`.
    fn keywords(&self, game: Game) -> Result<Arc<KeywordGlossary>, SessionError> {
        self.games()
            .iter()
            .find(|data| data.game == game)
            .map(|data| Arc::clone(&data.keywords))
            .ok_or_else(|| BuildError::GameDataNotLoaded(game).into())
    }

    /// The games that did not load.
    pub(crate) fn restore_errors(&self) -> Vec<RestoreError> {
        self.inner
            .loaded
            .get()
            .map_or_else(Vec::new, |loaded| loaded.errors.clone())
    }
}

impl BuildSession {
    /// The keyword glossary of `game`.
    ///
    /// # Errors
    ///
    /// Returns an error if the game data of `game` is not loaded.
    pub fn keywords(&self, game: Game) -> Result<Arc<KeywordGlossary>, SessionError> {
        self.game_data.keywords(game)
    }
}

impl Sessions {
    /// Takes the pictures of both games from `data_dir` before the game data loads. A window draws
    /// its first pictures during that load, and GPUI does not try a picture again.
    pub fn locate_assets(&self, data_dir: &Path) {
        for game in [Game::Poe1, Game::Poe2] {
            self.assets().set_data_dir(game, data_dir);
        }
    }

    /// Loads both games from the first data directory and records the load errors. Later calls
    /// wait for that load to finish, including the update of the open sessions.
    pub fn load_game_data(&self, data_dir: &Result<PathBuf, SessionError>) {
        let load = &self.game_data().inner;
        load.initialize.call_once(|| {
            let loaded = self.read_game_data(data_dir);
            // Publish while taking the list so a session opened later can start with the data.
            let (loaded, open) = self
                .with_open_sessions(|open| (load.loaded.get_or_init(|| loaded), open.sessions()));
            for session in open {
                session.load_game_data(&loaded.games);
            }
        });
    }

    fn read_game_data(&self, data_dir: &Result<PathBuf, SessionError>) -> Loaded {
        let mut games = Vec::new();
        let mut errors = Vec::new();
        for game in [Game::Poe1, Game::Poe2] {
            match data_dir {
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
        Loaded { games, errors }
    }
}
