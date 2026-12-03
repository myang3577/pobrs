//! Differential parity verification against golden Lua `PoB` 1 and `PoB` 2 snapshots.

pub mod bench;
pub mod cli;
pub mod diff;
pub mod snapshot;
pub mod synthetic;
pub mod verify;

use pob_app::AppState;
use pob_core::Game;

pub use diff::{
    BuildParityReport, MismatchKind, ParityScorecard, ParityTolerance, StatMismatch,
    build_scorecard, compare_snapshot, numbers_match,
};
pub use snapshot::{GoldenSnapshot, StatValue};

/// Checks whether the application session can target the requested game.
#[must_use]
pub fn supports_game(game: Game) -> bool {
    let mut session = AppState::new();
    session.switch_game(game).active_game == game
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn supports_both_games() {
        assert!(supports_game(Game::Poe1));
        assert!(supports_game(Game::Poe2));
    }
}
