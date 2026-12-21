//! The flavour text of an item card and the origin that it gives the item type line
//! (`ItemsTabClass:AddItemTooltip`, "Show flavour text").

use pob_data_gen::game_data::{BaseItemDef, FlavourTextDef, GameDataBundle};

use crate::item::{Item, Rarity, renamed_unique_title};

/// Base type whose items all show the flavour text of this name.
const TRANSCENDENT_LIMB: &str = "Transcendent Limb";

/// The flavour text id of each Grand Spectrum base.
const GRAND_SPECTRUM: &[(&str, &str)] = &[
    ("Ruby", "FourUniqueJewel1"),
    ("Emerald", "FourUniqueJewel2"),
    ("Sapphire", "FourUniqueJewel3"),
];

/// The origin whose items show the Mutated header badge.
const VAAL: &str = "Vaal";

/// The flavour text entry of `item` with the base `base`. Upstream picks one of several entries
/// of a name in hash order; this picks the first one in upstream order.
pub(super) fn flavour_entry<'a>(
    item: &Item,
    base: Option<&BaseItemDef>,
    data: &'a GameDataBundle,
) -> Option<&'a FlavourTextDef> {
    let is_limb = base.is_some_and(|base| base.item_type == TRANSCENDENT_LIMB);
    let name = if is_limb {
        TRANSCENDENT_LIMB
    } else if matches!(item.rarity, Rarity::Unique | Rarity::Relic) {
        renamed_unique_title(item.name.as_str())
    } else {
        return None;
    };
    let mut entries = data.flavour_texts(name);
    if name == "Grand Spectrum" {
        let base_name = base.map(|base| base.name.as_str());
        GRAND_SPECTRUM
            .iter()
            .find(|&&(gem, _)| base_name == Some(gem))
            .and_then(|&(_, id)| entries.find(|entry| entry.id == id))
    } else {
        entries.next()
    }
}

/// The item type line of `base`, with the origin of `flavour` before it.
pub(super) fn type_line(base: &BaseItemDef, flavour: Option<&FlavourTextDef>) -> String {
    let label = base
        .weapon
        .as_ref()
        .and_then(|_| weapon_type_label(&base.item_type))
        .unwrap_or(&base.item_type);
    match flavour.and_then(|entry| entry.origin.as_deref()) {
        Some(origin) => format!("{origin} {label}"),
        None => label.to_owned(),
    }
}

/// The header badge markers that the origin of `flavour` gives: Vaal items are Mutated.
pub(super) fn origin_badges(flavour: Option<&FlavourTextDef>) -> Vec<String> {
    flavour
        .filter(|entry| entry.origin.as_deref() == Some(VAAL))
        .map_or_default(|_| vec!["Mutated".to_owned()])
}

/// The label of a weapon type whose name differs from its type (`data.weaponTypeInfo`).
fn weapon_type_label(item_type: &str) -> Option<&'static str> {
    match item_type {
        "Staff" => Some("Quarterstaff"),
        "Thrusting One Hand Sword" => Some("One Hand Sword"),
        _ => None,
    }
}
