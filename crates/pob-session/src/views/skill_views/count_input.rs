//! The values that the gem and group `Count:` fields store.

use pob_core::Game;
use pob_core::build_xml::SkillCount;

/// Highest count that a `Count:` field stores.
pub const MAX_COUNT_INPUT: f64 = 999.0;

/// The count that a `Count:` field stores for the typed number `value`, in `0..=999`. As in
/// upstream `PoB`, a `PoE` 1 field takes a whole number, and a `PoE` 2 field also takes a fraction.
#[must_use]
pub fn count_input(game: Game, value: f64) -> SkillCount {
    let value = match game {
        Game::Poe1 => value.round(),
        Game::Poe2 => value,
    };
    SkillCount::new(value.clamp(0.0, MAX_COUNT_INPUT)).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use pob_core::Game;

    use super::count_input;

    #[test]
    fn poe1_rounds_and_poe2_keeps_the_fraction() {
        assert_eq!(count_input(Game::Poe1, 1.5).get(), 2.0);
        assert_eq!(count_input(Game::Poe2, 1.5).get(), 1.5);
        assert_eq!(count_input(Game::Poe2, -2.0).get(), 0.0);
        assert_eq!(count_input(Game::Poe2, 1500.0).get(), 999.0);
    }
}
