//! Saved `<TimelessData>` view-state mapping and Militant Faith Devotion modifier constants.

use pob_build::TimelessJewelTypeOption;
use pob_workbench::settings::view_state::TimelessFinderView;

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

/// Saved conqueror index offset: jewel types 1..=6 reserve index 1 for upstream `"Any"`, while
/// Abyss jewels (7..=11) start concrete conquerors at 1.
#[must_use]
pub(crate) const fn first_conqueror_saved_id(jewel_type: u8) -> u32 {
    if jewel_type <= 6 { 2 } else { 1 }
}

/// Resolves the saved conqueror name for `jewel` from `saved`, returning `None` for `"Any"` or
/// out-of-range indices.
#[must_use]
pub(crate) fn saved_conqueror_name(
    jewel: &TimelessJewelTypeOption,
    saved: &TimelessFinderView,
) -> Option<String> {
    let raw = saved.conqueror?;
    let first = first_conqueror_saved_id(jewel.id);
    let idx = raw.checked_sub(first)? as usize;
    jewel.conquerors.get(idx).map(|c| c.name.clone())
}

/// Converts a conqueror name back into its saved 1-based index for `jewel`.
#[must_use]
pub(crate) fn conqueror_saved_id(jewel: &TimelessJewelTypeOption, name: &str) -> u32 {
    let first = first_conqueror_saved_id(jewel.id);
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

/// Initial jewel type in `1..=11`, defaulting to `1` (Glorious Vanity).
#[must_use]
pub(crate) fn initial_jewel_type(saved: &TimelessFinderView) -> u8 {
    saved
        .jewel_type
        .and_then(|v| u8::try_from(v).ok())
        .filter(|&v| (1..=11).contains(&v))
        .unwrap_or(1)
}

#[cfg(test)]
mod tests {
    use pob_build::{TimelessConquerorOption, TimelessJewelTypeOption};
    use pob_workbench::settings::view_state::TimelessFinderView;

    use super::{conqueror_saved_id, saved_conqueror_name};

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
                    lut_available: true,
                },
                TimelessConquerorOption {
                    name: "Second".to_owned(),
                    keystone: None,
                    variant_text: "Second".to_owned(),
                    lut_available: true,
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
    fn offsets_conqueror_indices_for_types_one_to_six_only() {
        let gv = jewel(1);
        assert_eq!(saved_conqueror_name(&gv, &empty_saved(Some(1))), None);
        assert_eq!(
            saved_conqueror_name(&gv, &empty_saved(Some(2))).as_deref(),
            Some("First")
        );
        assert_eq!(conqueror_saved_id(&gv, "Second"), 3);

        let abyss = jewel(7);
        assert_eq!(
            saved_conqueror_name(&abyss, &empty_saved(Some(1))).as_deref(),
            Some("First")
        );
        assert_eq!(conqueror_saved_id(&abyss, "Second"), 2);
    }
}
