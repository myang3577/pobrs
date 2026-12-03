//! Unified application facade for switching seamlessly between `PoE` 1 and `PoE` 2.

use pob_core::{Game, GameInfo};
use pob_poe1::Poe1Engine;
use pob_poe2::Poe2Engine;
use serde::{Deserialize, Serialize};

/// Snapshot of application status exposed to the desktop UI and CLI tools.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppStatus {
    /// Currently selected game.
    pub active_game: Game,
    /// Metadata for the `PoE` 1 engine.
    pub poe1: GameInfo,
    /// Metadata for the `PoE` 2 engine.
    pub poe2: GameInfo,
}

/// Top-level application session holding both `PoE` 1 and `PoE` 2 engines.
#[derive(Debug, Default)]
pub struct AppSession {
    active_game: Option<Game>,
    poe1: Poe1Engine,
    poe2: Poe2Engine,
}

impl AppSession {
    /// Creates a new session defaulting to Path of Exile 1.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            active_game: Some(Game::Poe1),
            poe1: Poe1Engine::new(),
            poe2: Poe2Engine::new(),
        }
    }

    /// Returns the currently active game.
    #[must_use]
    pub fn active_game(&self) -> Game {
        self.active_game.unwrap_or(Game::Poe1)
    }

    /// Switches the active game context.
    pub fn switch_game(&mut self, game: Game) -> AppStatus {
        self.active_game = Some(game);
        self.status()
    }

    /// Returns the current application status snapshot.
    #[must_use]
    pub fn status(&self) -> AppStatus {
        AppStatus {
            active_game: self.active_game(),
            poe1: self.poe1.info(),
            poe2: self.poe2.info(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switches_between_poe1_and_poe2() {
        let mut session = AppSession::new();
        assert_eq!(session.active_game(), Game::Poe1);

        let status = session.switch_game(Game::Poe2);
        assert_eq!(status.active_game, Game::Poe2);
        assert_eq!(status.poe1.target_tree_version, "3_30");
        assert_eq!(status.poe2.target_tree_version, "0_5");
    }
}
