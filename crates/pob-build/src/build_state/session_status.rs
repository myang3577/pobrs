//! Status of the current build session.

use pob_core::{Game, GameInfo};

use super::{BuildState, KeptBuild};
use crate::BuildSummary;

/// Snapshot of session status exposed to the desktop UI and CLI tools.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionStatus {
    /// Currently selected game.
    pub active_game: Game,
    /// Metadata for the `PoE` 1 engine.
    pub poe1: GameInfo,
    /// Metadata for the `PoE` 2 engine.
    pub poe2: GameInfo,
    /// Games with loaded game data.
    pub loaded_games: Vec<Game>,
    /// Summary of the active build.
    pub active_build: Option<BuildSummary>,
    /// Whether the active build came from an import and has no saved name, so that it exists
    /// nowhere else.
    pub is_unsaved_import: bool,
    /// The open build of the game that is not active, if any.
    pub kept_build: Option<KeptBuild>,
    /// Count of active build replacements. See [`BuildState::build_generation`].
    pub build_generation: u64,
}

impl BuildState {
    /// Returns the current session status snapshot.
    #[must_use]
    pub fn session_status(&self) -> SessionStatus {
        let loaded_games = [Game::Poe1, Game::Poe2]
            .into_iter()
            .filter(|&game| self.game_data(game).is_some())
            .collect();
        SessionStatus {
            active_game: self.active_game,
            poe1: self.poe1.info(),
            poe2: self.poe2.info(),
            loaded_games,
            active_build: self.open.build.as_ref().map(|(_, summary)| summary.clone()),
            is_unsaved_import: self.is_unsaved_import(),
            kept_build: self.kept_build(),
            build_generation: self.build_generation,
        }
    }
}
