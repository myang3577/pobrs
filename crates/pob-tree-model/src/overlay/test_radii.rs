//! The jewel radii of the game data, as test fixtures.

use pob_core::Game;
use pob_data_gen::game_data::JewelRadiusDef;

/// The exported jewel radii of `game` (`pob_fixtures::jewel_radii`).
pub(crate) fn jewel_radii(game: Game) -> Vec<JewelRadiusDef> {
    serde_json::from_value(pob_fixtures::jewel_radii(game))
        .unwrap_or_else(|err| unreachable!("the jewel radii fixture is valid: {err}"))
}
