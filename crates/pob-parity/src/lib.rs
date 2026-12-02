//! Differential parity verification against golden Lua `PoB` 1 and `PoB` 2 snapshots.

use pob_app::AppSession;
use pob_core::Game;

/// Default numeric tolerances matching upstream `PoB` 4-decimal test precision.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParityTolerance {
    /// Absolute difference allowed for numeric comparisons.
    pub abs_tol: f64,
    /// Relative difference allowed for numeric comparisons.
    pub rel_tol: f64,
}

impl Default for ParityTolerance {
    fn default() -> Self {
        Self {
            abs_tol: 1e-4,
            rel_tol: 1e-4,
        }
    }
}

/// Checks whether the application session can target the requested game.
#[must_use]
pub fn supports_game(game: Game) -> bool {
    let mut session = AppSession::new();
    session.switch_game(game).active_game == game
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn supports_both_games() {
        assert!(supports_game(Game::Poe1));
        assert!(supports_game(Game::Poe2));
        let tol = ParityTolerance::default();
        assert!(tol.abs_tol > 0.0);
        assert!(tol.rel_tol > 0.0);
    }
}
