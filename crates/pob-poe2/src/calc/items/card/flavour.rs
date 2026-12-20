//! The flavour text of an item card (`ItemsTabClass:AddItemTooltip`, "Show flavour text").

use pob_data_gen::game_data::{BaseItemDef, GameDataBundle};

use crate::item::{Item, Rarity};

/// Base type whose items all show the flavour text of this name.
const TRANSCENDENT_LIMB: &str = "Transcendent Limb";

/// The flavour text id of each Grand Spectrum base.
const GRAND_SPECTRUM: &[(&str, &str)] = &[
    ("Ruby", "FourUniqueJewel1"),
    ("Emerald", "FourUniqueJewel2"),
    ("Sapphire", "FourUniqueJewel3"),
];

/// The flavour text of `item` with the base `base`. Upstream picks one of several entries of a
/// name in hash order; this picks the first one in upstream order.
pub(super) fn flavour_text(
    item: &Item,
    base: Option<&BaseItemDef>,
    data: &GameDataBundle,
) -> Vec<String> {
    let is_limb = base.is_some_and(|base| base.item_type == TRANSCENDENT_LIMB);
    let name = if is_limb {
        TRANSCENDENT_LIMB
    } else if matches!(item.rarity, Rarity::Unique | Rarity::Relic) {
        item.name.as_str()
    } else {
        return Vec::new();
    };
    let mut entries = data.flavour_texts(name);
    let entry = if name == "Grand Spectrum" {
        let base_name = base.map(|base| base.name.as_str());
        GRAND_SPECTRUM
            .iter()
            .find(|&&(gem, _)| base_name == Some(gem))
            .and_then(|&(_, id)| entries.find(|entry| entry.id == id))
    } else {
        entries.next()
    };
    entry.map_or_default(|entry| entry.text.clone())
}
