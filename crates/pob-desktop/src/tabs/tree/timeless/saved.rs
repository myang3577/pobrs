//! Saved `<TimelessData>` view-state mapping and Militant Faith Devotion modifier constants.

use pob_build::TimelessJewelTypeOption;
use pob_core::Game;
use pob_session::settings::view_state::TimelessFinderView;

pub(crate) const MILITANT_FAITH: u8 = 4;
pub(crate) const RECLAIMED_MALEVOLENCE: u8 = 11;

/// Exact 17 Militant Faith Devotion modifiers (1-based index in `<TimelessData>`).
pub(crate) const DEVOTION_MODIFIERS: [&str; 17] = [
    "Any",
    "Totem Damage",
    "Brand Damage",
    "Channelling Damage",
    "Area Damage",
    "Elemental Damage",
    "Elemental Resistances",
    "Effect of non-Damaging Ailments",
    "Elemental Ailment Duration",
    "Duration of Curses",
    "Minion Attack and Cast Speed",
    "Minions Accuracy Rating",
    "Mana Regen",
    "Mana Cost (legacy)",
    "Mana Cost Efficiency",
    "Non-Curse Aura Effect",
    "Defences from Shield",
];

/// The saved index of the first conqueror of `jewel`. Index 1 is upstream `"Any"`, which a jewel
/// with one conqueror does not have.
#[must_use]
fn first_conqueror_saved_id(jewel: &TimelessJewelTypeOption) -> u32 {
    if jewel.conquerors.len() > 1 { 2 } else { 1 }
}

/// Resolves the saved conqueror name for `jewel` from `saved`, returning `None` for `"Any"` or
/// out-of-range indices.
#[must_use]
pub(crate) fn saved_conqueror_name(
    jewel: &TimelessJewelTypeOption,
    saved: &TimelessFinderView,
) -> Option<String> {
    let raw = saved.conqueror?;
    let first = first_conqueror_saved_id(jewel);
    let idx = raw.checked_sub(first)? as usize;
    jewel.conquerors.get(idx).map(|c| c.name.clone())
}

/// Converts a conqueror name back into its saved 1-based index for `jewel`.
#[must_use]
pub(crate) fn conqueror_saved_id(jewel: &TimelessJewelTypeOption, name: &str) -> u32 {
    let first = first_conqueror_saved_id(jewel);
    jewel
        .conquerors
        .iter()
        .position(|c| c.name == name)
        .map_or(1, |ix| first + u32::try_from(ix).unwrap_or(0))
}

/// Normalizes a fresh `<TimelessData>` view with upstream's defaults before writing a change.
#[must_use]
pub(crate) fn ensure_saved_defaults(
    mut saved: TimelessFinderView,
    jewel_type: u8,
) -> TimelessFinderView {
    if saved.jewel_type.is_none() {
        saved.jewel_type = Some(u32::from(jewel_type));
    }
    if saved.conqueror.is_none() {
        saved.conqueror = Some(1);
    }
    if saved.socket.is_none() {
        saved.socket = Some(-1);
    }
    saved
}

/// The saved jewel type, or the first one of `game`: Glorious Vanity or Heroic Tragedy.
#[must_use]
pub(crate) fn initial_jewel_type(game: Game, saved: &TimelessFinderView) -> u8 {
    let types = match game {
        Game::Poe1 => 1..=11,
        Game::Poe2 => 6..=7,
    };
    saved
        .jewel_type
        .and_then(|v| u8::try_from(v).ok())
        .filter(|jewel_type| types.contains(jewel_type))
        .unwrap_or(*types.start())
}

#[cfg(test)]
mod tests {
    use pob_build::{TimelessConquerorOption, TimelessJewelTypeOption};
    use pob_session::settings::view_state::TimelessFinderView;

    use pob_core::Game;

    use super::{conqueror_saved_id, initial_jewel_type, saved_conqueror_name};

    fn jewel(id: u8) -> TimelessJewelTypeOption {
        TimelessJewelTypeOption {
            id,
            name: "Test".to_owned(),
            item_name: "Test".to_owned(),
            seed_min: 1,
            seed_max: 100,
            seed_step: 1,
            conquerors: vec![
                TimelessConquerorOption {
                    name: "First".to_owned(),
                    keystone: None,
                    variant_text: "First".to_owned(),
                    searchable: true,
                },
                TimelessConquerorOption {
                    name: "Second".to_owned(),
                    keystone: None,
                    variant_text: "Second".to_owned(),
                    searchable: true,
                },
            ],
        }
    }

    fn empty_saved(conqueror: Option<u32>) -> TimelessFinderView {
        TimelessFinderView {
            jewel_type: Some(1),
            conqueror,
            devotion_variant1: 1,
            devotion_variant2: 1,
            socket: Some(-1),
            fallback_weight_mode: None,
            socket_filter: false,
            socket_allocate: false,
            socket_filter_distance: 0,
            search_list: None,
            search_list_fallback: None,
        }
    }

    #[test]
    fn only_a_jewel_with_a_choice_of_conquerors_saves_any() {
        let gv = jewel(1);
        assert_eq!(saved_conqueror_name(&gv, &empty_saved(Some(1))), None);
        assert_eq!(
            saved_conqueror_name(&gv, &empty_saved(Some(2))).as_deref(),
            Some("First")
        );
        assert_eq!(conqueror_saved_id(&gv, "Second"), 3);

        let mut abyss = jewel(7);
        abyss.conquerors.truncate(1);
        assert_eq!(
            saved_conqueror_name(&abyss, &empty_saved(Some(1))).as_deref(),
            Some("First")
        );
        assert_eq!(conqueror_saved_id(&abyss, "First"), 1);
    }

    #[test]
    fn a_game_starts_with_its_first_jewel_when_the_saved_one_is_not_of_the_game() {
        let mut saved = empty_saved(None);
        assert_eq!(initial_jewel_type(Game::Poe1, &saved), 1);
        assert_eq!(initial_jewel_type(Game::Poe2, &saved), 6);
        saved.jewel_type = Some(7);
        assert_eq!(initial_jewel_type(Game::Poe1, &saved), 7);
        assert_eq!(initial_jewel_type(Game::Poe2, &saved), 7);
    }
}
